//! Live disk-truth resolver: walks, selection, includes, budgets, dedup,
//! origin / sync classification.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use globset::GlobBuilder;

use crate::adapter::Adapter;
use crate::bundle;
use crate::env::{Env, PlaceholderProbe};
use crate::fence;
use crate::frontmatter::{self, AgentRuleFrontmatter, SkillFrontmatter};
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::gitignore::RepoIgnore;
use crate::hash::{normalize_lf, sha256_text_lf};
use crate::includes;
use crate::repo_id::RepoIdentity;
use crate::report::{AgentReport, BudgetMath, ContextEntry, SkillMeta, TraceLine};
use crate::schema::adapter::{
    AdapterSpec, ConfigReader, IncludeSyntax, OnOverflow, RuleFrontmatter, Selection, StopAt,
};
use crate::schema::lock::LockFile;
use crate::tokens;
use crate::types::{
    EntryKind, LoadMode, Origin, Publisher, RenderKind, Scope, Sha256Hex, SyncState,
};

/// Directories never descended into during discovery walks.
pub(crate) const HARD_SKIPS: [&str; 7] = [
    ".git",
    "node_modules",
    "target",
    "vendor",
    ".venv",
    "dist",
    "build",
];

/// Maximum depth for lazy descendant discovery below `cwd`.
const DESCENDANT_MAX_DEPTH: usize = 8;

/// Shared, per-project inputs.
#[derive(Debug)]
pub(crate) struct ProjectCtx<'a> {
    pub(crate) identity: RepoIdentity,
    /// Repo root, or the project path itself outside Git.
    pub(crate) classify_root: PathBuf,
    pub(crate) ignore: RepoIgnore<'a>,
}

/// Inputs for resolving one agent.
#[derive(Debug)]
pub(crate) struct ResolveInput<'a> {
    pub(crate) env: &'a Env,
    pub(crate) probe: Arc<dyn PlaceholderProbe>,
    pub(crate) project: &'a ProjectCtx<'a>,
    pub(crate) lock: Option<&'a LockFile>,
    pub(crate) per_file_warn_override: Option<u64>,
}

/// Structured non-fatal diagnostic.
#[derive(Debug, Clone)]
pub(crate) struct Diagnostic {
    pub(crate) code: &'static str,
    pub(crate) path: Option<String>,
    pub(crate) line: Option<u32>,
    pub(crate) message: String,
}

impl Diagnostic {
    fn render(&self) -> String {
        match (&self.path, self.line) {
            (Some(p), Some(l)) => format!("{}: {} ({p}:{l})", self.code, self.message),
            (Some(p), None) => format!("{}: {} ({p})", self.code, self.message),
            _ => format!("{}: {}", self.code, self.message),
        }
    }
}

/// Internal per-entry data not exposed in DTOs.
#[derive(Debug, Clone, Default)]
pub(crate) struct EntryMeta {
    /// Raw file text (never serialized).
    pub(crate) body: Option<String>,
    /// SHA-256 of the trimmed, LF-normalized body without frontmatter.
    pub(crate) parity_hash: Option<Sha256Hex>,
    /// Additional parity hashes extracted from managed fenced-block payloads.
    pub(crate) fenced_parity_hashes: Vec<Sha256Hex>,
    /// Precedence group key.
    pub(crate) group: Option<String>,
    /// Include parent index.
    pub(crate) parent: Option<usize>,
    /// Budget arithmetic.
    pub(crate) budget: Option<BudgetMath>,
    /// Canonical path.
    pub(crate) canonical: PathBuf,
    /// Skill directory name (for case-collision checks).
    pub(crate) skill_dir_name: Option<String>,
}

/// Resolution result for one agent.
#[derive(Debug, Clone)]
pub(crate) struct Resolution {
    pub(crate) report: AgentReport,
    pub(crate) meta: Vec<EntryMeta>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) trace: Vec<TraceLine>,
    pub(crate) per_file_warn_bytes: u64,
}

/// Values read from `$CODEX_HOME/config.toml`.
#[derive(Debug, Clone, Default)]
pub(crate) struct CodexConfig {
    pub(crate) project_doc_max_bytes: Option<u64>,
    pub(crate) fallback_filenames: Vec<String>,
    pub(crate) root_markers: Option<Vec<String>>,
    pub(crate) source: Option<PathBuf>,
}

fn string_list(table: &toml::Table, key: &str) -> Option<Vec<String>> {
    table.get(key)?.as_array().map(|items| {
        items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.is_empty())
            .collect()
    })
}

/// Read Codex's `config.toml` (missing ⇒ defaults; malformed ⇒ diagnostic).
pub(crate) fn read_codex_config(
    probe: &dyn PlaceholderProbe,
    home: &Path,
) -> (CodexConfig, Option<Diagnostic>) {
    let path = home.join("config.toml");
    let diag = |message: String| Diagnostic {
        code: "agent_config.unreadable",
        path: Some(fsio::path_string(&path)),
        line: None,
        message,
    };
    let text = match fsio::read_text(probe, &path) {
        ReadOutcome::Text { text, .. } => text,
        ReadOutcome::NotFound => return (CodexConfig::default(), None),
        ReadOutcome::Placeholder => {
            return (
                CodexConfig::default(),
                Some(diag("cloud placeholder; using defaults".into())),
            );
        }
        ReadOutcome::TooLarge { .. } => {
            return (
                CodexConfig::default(),
                Some(diag("file too large; using defaults".into())),
            );
        }
        ReadOutcome::Error(e) => return (CodexConfig::default(), Some(diag(e.to_string()))),
    };
    let table: toml::Table = match toml::from_str(&text) {
        Ok(t) => t,
        Err(_) => {
            return (
                CodexConfig::default(),
                Some(diag("malformed TOML; using defaults".into())),
            );
        }
    };
    let max = table
        .get("project_doc_max_bytes")
        .and_then(toml::Value::as_integer)
        .and_then(|v| u64::try_from(v).ok());
    let cfg = CodexConfig {
        project_doc_max_bytes: max,
        fallback_filenames: string_list(&table, "project_doc_fallback_filenames")
            .unwrap_or_default(),
        root_markers: string_list(&table, "project_root_markers"),
        source: max.map(|_| path.clone()),
    };
    (cfg, None)
}

/// Read Claude Code's enabled user-scoped plugin skill directories from
/// `settings.json` (`enabledPlugins`) and `plugins/installed_plugins.json`.
/// Missing files ⇒ empty list with no diagnostics; malformed ⇒ non-fatal diagnostic.
fn read_claude_plugin_skill_dirs(
    probe: &dyn PlaceholderProbe,
    home: &Path,
) -> (Vec<(String, PathBuf)>, Vec<Diagnostic>) {
    let settings_path = home.join("settings.json");
    let mut diags = Vec::new();
    let Some(settings_text) = read_json_file(probe, &settings_path, &mut diags) else {
        return (Vec::new(), diags);
    };
    let Ok(settings_val) = serde_json::from_str::<serde_json::Value>(&settings_text) else {
        diags.push(Diagnostic {
            code: "agent_config.unreadable",
            path: Some(fsio::path_string(&settings_path)),
            line: None,
            message: "malformed JSON; skipping plugin skill discovery".into(),
        });
        return (Vec::new(), diags);
    };
    let mut enabled: Vec<String> = settings_val
        .get("enabledPlugins")
        .and_then(serde_json::Value::as_object)
        .map(|obj| {
            obj.iter()
                .filter(|&(_, v)| v.as_bool() == Some(true))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();
    if enabled.is_empty() {
        return (Vec::new(), diags);
    }
    enabled.sort();

    let installed_path = home.join("plugins").join("installed_plugins.json");
    let Some(installed_text) = read_json_file(probe, &installed_path, &mut diags) else {
        return (Vec::new(), diags);
    };
    let Ok(installed_val) = serde_json::from_str::<serde_json::Value>(&installed_text) else {
        diags.push(Diagnostic {
            code: "agent_config.unreadable",
            path: Some(fsio::path_string(&installed_path)),
            line: None,
            message: "malformed JSON; skipping plugin skill discovery".into(),
        });
        return (Vec::new(), diags);
    };
    let Some(plugins_map) = installed_val
        .get("plugins")
        .and_then(serde_json::Value::as_object)
    else {
        return (Vec::new(), diags);
    };

    let mut seen_dirs = HashSet::new();
    let mut out = Vec::new();
    for key in enabled {
        let Some(records) = plugins_map.get(&key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        for rec in records {
            if rec.get("scope").and_then(serde_json::Value::as_str) != Some("user") {
                continue;
            }
            let Some(install_path) = rec.get("installPath").and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            if install_path.is_empty() {
                continue;
            }
            let skills_dir = PathBuf::from(install_path).join("skills");
            if !matches!(
                fsio::node_kind(&skills_dir),
                NodeKind::Dir | NodeKind::SymlinkToDir
            ) {
                continue;
            }
            let canonical = fsio::canonical_or_self(&skills_dir);
            if seen_dirs.insert(canonical) {
                out.push((key.clone(), skills_dir));
            }
        }
    }
    (out, diags)
}

fn read_json_file(
    probe: &dyn PlaceholderProbe,
    path: &Path,
    diags: &mut Vec<Diagnostic>,
) -> Option<String> {
    let make_diag = |message: String| Diagnostic {
        code: "agent_config.unreadable",
        path: Some(fsio::path_string(path)),
        line: None,
        message,
    };
    match fsio::read_text(probe, path) {
        ReadOutcome::Text { text, .. } => Some(text),
        ReadOutcome::NotFound => None,
        ReadOutcome::Placeholder => {
            diags.push(make_diag("cloud placeholder; skipping".into()));
            None
        }
        ReadOutcome::TooLarge { .. } => {
            diags.push(make_diag("file too large; skipping".into()));
            None
        }
        ReadOutcome::Error(e) => {
            diags.push(make_diag(e.to_string()));
            None
        }
    }
}

/// How a file's load mode is decided.
#[derive(Debug, Clone, Copy)]
enum ModePolicy {
    Fixed(LoadMode),
    Frontmatter,
}

struct FileReq<'p> {
    path: &'p Path,
    kind: EntryKind,
    scope: Scope,
    policy: ModePolicy,
    reason: String,
    group: Option<String>,
    parent: Option<usize>,
    depth: u32,
}

struct AgentResolver<'a> {
    input: &'a ResolveInput<'a>,
    spec: &'a AdapterSpec,
    adapter: &'a Adapter,
    home: PathBuf,
    user_home: PathBuf,
    codex: CodexConfig,
    entries: Vec<ContextEntry>,
    meta: Vec<EntryMeta>,
    seen_rules: HashSet<PathBuf>,
    seen_skills: HashSet<PathBuf>,
    seen_skill_content: HashSet<(Scope, String, Sha256Hex)>,
    skill_lock_sources: BTreeMap<String, String>,
    source_overrides: BTreeMap<String, crate::sources::SourceOverride>,
    include_stack: Vec<PathBuf>,
    diagnostics: Vec<Diagnostic>,
    trace: Vec<TraceLine>,
}

fn is_hard_skip(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|n| HARD_SKIPS.contains(&n))
}

fn has_glob_meta(s: &str) -> bool {
    s.contains(['*', '?', '[', '{'])
}

/// Classify the verified on-disk publisher/vendor of a discovered file or symlink.
fn classify_publisher(
    path: &Path,
    canonical: &Path,
    symlink_target: Option<&str>,
) -> (Publisher, Option<String>) {
    let mut candidates = Vec::with_capacity(3);
    candidates.push(fsio::path_string(path).replace('\\', "/"));
    candidates.push(fsio::path_string(canonical).replace('\\', "/"));
    if let Some(target) = symlink_target {
        candidates.push(target.replace('\\', "/"));
    }

    for c in &candidates {
        if c.contains("/plugins/cache/claude-plugins-official/")
            || c.contains("/.claude/plugins/marketplaces/claude-plugins-official/")
        {
            return (Publisher::Anthropic, None);
        }
        if c.contains("/.codex/skills/.system/") {
            return (Publisher::Openai, None);
        }
        if c.contains("/.gemini/antigravity/builtin/") {
            return (Publisher::Google, None);
        }
    }

    for c in &candidates {
        if let Some(name) = extract_plugin_name(c) {
            return (Publisher::Plugin, Some(name));
        }
    }

    (Publisher::Local, None)
}

fn extract_plugin_name(normalized_path: &str) -> Option<String> {
    if let Some((_, rest)) = normalized_path.split_once("/plugins/cache/") {
        let mut parts = rest.split('/');
        let _marketplace = parts.next()?;
        let plugin = parts.next()?;
        if !plugin.is_empty() {
            return Some(plugin.to_owned());
        }
    }
    if let Some((_, rest)) = normalized_path.split_once("/plugins/") {
        let name = rest.split('/').next()?;
        let skip = matches!(
            name,
            "" | "cache" | "marketplaces" | "synced" | "data" | "store"
        );
        if !skip {
            return Some(name.to_owned());
        }
    }
    None
}

fn normalize_source_label(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    if trimmed.is_empty() {
        return None;
    }
    // Extract owner/repo from common Git/HTTPS/SSH repository URLs.
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let after_scheme = trimmed.split_once("://")?.1;
        let (host, rest) = after_scheme.split_once('/')?;
        let host_lc = host.to_ascii_lowercase();
        if host_lc.contains("localhost") || host_lc.starts_with("127.") {
            return None;
        }
        let segs: Vec<&str> = rest
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        if matches!(
            host_lc.as_str(),
            "github.com" | "www.github.com" | "gitlab.com" | "bitbucket.org" | "codeberg.org"
        ) && segs.len() >= 2
        {
            let repo = segs[1].trim_end_matches(".git");
            if !repo.is_empty() {
                return Some(format!("{}/{repo}", segs[0]));
            }
        }
        return Some(host.to_owned());
    }
    if let Some((_, rest)) = trimmed.split_once(':').filter(|(h, _)| h.contains('@')) {
        let segs: Vec<&str> = rest.trim_matches('/').split('/').collect();
        if segs.len() >= 2 {
            let repo = segs[1].trim_end_matches(".git");
            if !repo.is_empty() {
                return Some(format!("{}/{repo}", segs[0]));
            }
        }
    }
    let clean = trimmed.trim_end_matches(".git");
    (!clean.is_empty() && clean.len() <= 80).then(|| clean.to_owned())
}

fn read_skill_lockfile(
    probe: &dyn PlaceholderProbe,
    path: &Path,
    out: &mut BTreeMap<String, String>,
) {
    let ReadOutcome::Text { text, .. } = fsio::read_text(probe, path) else {
        return;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let Some(skills) = val.get("skills").and_then(serde_json::Value::as_object) else {
        return;
    };
    for (name, entry) in skills {
        let raw_source = entry
            .get("source")
            .and_then(serde_json::Value::as_str)
            .or_else(|| entry.get("sourceUrl").and_then(serde_json::Value::as_str));
        if let Some(label) = raw_source.and_then(normalize_source_label) {
            out.insert(name.clone(), label);
        }
    }
}

fn load_skill_lock_sources(
    probe: &dyn PlaceholderProbe,
    user_home: &Path,
    project: &Path,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    // Global lockfile first; project lockfiles override if the same skill name is installed locally.
    read_skill_lockfile(probe, &user_home.join(".agents/.skill-lock.json"), &mut out);
    read_skill_lockfile(probe, &project.join(".agents/.skill-lock.json"), &mut out);
    read_skill_lockfile(probe, &project.join("skills-lock.json"), &mut out);
    out
}

fn extract_frontmatter_publisher(text: Option<&str>) -> Option<String> {
    let raw = text?;
    let split = frontmatter::split(raw);
    let yaml = split.yaml?;
    let val: serde_json::Value = serde_saphyr::from_str(yaml).ok()?;
    let obj = val.as_object()?;
    for key in ["author", "source", "repository", "homepage"] {
        if let Some(s) = obj.get(key).and_then(serde_json::Value::as_str)
            && let Some(label) = normalize_source_label(s)
        {
            return Some(label);
        }
    }
    if let Some(meta) = obj.get("metadata").and_then(serde_json::Value::as_object) {
        for key in ["author", "source", "repository", "homepage"] {
            if let Some(s) = meta.get(key).and_then(serde_json::Value::as_str)
                && let Some(label) = normalize_source_label(s)
            {
                return Some(label);
            }
        }
    }
    None
}

fn read_skill_license_text(probe: &dyn PlaceholderProbe, skill_dir: &Path) -> Option<String> {
    for name in [
        "LICENSE",
        "LICENSE.md",
        "LICENSE.txt",
        "NOTICE",
        "NOTICE.txt",
    ] {
        let p = skill_dir.join(name);
        if let ReadOutcome::Text { text, .. } = fsio::read_text(probe, &p)
            && !text.trim().is_empty()
        {
            return Some(text);
        }
    }
    None
}

fn match_official_text(raw: &str) -> Option<Publisher> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("written and published by apple")
        || lower.contains("published by apple")
        || lower.contains("apple inc.")
        || lower.contains("copyright apple")
    {
        return Some(Publisher::Apple);
    }
    if lower.contains("written and published by anthropic")
        || lower.contains("published by anthropic")
        || lower.contains("written by anthropic")
        || lower.contains("anthropic, pbc")
        || lower.contains("anthropic pbc")
    {
        return Some(Publisher::Anthropic);
    }
    if lower.contains("written and published by openai")
        || lower.contains("published by openai")
        || lower.contains("written by openai")
        || lower.contains("openai, inc")
        || lower.contains("openai llc")
    {
        return Some(Publisher::Openai);
    }
    if lower.contains("written and published by google")
        || lower.contains("published by google")
        || lower.contains("written by google")
        || lower.contains("google llc")
        || lower.contains("google inc.")
    {
        return Some(Publisher::Google);
    }
    None
}

fn detect_official_publisher(text: Option<&str>, license_text: Option<&str>) -> Option<Publisher> {
    if let Some(raw) = text {
        let body = frontmatter::split(raw).body.trim_start();
        let opening: String = body.chars().take(600).collect();
        if let Some(pub_kind) = match_official_text(&opening) {
            return Some(pub_kind);
        }
    }
    if let Some(lic) = license_text {
        let head: String = lic.chars().take(600).collect();
        if let Some(pub_kind) = match_official_text(&head) {
            return Some(pub_kind);
        }
    }
    None
}

fn extract_package_json_publisher(
    probe: &dyn PlaceholderProbe,
    skill_dir: &Path,
) -> Option<String> {
    let p = skill_dir.join("package.json");
    let ReadOutcome::Text { text, .. } = fsio::read_text(probe, &p) else {
        return None;
    };
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    let obj = val.as_object()?;
    if let Some(repo) = obj.get("repository") {
        let raw = repo
            .as_str()
            .or_else(|| repo.get("url").and_then(serde_json::Value::as_str));
        if let Some(label) = raw.and_then(normalize_source_label) {
            return Some(label);
        }
    }
    if let Some(author) = obj.get("author") {
        let raw = author
            .as_str()
            .or_else(|| author.get("name").and_then(serde_json::Value::as_str));
        if let Some(label) = raw.and_then(normalize_source_label) {
            return Some(label);
        }
    }
    None
}

fn extract_license_copyright_publisher(license_text: Option<&str>) -> Option<String> {
    let lic = license_text?;
    for line in lic.lines().take(20) {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let rest = if let Some(pos) = lower.find("copyright") {
            trimmed[pos + "copyright".len()..].trim()
        } else {
            continue;
        };
        let rest = rest
            .trim_start_matches("(c)")
            .trim_start_matches("(C)")
            .trim_start_matches('©')
            .trim();
        // Strip leading year / year-range tokens (e.g. "2024", "2023-2026,").
        let holder = rest
            .split_whitespace()
            .skip_while(|tok| {
                let clean = tok.trim_matches(|c: char| matches!(c, ',' | '-' | '–' | '—' | '.'));
                !clean.is_empty() && clean.bytes().all(|b| b.is_ascii_digit())
            })
            .collect::<Vec<_>>()
            .join(" ");
        let holder = holder
            .trim_matches(|c: char| matches!(c, '.' | ',' | ';' | '<' | '>'))
            .trim();
        let h_lower = holder.to_ascii_lowercase();
        if holder.is_empty()
            || holder.len() > 80
            || h_lower.contains("your name")
            || h_lower.contains("copyright holder")
            || h_lower == "author"
            || h_lower == "authors"
            || h_lower.contains("all rights reserved")
        {
            continue;
        }
        return Some(holder.to_owned());
    }
    None
}

fn extract_readme_repo_publisher(probe: &dyn PlaceholderProbe, skill_dir: &Path) -> Option<String> {
    for name in ["README.md", "readme.md"] {
        let p = skill_dir.join(name);
        let ReadOutcome::Text { text, .. } = fsio::read_text(probe, &p) else {
            continue;
        };
        for tok in text.split(|c: char| {
            c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | '<' | '>')
        }) {
            let low = tok.to_ascii_lowercase();
            if (low.contains("github.com/") || low.contains("gitlab.com/"))
                && let Some(label) = normalize_source_label(tok)
                && label.contains('/')
            {
                return Some(label);
            }
        }
    }
    None
}

fn extract_git_origin_publisher(probe: &dyn PlaceholderProbe, skill_dir: &Path) -> Option<String> {
    let cfg = skill_dir.join(".git/config");
    let ReadOutcome::Text { text, .. } = fsio::read_text(probe, &cfg) else {
        return None;
    };
    let mut in_origin = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_origin = trimmed == r#"[remote "origin"]"#;
            continue;
        }
        if in_origin
            && let Some(url) = trimmed
                .strip_prefix("url")
                .map(str::trim)
                .and_then(|rest| rest.strip_prefix('='))
            && let Some(label) = normalize_source_label(url)
        {
            return Some(label);
        }
    }
    None
}

/// Resolve the effective context of one agent.
pub(crate) fn resolve_agent(input: &ResolveInput<'_>, adapter: &Adapter) -> Resolution {
    let spec = adapter.spec();
    let home = fsio::canonical_or_self(&adapter.home(input.env));
    let user_home = fsio::canonical_or_self(input.env.home());
    let (codex, codex_diag) = if spec.config_reader == ConfigReader::CodexToml {
        read_codex_config(input.probe.as_ref(), &home)
    } else {
        (CodexConfig::default(), None)
    };
    let skill_lock_sources = load_skill_lock_sources(
        input.probe.as_ref(),
        &user_home,
        &input.project.classify_root,
    );
    let source_overrides = crate::sources::load_sources(input.env.config_dir());
    let mut r = AgentResolver {
        input,
        spec,
        adapter,
        home,
        user_home,
        codex,
        entries: Vec::new(),
        meta: Vec::new(),
        seen_rules: HashSet::new(),
        seen_skills: HashSet::new(),
        seen_skill_content: HashSet::new(),
        skill_lock_sources,
        source_overrides,
        include_stack: Vec::new(),
        diagnostics: codex_diag.into_iter().collect(),
        trace: Vec::new(),
    };
    r.resolve_global();
    let chain = r.chain_dirs();
    r.resolve_project(&chain);
    r.resolve_descendants();
    r.apply_per_file_cap();
    r.apply_project_budget();
    r.apply_aggregate_tokens();
    r.resolve_skills(&chain);
    r.add_missing_lock_entries();
    r.finish()
}

impl AgentResolver<'_> {
    fn probe(&self) -> &dyn PlaceholderProbe {
        self.input.probe.as_ref()
    }

    fn diag(
        &mut self,
        code: &'static str,
        path: Option<&Path>,
        line: Option<usize>,
        message: String,
    ) {
        self.diagnostics.push(Diagnostic {
            code,
            path: path.map(fsio::path_string),
            line: line.and_then(|l| u32::try_from(l).ok()),
            message,
        });
    }

    fn note(&mut self, path: &Path, outcome: &str, detail: String) {
        self.trace.push(TraceLine {
            path: fsio::path_string(path),
            outcome: outcome.to_owned(),
            detail,
        });
    }

    fn project_budget(&self) -> (u64, String) {
        match (self.codex.project_doc_max_bytes, &self.codex.source) {
            (Some(v), Some(src)) => (v, fsio::path_string(src)),
            _ => (
                self.spec.limits.project_total_max_bytes,
                "adapter".to_owned(),
            ),
        }
    }

    fn expand(&self, raw: &str) -> PathBuf {
        self.input.env.expand(raw, &self.home)
    }

    // ---------------------------------------------------------------- walks

    fn location_label(&self, dir: &Path) -> String {
        let p = &self.input.project;
        if p.identity.repo_root.as_deref() == Some(dir) {
            "repo root".to_owned()
        } else if p.identity.canonical_path == dir {
            "cwd".to_owned()
        } else if dir == self.user_home {
            "home directory".to_owned()
        } else {
            format!("ancestor {}", self.input.env.display_path(dir))
        }
    }

    fn chain_dirs(&self) -> Vec<PathBuf> {
        let cwd = self.input.project.identity.canonical_path.clone();
        let mut dirs = Vec::new();
        match self.spec.rules.stop_at {
            StopAt::GitRoot => {
                let root = match &self.codex.root_markers {
                    Some(markers) if !markers.is_empty() => cwd
                        .ancestors()
                        .find(|d| {
                            markers
                                .iter()
                                .any(|m| fsio::node_kind(&d.join(m)) != NodeKind::Missing)
                        })
                        .map(Path::to_path_buf),
                    _ => self.input.project.identity.repo_root.clone(),
                };
                match root {
                    Some(root) if cwd.starts_with(&root) => {
                        for d in cwd.ancestors() {
                            dirs.push(d.to_path_buf());
                            if d == root {
                                break;
                            }
                        }
                    }
                    _ => dirs.push(cwd),
                }
            }
            StopAt::HomeOrMount => {
                let mut cur = cwd.as_path();
                while let Some(parent) = cur.parent() {
                    dirs.push(cur.to_path_buf());
                    if cur == self.user_home || !cissos_platform::same_device(cur, parent) {
                        break;
                    }
                    cur = parent;
                }
                if dirs.is_empty() {
                    dirs.push(cwd);
                }
            }
        }
        dirs.reverse();
        dirs
    }

    fn walk_files(&mut self, root: &Path, max_depth: usize) -> Vec<PathBuf> {
        if !matches!(
            fsio::node_kind(root),
            NodeKind::Dir | NodeKind::SymlinkToDir
        ) {
            return Vec::new();
        }
        if fsio::is_placeholder(self.probe(), root) {
            self.diag(
                "cloud.placeholder",
                Some(root),
                None,
                "directory is a cloud placeholder; not scanned".into(),
            );
            return Vec::new();
        }
        let probe = Arc::clone(&self.input.probe);
        let walker = ignore::WalkBuilder::new(root)
            .standard_filters(false)
            .hidden(false)
            .follow_links(false)
            .max_depth(Some(max_depth))
            .filter_entry(move |e| {
                if e.depth() == 0 {
                    return true;
                }
                let is_dir = e.file_type().is_some_and(|t| t.is_dir());
                !(is_dir && (is_hard_skip(e.file_name()) || probe.is_cloud_placeholder(e.path())))
            })
            .build();
        let mut out: Vec<PathBuf> = walker
            .filter_map(Result::ok)
            .filter(|e| e.depth() > 0 && e.file_type().is_some_and(|t| !t.is_dir()))
            .map(ignore::DirEntry::into_path)
            .collect();
        out.sort();
        out
    }

    fn expand_glob(&mut self, base: &Path, pattern: &str) -> Vec<PathBuf> {
        let (base, pattern) = match pattern.strip_prefix("~/") {
            Some(rest) => (self.user_home.clone(), rest.to_owned()),
            None => (base.to_path_buf(), pattern.to_owned()),
        };
        let parts: Vec<&str> = pattern.split('/').filter(|p| !p.is_empty()).collect();
        let split_at = parts
            .iter()
            .position(|p| has_glob_meta(p))
            .unwrap_or(parts.len());
        let walk_root = parts[..split_at].iter().fold(base, |acc, p| acc.join(p));
        let rest = parts[split_at..].join("/");
        if rest.is_empty() {
            return if fsio::node_kind(&walk_root) == NodeKind::Missing {
                Vec::new()
            } else {
                vec![walk_root]
            };
        }
        let Ok(glob) = GlobBuilder::new(&rest).literal_separator(true).build() else {
            self.diag(
                "adapter.invalid_glob",
                None,
                None,
                format!("invalid glob `{pattern}`"),
            );
            return Vec::new();
        };
        let matcher = glob.compile_matcher();
        let depth = if rest.contains("**") {
            16
        } else {
            parts.len() - split_at
        };
        self.walk_files(&walk_root, depth)
            .into_iter()
            .filter(|p| {
                p.strip_prefix(&walk_root)
                    .is_ok_and(|rel| matcher.is_match(rel))
            })
            .collect()
    }

    // ------------------------------------------------------------ discovery

    fn resolve_global(&mut self) {
        let env = self.input.env;
        let system: Vec<PathBuf> = self
            .spec
            .rules
            .system_files
            .for_os(env.os())
            .iter()
            .map(|raw| env.system_path(raw))
            .collect();
        for path in system {
            self.add_file(FileReq {
                path: &path,
                kind: EntryKind::Rule,
                scope: Scope::ManagedPolicy,
                policy: ModePolicy::Fixed(LoadMode::AlwaysOn),
                reason: "managed policy file (read-only)".into(),
                group: None,
                parent: None,
                depth: 0,
            });
        }
        let candidates: Vec<PathBuf> = self
            .spec
            .rules
            .global_files
            .iter()
            .map(|f| self.expand(f))
            .collect();
        self.select_files(
            &candidates,
            self.spec.rules.global_selection,
            Scope::Global,
            "global_files",
            "agent home",
        );
        let globs = self.spec.rules.global_rule_globs.clone();
        for (i, pattern) in globs.iter().enumerate() {
            let home = self.home.clone();
            for path in self.expand_glob(&home, pattern) {
                self.add_file(FileReq {
                    path: &path,
                    kind: EntryKind::Rule,
                    scope: Scope::Global,
                    policy: ModePolicy::Frontmatter,
                    reason: format!("matched global_rule_globs[{i}] `{pattern}`"),
                    group: None,
                    parent: None,
                    depth: 0,
                });
            }
        }
    }

    fn select_files(
        &mut self,
        candidates: &[PathBuf],
        selection: Selection,
        scope: Scope,
        label: &str,
        location: &str,
    ) {
        let group = format!("{label}:{location}");
        let mut winner: Option<String> = None;
        for (i, path) in candidates.iter().enumerate() {
            if !matches!(
                fsio::node_kind(path),
                NodeKind::File | NodeKind::SymlinkToFile | NodeKind::BrokenSymlink
            ) {
                self.note(path, "not_found", format!("{label}[{i}] in {location}"));
                continue;
            }
            let (policy, reason) = match (&winner, selection) {
                (Some(w), Selection::FirstMatch | Selection::FirstMatchPerDir) => (
                    ModePolicy::Fixed(LoadMode::Shadowed),
                    format!("shadowed by {w} ({label}: first match wins)"),
                ),
                _ => (
                    ModePolicy::Fixed(LoadMode::AlwaysOn),
                    format!("matched {label}[{i}] in {location}"),
                ),
            };
            let idx = self.add_file(FileReq {
                path,
                kind: EntryKind::Rule,
                scope,
                policy,
                reason,
                group: Some(group.clone()),
                parent: None,
                depth: 0,
            });
            if idx.is_some() && winner.is_none() && selection != Selection::All {
                winner = Some(self.input.env.display_path(path));
            }
        }
    }

    fn resolve_project(&mut self, chain: &[PathBuf]) {
        let mut files = self.spec.rules.project_files.clone();
        files.extend(self.codex.fallback_filenames.iter().cloned());
        let globs = self.spec.rules.project_rule_globs.clone();
        for dir in chain {
            let location = self.location_label(dir);
            let candidates: Vec<PathBuf> = files.iter().map(|f| dir.join(f)).collect();
            self.select_files(
                &candidates,
                self.spec.rules.project_selection,
                Scope::Project,
                "project_files",
                &location,
            );
            for (i, pattern) in globs.iter().enumerate() {
                for path in self.expand_glob(dir, pattern) {
                    self.add_file(FileReq {
                        path: &path,
                        kind: EntryKind::Rule,
                        scope: Scope::Project,
                        policy: ModePolicy::Frontmatter,
                        reason: format!(
                            "matched project_rule_globs[{i}] `{pattern}` in {location}"
                        ),
                        group: None,
                        parent: None,
                        depth: 0,
                    });
                }
            }
        }
    }

    fn resolve_descendants(&mut self) {
        if self.spec.rules.descendant_files.is_empty() {
            return;
        }
        let cwd = self.input.project.identity.canonical_path.clone();
        let names = self.spec.rules.descendant_files.clone();
        for path in self.walk_files(&cwd, DESCENDANT_MAX_DEPTH) {
            let in_subdir = path.parent().is_some_and(|p| p != cwd);
            let name_ok = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| names.iter().any(|x| x == n));
            if in_subdir && name_ok {
                self.add_file(FileReq {
                    path: &path,
                    kind: EntryKind::Rule,
                    scope: Scope::Project,
                    policy: ModePolicy::Fixed(LoadMode::ConditionalLazy),
                    reason:
                        "subdirectory file below cwd (loaded lazily when the agent works there)"
                            .into(),
                    group: None,
                    parent: None,
                    depth: 0,
                });
            }
        }
    }

    // ---------------------------------------------------------- classification

    fn classify(
        &self,
        canonical: &Path,
        scope: Scope,
        text: Option<&str>,
        is_dir: bool,
    ) -> (Origin, SyncState) {
        let key = fsio::path_string(canonical);
        if let Some(entry) = self.input.lock.and_then(|l| l.entries.get(&key)) {
            let disk = match entry.kind {
                RenderKind::File1to1 | RenderKind::FileCompiled => text.map(sha256_text_lf),
                RenderKind::FencedBlock => text.and_then(|t| {
                    let id = entry.fence_id.as_deref()?;
                    fence::parse(t)
                        .ok()?
                        .into_iter()
                        .find(|b| b.id == id)
                        .map(|b| b.payload_sha256())
                }),
                RenderKind::SkillBundle => bundle::bundle_digest(
                    canonical,
                    &self.spec.skills.manifest_filename,
                    self.probe(),
                ),
            };
            let state = if disk.as_ref() == Some(&entry.content_sha256) {
                SyncState::Verified
            } else {
                SyncState::Drifted
            };
            return (Origin::CentralManaged, state);
        }
        let project = self.input.project;
        let origin = if scope == Scope::Project && canonical.starts_with(&project.classify_root) {
            let local_name = canonical
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.to_ascii_lowercase().ends_with(".local.md"));
            if local_name || project.ignore.is_ignored(canonical, is_dir) {
                Origin::RepoLocal
            } else {
                Origin::RepoCommitted
            }
        } else {
            Origin::UnmanagedSurprise
        };
        (origin, SyncState::Unmanaged)
    }

    fn mode_from_frontmatter(&mut self, path: &Path, text: &str) -> (LoadMode, Vec<String>) {
        let style = self.spec.rules.rule_frontmatter;
        if style == RuleFrontmatter::None {
            return (LoadMode::AlwaysOn, Vec::new());
        }
        let Some(yaml) = frontmatter::split(text).yaml else {
            return (LoadMode::AlwaysOn, Vec::new());
        };
        let fm: AgentRuleFrontmatter = match frontmatter::parse(yaml) {
            Ok(fm) => fm,
            Err(e) => {
                self.diag(
                    "frontmatter.malformed",
                    Some(path),
                    Some(1),
                    format!("{e}; treated as always-on"),
                );
                return (LoadMode::AlwaysOn, Vec::new());
            }
        };
        let (mode, globs) = match style {
            RuleFrontmatter::ClaudePaths => {
                match fm.paths.map(frontmatter::StringOrList::into_items) {
                    Some(globs) if !globs.is_empty() => (LoadMode::ConditionalGlob, globs),
                    _ => (LoadMode::AlwaysOn, Vec::new()),
                }
            }
            RuleFrontmatter::AntigravityTrigger => match fm.trigger.as_deref().map(str::trim) {
                None | Some("always_on" | "") => (LoadMode::AlwaysOn, Vec::new()),
                Some("glob") => {
                    let globs = fm
                        .globs
                        .map(frontmatter::StringOrList::into_items)
                        .unwrap_or_default();
                    if globs.is_empty() {
                        self.diag(
                            "frontmatter.missing_globs",
                            Some(path),
                            Some(1),
                            "trigger `glob` without `globs`".into(),
                        );
                    }
                    (LoadMode::ConditionalGlob, globs)
                }
                Some("model_decision" | "manual") => (LoadMode::ConditionalLazy, Vec::new()),
                Some(other) => {
                    self.diag(
                        "frontmatter.unknown_trigger",
                        Some(path),
                        Some(1),
                        format!("unknown trigger `{other}`; treated as always-on"),
                    );
                    (LoadMode::AlwaysOn, Vec::new())
                }
            },
            RuleFrontmatter::None => (LoadMode::AlwaysOn, Vec::new()),
        };
        for g in &globs {
            if globset::Glob::new(g).is_err() {
                self.diag(
                    "frontmatter.invalid_glob",
                    Some(path),
                    Some(1),
                    format!("invalid glob `{g}`"),
                );
            }
        }
        (mode, globs)
    }

    // -------------------------------------------------------------- entries

    #[allow(clippy::too_many_lines)]
    fn add_file(&mut self, req: FileReq<'_>) -> Option<usize> {
        let path = req.path;
        let node = fsio::node_kind(path);
        match node {
            NodeKind::Missing => {
                self.note(path, "not_found", req.reason);
                return None;
            }
            NodeKind::BrokenSymlink => {
                self.diag(
                    "read.broken_symlink",
                    Some(path),
                    None,
                    "symlink target does not exist".into(),
                );
                return None;
            }
            NodeKind::Dir | NodeKind::SymlinkToDir | NodeKind::Other => {
                self.note(path, "not_a_file", req.reason);
                return None;
            }
            NodeKind::File | NodeKind::SymlinkToFile => {}
        }
        let symlink_target = (node == NodeKind::SymlinkToFile)
            .then(|| std::fs::read_link(path).ok().map(|t| fsio::path_string(&t)))
            .flatten();
        let canonical = fsio::canonical_or_self(path);
        if self.include_stack.contains(&canonical) {
            self.diag(
                "include.cycle",
                Some(path),
                None,
                "include cycle detected; not expanded again".into(),
            );
            return None;
        }
        if self.spec.rules.dedup_by_canonical_path && !self.seen_rules.insert(canonical.clone()) {
            self.note(
                path,
                "duplicate",
                "same canonical path already loaded".into(),
            );
            return None;
        }
        let (text, bytes) = match fsio::read_text(self.probe(), path) {
            ReadOutcome::Text { text, bytes } => (Some(text), bytes),
            ReadOutcome::Placeholder => {
                self.diag(
                    "cloud.placeholder",
                    Some(path),
                    None,
                    "cloud placeholder; contents not read (0 bytes counted)".into(),
                );
                (None, 0)
            }
            ReadOutcome::NotFound => return None,
            ReadOutcome::TooLarge { bytes } => {
                self.diag(
                    "read.too_large",
                    Some(path),
                    None,
                    format!("{bytes} bytes exceeds the read limit; skipped"),
                );
                return None;
            }
            ReadOutcome::Error(e) => {
                self.diag("read.error", Some(path), None, e.kind().to_string());
                return None;
            }
        };
        let (mode, globs) = match (req.policy, text.as_deref()) {
            (ModePolicy::Fixed(m), _) => (m, Vec::new()),
            (ModePolicy::Frontmatter, Some(t)) => self.mode_from_frontmatter(path, t),
            (ModePolicy::Frontmatter, None) => (LoadMode::AlwaysOn, Vec::new()),
        };
        let (origin, mut sync) = self.classify(&canonical, req.scope, text.as_deref(), false);
        let (est, parity_hash, fenced_parity_hashes, sha) = if let Some(t) = text.as_deref() {
            let body = frontmatter::split(t).body;
            let trimmed = normalize_lf(body);
            let trimmed = trimmed.trim();
            let parity = (!trimmed.is_empty()).then(|| sha256_text_lf(trimmed));
            let mut fenced = Vec::new();
            if fence::has_markers(t)
                && let Ok(blocks) = fence::parse(t)
            {
                for b in blocks {
                    let payload = b.payload.trim();
                    if !payload.is_empty() {
                        fenced.push(sha256_text_lf(payload));
                    }
                }
            }
            (
                tokens::estimate_tokens(t),
                parity,
                fenced,
                Some(sha256_text_lf(t)),
            )
        } else {
            sync = SyncState::CloudPlaceholder;
            (0, None, Vec::new(), None)
        };
        let counts = text.is_some() && mode != LoadMode::Shadowed;
        let (mut publisher, mut publisher_name) =
            classify_publisher(path, &canonical, symlink_target.as_deref());
        let canon_key = fsio::path_string(&canonical);
        let path_key = fsio::path_string(path);
        if let Some(ov) = self
            .source_overrides
            .get(&canon_key)
            .or_else(|| self.source_overrides.get(&path_key))
        {
            publisher = ov.publisher;
            publisher_name.clone_from(&ov.name);
        }
        let pullable = self.input.lock.is_some_and(|lock| {
            lock.entries
                .get(&canon_key)
                .is_some_and(|le| le.kind == RenderKind::File1to1 && le.source_ids.len() == 1)
        });
        let entry = ContextEntry {
            path: fsio::path_string(path),
            canonical_path: Some(fsio::path_string(&canonical)),
            symlink_target,
            kind: req.kind,
            scope: req.scope,
            origin,
            publisher,
            publisher_name,
            load_mode: mode,
            sync_state: sync,
            bytes,
            loaded_bytes: if counts && mode.is_eager() { bytes } else { 0 },
            est_tokens: if counts { est } else { 0 },
            reason: req.reason,
            globs,
            included_by: req
                .parent
                .and_then(|p| self.entries.get(p))
                .map(|p| p.path.clone()),
            include_depth: req.depth,
            skill: None,
            content_sha256: sha,
            pullable,
        };
        let idx = self.entries.len();
        self.entries.push(entry);
        self.meta.push(EntryMeta {
            body: text.clone(),
            parity_hash,
            fenced_parity_hashes,
            group: req.group,
            parent: req.parent,
            budget: None,
            canonical: canonical.clone(),
            skill_dir_name: None,
        });
        if let Some(t) = text
            && mode != LoadMode::Shadowed
            && self.spec.rules.include_syntax != IncludeSyntax::None
        {
            self.include_stack.push(canonical);
            self.expand_includes(idx, path, &t, req.scope, req.depth);
            self.include_stack.pop();
        }
        Some(idx)
    }

    fn expand_includes(
        &mut self,
        parent: usize,
        parent_path: &Path,
        text: &str,
        scope: Scope,
        depth: u32,
    ) {
        let base = parent_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let max = self.spec.rules.include_max_depth;
        for inc in includes::find_includes(text, self.spec.rules.include_syntax) {
            if depth + 1 > max {
                self.diag(
                    "include.depth_limit",
                    Some(parent_path),
                    Some(inc.line),
                    format!(
                        "include depth limit ({max}) reached; `{}` not expanded",
                        inc.target
                    ),
                );
                continue;
            }
            let target = self.input.env.expand(&inc.target, &base);
            if fsio::node_kind(&target) == NodeKind::Missing {
                self.diag(
                    "include.unresolved",
                    Some(parent_path),
                    Some(inc.line),
                    format!("include target `{}` not found", inc.target),
                );
                continue;
            }
            let mode = self
                .entries
                .get(parent)
                .map_or(LoadMode::AlwaysOn, |e| e.load_mode);
            let parent_display = self.input.env.display_path(parent_path);
            self.add_file(FileReq {
                path: &target,
                kind: EntryKind::Include,
                scope,
                policy: ModePolicy::Fixed(mode),
                reason: format!(
                    "included by {parent_display} line {} (depth {})",
                    inc.line,
                    depth + 1
                ),
                group: None,
                parent: Some(parent),
                depth: depth + 1,
            });
        }
    }

    // --------------------------------------------------------------- budgets

    /// Top-level rule followed by its (contiguous, depth-first) includes.
    fn groups(&self) -> Vec<Vec<usize>> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for (i, m) in self.meta.iter().enumerate() {
            if self.entries[i].kind == EntryKind::Skill {
                continue;
            }
            match (m.parent, groups.last_mut()) {
                (Some(_), Some(g)) => g.push(i),
                _ => groups.push(vec![i]),
            }
        }
        groups
    }

    fn truncate_entry(&mut self, idx: usize, take: u64, math: BudgetMath, why: &str) {
        let body = self.meta[idx].body.clone().unwrap_or_default();
        let prefix = tokens::prefix_within(&body, usize::try_from(take).unwrap_or(usize::MAX));
        let e = &mut self.entries[idx];
        e.load_mode = LoadMode::Truncated;
        e.loaded_bytes = take;
        e.est_tokens = tokens::estimate_tokens(prefix);
        e.reason = format!(
            "{}; truncated by {why} ({take} of {} bytes loaded)",
            e.reason, e.bytes
        );
        self.meta[idx].budget = Some(math);
    }

    fn apply_per_file_cap(&mut self) {
        let cap = self.spec.limits.per_file_max_bytes;
        if cap == 0 {
            return;
        }
        for group in self.groups() {
            let mut remaining = cap;
            for idx in group {
                let e = &self.entries[idx];
                if e.sync_state == SyncState::CloudPlaceholder || e.load_mode == LoadMode::Shadowed
                {
                    continue;
                }
                let size = e.bytes;
                let take = size.min(remaining);
                if take < size {
                    let math = BudgetMath {
                        limit_name: "per_file_max_bytes".into(),
                        limit: cap,
                        unit: "bytes".into(),
                        used_before: cap - remaining,
                        entry_size: size,
                        loaded: take,
                    };
                    if e.load_mode.is_eager() {
                        self.truncate_entry(idx, take, math, "per_file_max_bytes");
                    } else {
                        let p = PathBuf::from(&e.path);
                        self.meta[idx].budget = Some(math);
                        self.diag(
                            "budget.per_file_cap",
                            Some(&p),
                            None,
                            format!(
                                "exceeds the {cap}-byte per-file cap; only {take} bytes would load"
                            ),
                        );
                    }
                }
                remaining -= take;
            }
        }
    }

    fn apply_project_budget(&mut self) {
        let (limit, source) = self.project_budget();
        if limit == 0 {
            return;
        }
        let why = if source == "adapter" {
            "project_total_max_bytes".to_owned()
        } else {
            "project_doc_max_bytes".to_owned()
        };
        let exempt = self.spec.limits.global_exempt_from_project_budget;
        let mut remaining = limit;
        for idx in 0..self.entries.len() {
            let e = &self.entries[idx];
            let eligible = matches!(e.kind, EntryKind::Rule | EntryKind::Include)
                && e.load_mode == LoadMode::AlwaysOn
                && e.sync_state != SyncState::CloudPlaceholder
                && (e.scope == Scope::Project || !exempt);
            if !eligible {
                continue;
            }
            let size = e.bytes;
            let take = size.min(remaining);
            if take < size {
                let math = BudgetMath {
                    limit_name: why.clone(),
                    limit,
                    unit: "bytes".into(),
                    used_before: limit - remaining,
                    entry_size: size,
                    loaded: take,
                };
                self.truncate_entry(idx, take, math, &why);
            }
            remaining -= take;
        }
    }

    fn apply_aggregate_tokens(&mut self) {
        let limit = self.spec.limits.aggregate_rules_max_tokens;
        if limit == 0 {
            return;
        }
        let mut used: u64 = 0;
        let mut overflowed = false;
        for group in self.groups() {
            if !self.entries[group[0]].load_mode.is_eager() {
                continue;
            }
            let tokens: u64 = group.iter().map(|&i| self.entries[i].est_tokens).sum();
            if !overflowed && used + tokens <= limit {
                used += tokens;
                continue;
            }
            overflowed = true;
            for &idx in &group {
                let math = BudgetMath {
                    limit_name: "aggregate_rules_max_tokens".into(),
                    limit,
                    unit: "est_tokens".into(),
                    used_before: used,
                    entry_size: self.entries[idx].est_tokens,
                    loaded: 0,
                };
                match self.spec.limits.on_overflow {
                    OnOverflow::DemoteToPointer => {
                        let e = &mut self.entries[idx];
                        e.load_mode = LoadMode::DemotedToPointer;
                        e.loaded_bytes = 0;
                        e.est_tokens = 0;
                        e.reason = format!(
                            "{}; demoted to a pointer (aggregate rules budget of {limit} est. tokens exceeded)",
                            e.reason
                        );
                        self.meta[idx].budget = Some(math);
                    }
                    OnOverflow::Truncate | OnOverflow::WarnOnly => {
                        let p = PathBuf::from(&self.entries[idx].path);
                        self.meta[idx].budget = Some(math);
                        self.diag(
                            "budget.aggregate_tokens",
                            Some(&p),
                            None,
                            format!("exceeds the aggregate rules budget of {limit} est. tokens"),
                        );
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- skills

    fn resolve_skills(&mut self, chain: &[PathBuf]) {
        let env = self.input.env;
        let mut dirs: Vec<(PathBuf, Scope, String)> = Vec::new();
        for (i, raw) in self.spec.skills.global_dirs.iter().enumerate() {
            dirs.push((
                self.expand(raw),
                Scope::Global,
                format!("skills.global_dirs[{i}]"),
            ));
        }
        if self.spec.config_reader == ConfigReader::ClaudeJson {
            let (plugin_dirs, plugin_diags) =
                read_claude_plugin_skill_dirs(self.probe(), &self.home);
            self.diagnostics.extend(plugin_diags);
            for (plugin_key, path) in plugin_dirs {
                dirs.push((
                    path,
                    Scope::Global,
                    format!("claude.enabledPlugins[{plugin_key}]"),
                ));
            }
        }
        for (i, raw) in self
            .spec
            .skills
            .system_dirs
            .for_os(env.os())
            .iter()
            .enumerate()
        {
            dirs.push((
                env.system_path(raw),
                Scope::ManagedPolicy,
                format!("skills.system_dirs[{i}]"),
            ));
        }
        for dir in chain {
            for (i, raw) in self.spec.skills.project_dirs.iter().enumerate() {
                dirs.push((
                    dir.join(raw),
                    Scope::Project,
                    format!("skills.project_dirs[{i}]"),
                ));
            }
        }
        for (dir, scope, label) in dirs {
            self.scan_skill_dir(&dir, scope, &label);
        }
    }

    fn scan_skill_dir(&mut self, dir: &Path, scope: Scope, label: &str) {
        if !matches!(fsio::node_kind(dir), NodeKind::Dir | NodeKind::SymlinkToDir) {
            self.note(dir, "not_found", label.to_owned());
            return;
        }
        if fsio::is_placeholder(self.probe(), dir) {
            self.diag(
                "cloud.placeholder",
                Some(dir),
                None,
                "skill directory is a cloud placeholder; not scanned".into(),
            );
            return;
        }
        let Ok(read) = std::fs::read_dir(dir) else {
            self.diag(
                "read.error",
                Some(dir),
                None,
                "cannot list skill directory".into(),
            );
            return;
        };
        let mut children: Vec<PathBuf> = read
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.'))
            })
            .collect();
        children.sort();
        for child in children {
            if matches!(
                fsio::node_kind(&child),
                NodeKind::Dir | NodeKind::SymlinkToDir
            ) {
                self.add_skill(&child, scope, label);
            }
        }
    }

    fn is_duplicate_skill_content(
        &mut self,
        dir: &Path,
        scope: Scope,
        dir_name: &str,
        content_sha: Option<&Sha256Hex>,
    ) -> bool {
        if let Some(sha) = content_sha
            && !self
                .seen_skill_content
                .insert((scope, dir_name.to_ascii_lowercase(), sha.clone()))
        {
            self.note(
                dir,
                "duplicate",
                "identical skill copy already discovered via another directory".into(),
            );
            return true;
        }
        false
    }

    fn resolve_skill_publisher(
        &self,
        manifest: &Path,
        canonical_manifest: &Path,
        symlink_target: Option<&str>,
        dir_name: &str,
        skill_name: &str,
        text: Option<&str>,
    ) -> (Publisher, Option<String>) {
        let canon_key = fsio::path_string(canonical_manifest);
        let path_key = fsio::path_string(manifest);
        if let Some(ov) = self
            .source_overrides
            .get(&canon_key)
            .or_else(|| self.source_overrides.get(&path_key))
        {
            return (ov.publisher, ov.name.clone());
        }
        let (publisher, publisher_name) =
            classify_publisher(manifest, canonical_manifest, symlink_target);
        if publisher != Publisher::Local {
            return (publisher, publisher_name);
        }
        let skill_dir = canonical_manifest.parent();
        let license_text = skill_dir.and_then(|dir| read_skill_license_text(self.probe(), dir));
        if let Some(official) = detect_official_publisher(text, license_text.as_deref()) {
            return (official, None);
        }
        let lock_match = self
            .skill_lock_sources
            .get(dir_name)
            .or_else(|| self.skill_lock_sources.get(skill_name))
            .cloned();
        if let Some(src) = lock_match
            .or_else(|| extract_frontmatter_publisher(text))
            .or_else(|| skill_dir.and_then(|dir| extract_git_origin_publisher(self.probe(), dir)))
            .or_else(|| skill_dir.and_then(|dir| extract_package_json_publisher(self.probe(), dir)))
            .or_else(|| extract_license_copyright_publisher(license_text.as_deref()))
            .or_else(|| skill_dir.and_then(|dir| extract_readme_repo_publisher(self.probe(), dir)))
        {
            return (Publisher::ThirdParty, Some(src));
        }
        (Publisher::Local, None)
    }

    fn add_skill(&mut self, dir: &Path, scope: Scope, label: &str) {
        let manifest = dir.join(&self.spec.skills.manifest_filename);
        if fsio::node_kind(&manifest) == NodeKind::Missing {
            self.note(&manifest, "not_found", format!("{label}: no manifest"));
            return;
        }
        let canonical_dir = fsio::canonical_or_self(dir);
        if !self.seen_skills.insert(canonical_dir.clone()) {
            self.note(
                dir,
                "duplicate",
                "skill already discovered via another directory".into(),
            );
            return;
        }
        let dir_name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let symlink_target = (fsio::node_kind(dir) == NodeKind::SymlinkToDir)
            .then(|| std::fs::read_link(dir).ok().map(|t| fsio::path_string(&t)))
            .flatten();
        let placeholder = fsio::is_placeholder(self.probe(), dir);
        let read = if placeholder {
            ReadOutcome::Placeholder
        } else {
            fsio::read_text(self.probe(), &manifest)
        };
        let (text, bytes) = match read {
            ReadOutcome::Text { text, bytes } => (Some(text), bytes),
            ReadOutcome::Placeholder => {
                self.diag(
                    "cloud.placeholder",
                    Some(&manifest),
                    None,
                    "cloud placeholder; contents not read".into(),
                );
                (None, 0)
            }
            ReadOutcome::NotFound => return,
            ReadOutcome::TooLarge { bytes } => {
                self.diag(
                    "read.too_large",
                    Some(&manifest),
                    None,
                    format!("{bytes} bytes exceeds the read limit; skipped"),
                );
                return;
            }
            ReadOutcome::Error(e) => {
                self.diag("read.error", Some(&manifest), None, e.kind().to_string());
                return;
            }
        };
        let (meta, loaded, est) = self.skill_meta(&manifest, text.as_deref(), &dir_name);
        let content_sha = text.as_deref().map(sha256_text_lf);
        if self.is_duplicate_skill_content(dir, scope, &dir_name, content_sha.as_ref()) {
            return;
        }
        let (origin, mut sync) = self.classify(&canonical_dir, scope, None, true);
        if text.is_none() {
            sync = SyncState::CloudPlaceholder;
        }
        let canonical_manifest = canonical_dir.join(&self.spec.skills.manifest_filename);
        let (publisher, publisher_name) = self.resolve_skill_publisher(
            &manifest,
            &canonical_manifest,
            symlink_target.as_deref(),
            &dir_name,
            &meta.name,
            text.as_deref(),
        );
        self.entries.push(ContextEntry {
            path: fsio::path_string(&manifest),
            canonical_path: Some(fsio::path_string(&canonical_manifest)),
            symlink_target,
            kind: EntryKind::Skill,
            scope,
            origin,
            publisher,
            publisher_name,
            load_mode: LoadMode::MetadataOnly,
            sync_state: sync,
            bytes,
            loaded_bytes: loaded,
            est_tokens: est,
            reason: format!("skill discovered via {label}; frontmatter only"),
            globs: Vec::new(),
            included_by: None,
            include_depth: 0,
            skill: Some(meta),
            content_sha256: content_sha,
            pullable: false,
        });
        self.meta.push(EntryMeta {
            body: text,
            canonical: canonical_manifest,
            skill_dir_name: Some(dir_name),
            ..EntryMeta::default()
        });
    }

    /// Parse `SKILL.md` frontmatter: (metadata, loaded bytes, est. tokens).
    fn skill_meta(
        &mut self,
        manifest: &Path,
        text: Option<&str>,
        dir_name: &str,
    ) -> (SkillMeta, u64, u64) {
        let mut meta = SkillMeta {
            name: dir_name.to_owned(),
            description: None,
            disable_model_invocation: false,
        };
        let (mut loaded, mut est) = (0, 0);
        if let Some(t) = text {
            let split = frontmatter::split(t);
            match split.yaml {
                None => self.diag(
                    "skill.missing_frontmatter",
                    Some(manifest),
                    Some(1),
                    "SKILL.md has no YAML frontmatter".into(),
                ),
                Some(yaml) => match frontmatter::parse::<SkillFrontmatter>(yaml) {
                    Ok(fm) => {
                        if let Some(n) = fm.name.filter(|n| !n.trim().is_empty()) {
                            meta.name = n;
                        }
                        meta.description = fm.description;
                        meta.disable_model_invocation =
                            fm.disable_model_invocation.unwrap_or(false);
                    }
                    Err(e) => self.diag(
                        "frontmatter.malformed",
                        Some(manifest),
                        Some(1),
                        e.to_string(),
                    ),
                },
            }
            loaded = split.frontmatter_bytes as u64;
            est = tokens::estimate_tokens(t.get(..split.frontmatter_bytes).unwrap_or_default());
        }
        (meta, loaded, est)
    }

    fn add_missing_lock_entries(&mut self) {
        let Some(lock) = self.input.lock else { return };
        let root = self.input.project.classify_root.clone();
        for (key, le) in &lock.entries {
            if &le.agent != self.adapter.id() {
                continue;
            }
            let path = PathBuf::from(key);
            let global = path.starts_with(&self.home)
                || (path.starts_with(&self.user_home) && !path.starts_with(&root));
            if !(global || path.starts_with(&root)) || fsio::node_kind(&path) != NodeKind::Missing {
                continue;
            }
            let is_skill = le.kind == RenderKind::SkillBundle;
            self.entries.push(ContextEntry {
                path: key.clone(),
                canonical_path: Some(key.clone()),
                symlink_target: None,
                kind: if is_skill {
                    EntryKind::Skill
                } else {
                    EntryKind::Rule
                },
                scope: if global {
                    Scope::Global
                } else {
                    Scope::Project
                },
                origin: Origin::CentralManaged,
                publisher: Publisher::Local,
                publisher_name: None,
                load_mode: if is_skill {
                    LoadMode::MetadataOnly
                } else {
                    LoadMode::AlwaysOn
                },
                sync_state: SyncState::Missing,
                bytes: 0,
                loaded_bytes: 0,
                est_tokens: 0,
                reason: "recorded in lock.json but missing on disk".into(),
                globs: Vec::new(),
                included_by: None,
                include_depth: 0,
                skill: None,
                content_sha256: None,
                pullable: false,
            });
            self.meta.push(EntryMeta {
                canonical: path,
                ..EntryMeta::default()
            });
        }
    }

    fn finish(self) -> Resolution {
        let eager = self.entries.iter().filter(|e| e.load_mode.is_eager());
        let (total_bytes, total_est_tokens) =
            eager.fold((0, 0), |(b, t), e| (b + e.loaded_bytes, t + e.est_tokens));
        let (project_budget, _) = self.project_budget();
        let limits = &self.spec.limits;
        let nonzero = |v: u64| (v > 0).then_some(v);
        let per_file_warn_bytes = self
            .input
            .per_file_warn_override
            .unwrap_or(limits.per_file_warn_bytes);
        let report = AgentReport {
            agent: self.spec.id.clone(),
            display_name: self.spec.display_name.clone(),
            home: fsio::path_string(&self.home),
            total_bytes,
            total_est_tokens,
            budget_bytes: nonzero(project_budget),
            budget_est_tokens: nonzero(limits.aggregate_rules_max_tokens),
            per_file_max_bytes: nonzero(limits.per_file_max_bytes),
            truncated_count: self
                .entries
                .iter()
                .filter(|e| e.load_mode == LoadMode::Truncated)
                .count(),
            entry_count: self.entries.len(),
            entries_omitted: 0,
            warnings: self.diagnostics.iter().map(Diagnostic::render).collect(),
            entries: self.entries,
        };
        Resolution {
            report,
            meta: self.meta,
            diagnostics: self.diagnostics,
            trace: self.trace,
            per_file_warn_bytes,
        }
    }
}

#[cfg(test)]
mod publisher_tests {
    use super::*;

    #[test]
    fn classifies_official_vendors_plugins_and_local() {
        let (p, n) = classify_publisher(
            Path::new("/x/.codex/skills/add-app/SKILL.md"),
            Path::new("/x/.codex/skills/add-app/SKILL.md"),
            Some("/x/.claude/plugins/cache/claude-plugins-official/mcp-apps/0.1.0/skills/add-app"),
        );
        assert_eq!(p, Publisher::Anthropic);
        assert!(n.is_none());

        let (p, n) = classify_publisher(
            Path::new("/x/.codex/skills/.system/openai-docs/SKILL.md"),
            Path::new("/x/.codex/skills/.system/openai-docs/SKILL.md"),
            None,
        );
        assert_eq!(p, Publisher::Openai);
        assert!(n.is_none());

        let (p, n) = classify_publisher(
            Path::new("/x/.gemini/antigravity/builtin/skills/run-workflow/SKILL.md"),
            Path::new("/x/.gemini/antigravity/builtin/skills/run-workflow/SKILL.md"),
            None,
        );
        assert_eq!(p, Publisher::Google);
        assert!(n.is_none());

        let (p, n) = classify_publisher(
            Path::new("/x/.gemini/config/plugins/cloudflare/skills/wrangler/SKILL.md"),
            Path::new("/x/.gemini/config/plugins/cloudflare/skills/wrangler/SKILL.md"),
            None,
        );
        assert_eq!(p, Publisher::Plugin);
        assert_eq!(n.as_deref(), Some("cloudflare"));

        let (p, n) = classify_publisher(
            Path::new("/x/.agents/skills/my-custom/SKILL.md"),
            Path::new("/x/.agents/skills/my-custom/SKILL.md"),
            None,
        );
        assert_eq!(p, Publisher::Local);
        assert!(n.is_none());
    }

    #[test]
    fn discovers_only_enabled_user_scoped_claude_plugin_skills() {
        let Some(tmp) = tempfile::tempdir().ok() else {
            return;
        };
        let home = tmp.path().join(".claude");
        let official_dir = home.join("plugins/cache/claude-plugins-official/mcp-apps/0.1.0");
        let disabled_dir = home.join("plugins/cache/claude-plugins-official/disabled-plug/0.1.0");
        let project_dir = home.join("plugins/cache/other/proj-plug/1.0.0");

        for dir in [&official_dir, &disabled_dir, &project_dir] {
            let skill = dir.join("skills/demo");
            let _ = std::fs::create_dir_all(&skill);
            let _ = std::fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\n");
        }
        let settings = serde_json::json!({
            "enabledPlugins": {
                "mcp-apps@claude-plugins-official": true,
                "disabled-plug@claude-plugins-official": false,
                "proj-plug@other": true
            }
        });
        let installed = serde_json::json!({
            "version": 2,
            "plugins": {
                "mcp-apps@claude-plugins-official": [{
                    "scope": "user",
                    "installPath": official_dir.to_string_lossy()
                }],
                "disabled-plug@claude-plugins-official": [{
                    "scope": "user",
                    "installPath": disabled_dir.to_string_lossy()
                }],
                "proj-plug@other": [{
                    "scope": "project",
                    "installPath": project_dir.to_string_lossy()
                }]
            }
        });
        let _ = std::fs::create_dir_all(home.join("plugins"));
        let _ = std::fs::write(home.join("settings.json"), settings.to_string());
        let _ = std::fs::write(
            home.join("plugins/installed_plugins.json"),
            installed.to_string(),
        );

        let probe = crate::env::OsProbe;
        let (dirs, diags) = read_claude_plugin_skill_dirs(&probe, &home);
        assert!(diags.is_empty());
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0].0, "mcp-apps@claude-plugins-official");
        assert_eq!(dirs[0].1, official_dir.join("skills"));
    }

    #[test]
    fn normalizes_and_reads_third_party_skill_provenance() {
        assert_eq!(
            normalize_source_label("https://github.com/vercel-labs/skills.git").as_deref(),
            Some("vercel-labs/skills")
        );
        assert_eq!(
            normalize_source_label("git@github.com:twostraws/swiftui-agent-skill.git").as_deref(),
            Some("twostraws/swiftui-agent-skill")
        );
        assert_eq!(
            normalize_source_label("https://example.org/docs/guide").as_deref(),
            Some("example.org")
        );
        assert_eq!(normalize_source_label("http://localhost:3000/foo"), None);

        let fm = "---\nname: demo\nmetadata:\n  homepage: https://github.com/acme/demo-skill\n---\nbody\n";
        assert_eq!(
            extract_frontmatter_publisher(Some(fm)).as_deref(),
            Some("acme/demo-skill")
        );

        let Some(tmp) = tempfile::tempdir().ok() else {
            return;
        };
        let lock_dir = tmp.path().join(".agents");
        let _ = std::fs::create_dir_all(&lock_dir);
        let _ = std::fs::write(
            lock_dir.join(".skill-lock.json"),
            r#"{"skills":{"find-skills":{"source":"vercel-labs/skills","sourceType":"github"}}}"#,
        );
        let skill_dir = tmp.path().join("cloned-skill");
        let _ = std::fs::create_dir_all(skill_dir.join(".git"));
        let _ = std::fs::write(
            skill_dir.join(".git/config"),
            "[remote \"origin\"]\n\turl = https://github.com/octocat/hello-skill.git\n",
        );

        let probe = crate::env::OsProbe;
        let map = load_skill_lock_sources(&probe, tmp.path(), tmp.path());
        assert_eq!(
            map.get("find-skills").map(String::as_str),
            Some("vercel-labs/skills")
        );
        assert_eq!(
            extract_git_origin_publisher(&probe, &skill_dir).as_deref(),
            Some("octocat/hello-skill")
        );

        let long_desc = "a".repeat(1600);
        let apple_md = format!(
            "---\nname: app-intents-whats-new-27\ndescription: \"{long_desc}\"\n---\nThis guidance was written and published by Apple.\n"
        );
        assert_eq!(
            detect_official_publisher(Some(&apple_md), None),
            Some(Publisher::Apple)
        );
        assert_eq!(
            detect_official_publisher(
                Some("---\nname: my-app\n---\nBuilt my own Apple-themed app.\n"),
                None
            ),
            None
        );
        assert_eq!(
            detect_official_publisher(None, Some("Copyright (c) 2026 Google LLC\n")),
            Some(Publisher::Google)
        );
        assert_eq!(
            extract_license_copyright_publisher(Some(
                "MIT License\n\nCopyright (c) 2026 Jane Dev.\n"
            ))
            .as_deref(),
            Some("Jane Dev")
        );
        assert_eq!(
            extract_license_copyright_publisher(Some("Copyright (c) 2026 [your name]\n")),
            None
        );

        let pkg_dir = tmp.path().join("pkg-skill");
        let _ = std::fs::create_dir_all(&pkg_dir);
        let _ = std::fs::write(
            pkg_dir.join("package.json"),
            r#"{"repository":{"url":"https://github.com/vendor/pkg-skill.git"}}"#,
        );
        assert_eq!(
            extract_package_json_publisher(&probe, &pkg_dir).as_deref(),
            Some("vendor/pkg-skill")
        );

        let rd_dir = tmp.path().join("readme-skill");
        let _ = std::fs::create_dir_all(&rd_dir);
        let _ = std::fs::write(
            rd_dir.join("README.md"),
            "See https://github.com/example/readme-skill for details.\n",
        );
        assert_eq!(
            extract_readme_repo_publisher(&probe, &rd_dir).as_deref(),
            Some("example/readme-skill")
        );
    }
}
