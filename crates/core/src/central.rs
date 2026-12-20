//! Central Store loader (`store/rules/<id>.md` and `store/skills/<name>/`).
//!
//! Central rules store agent-agnostic YAML frontmatter (schema §3.2) and LF
//! markdown bodies. Skills store `SKILL.md` plus verbatim sibling assets.

use std::path::{Component, Path, PathBuf};

use globset::Glob;
use serde::Deserialize;

use crate::bundle;
use crate::env::PlaceholderProbe;
use crate::error::CoreError;
use crate::frontmatter;
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::hash::normalize_lf;
use crate::schema::manifest::Manifest;
use crate::types::{AgentId, ProfileId, RuleId, SkillId};

/// Scope of a central rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CentralScope {
    /// Global rule (applied to agent homes).
    #[default]
    Global,
    /// Project rule.
    Project,
}

/// Load mode of a central rule (translated per target agent when rendered).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CentralLoadMode {
    /// Always loaded at session start.
    #[default]
    AlwaysOn,
    /// Conditional on matching file globs.
    Glob,
    /// Loaded when the model decides it is relevant.
    ModelDecision,
    /// Manual invocation only.
    Manual,
}

impl CentralLoadMode {
    /// Canonical string representation in YAML frontmatter.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AlwaysOn => "always_on",
            Self::Glob => "glob",
            Self::ModelDecision => "model_decision",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawCentralRule {
    id: Option<String>,
    description: Option<String>,
    scope: CentralScope,
    load_mode: CentralLoadMode,
    globs: Vec<String>,
    agents: Option<Vec<String>>,
    profiles: Option<Vec<String>>,
    priority: Option<i32>,
}

/// One validated central rule (`store/rules/<id>.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CentralRule {
    /// Validated rule id.
    pub id: RuleId,
    /// Human description.
    pub description: String,
    /// Global or project.
    pub scope: CentralScope,
    /// Agent-agnostic load mode.
    pub load_mode: CentralLoadMode,
    /// File globs (used when `load_mode == Glob`).
    pub globs: Vec<String>,
    /// Target agent subset (empty = manifest `defaults.agents`).
    pub agents: Vec<AgentId>,
    /// Profile subset (`None` = all profiles).
    pub profiles: Option<Vec<ProfileId>>,
    /// Render order (lower first; tie-break by `id` asc).
    pub priority: i32,
    /// LF-normalized markdown body (without frontmatter).
    pub body: String,
    /// On-disk path inside the central store.
    pub path: PathBuf,
}

impl CentralRule {
    /// `true` if this rule targets `agent`.
    pub fn applies_to_agent(&self, agent: &AgentId) -> bool {
        self.agents.is_empty() || self.agents.contains(agent)
    }

    /// `true` if this rule applies to `profile` (considering both the rule's
    /// own `profiles:` field and the manifest `[profiles.<id>]` include/exclude
    /// lists).
    pub fn applies_to_profile(&self, profile: &ProfileId, manifest: &Manifest) -> bool {
        if let Some(allowed) = &self.profiles
            && !allowed.contains(profile)
        {
            return false;
        }
        if let Some(p) = manifest.profiles.get(profile) {
            return matches_patterns(self.id.as_str(), &p.include_rules, &p.exclude_rules);
        }
        true
    }

    /// Format the full central `.md` file (agent-agnostic YAML frontmatter + LF body).
    pub fn format_markdown(&self) -> String {
        use std::fmt::Write as _;
        let mut out = String::from("---\n");
        let _ = writeln!(out, "id: {}", self.id);
        if !self.description.is_empty() {
            let _ = writeln!(out, "description: {}", yaml_quote(&self.description));
        }
        let scope = match self.scope {
            CentralScope::Global => "global",
            CentralScope::Project => "project",
        };
        let _ = writeln!(out, "scope: {scope}");
        let _ = writeln!(out, "load_mode: {}", self.load_mode.as_str());
        if !self.globs.is_empty() {
            let items: Vec<String> = self.globs.iter().map(|g| yaml_quote(g)).collect();
            let _ = writeln!(out, "globs: [{}]", items.join(", "));
        }
        if !self.agents.is_empty() {
            let items: Vec<String> = self.agents.iter().map(|a| format!("\"{a}\"")).collect();
            let _ = writeln!(out, "agents: [{}]", items.join(", "));
        }
        if let Some(profiles) = &self.profiles {
            let items: Vec<String> = profiles.iter().map(|p| format!("\"{p}\"")).collect();
            let _ = writeln!(out, "profiles: [{}]", items.join(", "));
        }
        let _ = writeln!(out, "priority: {}\n---", self.priority);
        let body = normalize_lf(&self.body);
        out.push_str(body.as_ref());
        if !body.is_empty() && !body.ends_with('\n') {
            out.push('\n');
        }
        out
    }
}

/// One validated central skill bundle (`store/skills/<id>/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CentralSkill {
    /// Skill id (directory name).
    pub id: SkillId,
    /// Directory inside the central store.
    pub dir: PathBuf,
    /// Files inside the bundle (relative POSIX paths, hashes, `+x` bit).
    pub files: Vec<bundle::BundleFile>,
    /// Deterministic bundle digest.
    pub digest: crate::types::Sha256Hex,
}

impl CentralSkill {
    /// `true` if this skill is selected by `profile`.
    pub fn applies_to_profile(&self, profile: &ProfileId, manifest: &Manifest) -> bool {
        if let Some(p) = manifest.profiles.get(profile) {
            return matches_patterns(self.id.as_str(), &p.include_skills, &p.exclude_skills);
        }
        true
    }
}

fn yaml_quote(value: &str) -> String {
    let needs_quotes = value.is_empty()
        || value.contains([':', '#', '"', '\'', '[', ']', '{', '}', ',', '\n', '\r'])
        || value.starts_with([' ', '-', '?', '@', '`', '*'])
        || value.ends_with(' ');
    if !needs_quotes {
        return value.to_owned();
    }
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn matches_patterns(id: &str, include: &[String], exclude: &[String]) -> bool {
    let hit = |patterns: &[String]| {
        patterns
            .iter()
            .any(|pat| pat == id || Glob::new(pat).is_ok_and(|g| g.compile_matcher().is_match(id)))
    };
    hit(include) && !hit(exclude)
}

/// Reject any relative path containing `..`, root dir, or prefix components.
pub(crate) fn is_safe_rel_path(rel: &str) -> bool {
    let p = Path::new(rel);
    if rel.is_empty() || rel.contains('\\') || p.is_absolute() {
        return false;
    }
    p.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Load all central rules from `<store>/rules/*.md`, sorted by
/// `(priority asc, id asc)`.
///
/// # Errors
/// Returns [`CoreError::InvalidConfig`] on malformed frontmatter or invalid ids.
pub fn load_rules(
    store_path: &Path,
    manifest: &Manifest,
    probe: &dyn PlaceholderProbe,
) -> Result<Vec<CentralRule>, CoreError> {
    let rules_dir = store_path.join("rules");
    if !matches!(
        fsio::node_kind(&rules_dir),
        NodeKind::Dir | NodeKind::SymlinkToDir
    ) {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&rules_dir)
        .map_err(|e| CoreError::io(&rules_dir, e))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    paths.sort();

    let mut rules = Vec::with_capacity(paths.len());
    for path in paths {
        if fsio::node_kind(&path) == NodeKind::SymlinkToFile {
            return Err(CoreError::Safety(format!(
                "refusing symlink in central store: {}",
                path.display()
            )));
        }
        let text = match fsio::read_text(probe, &path) {
            ReadOutcome::Text { text, .. } => text,
            ReadOutcome::Placeholder => return Err(CoreError::CloudPlaceholder { path }),
            ReadOutcome::NotFound => continue,
            ReadOutcome::TooLarge { .. } => {
                return Err(CoreError::invalid_config(&path, "rule file is too large"));
            }
            ReadOutcome::Error(e) => return Err(CoreError::io(&path, e)),
        };
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let split = frontmatter::split(&text);
        let raw: RawCentralRule = match split.yaml {
            Some(yaml) => frontmatter::parse(yaml)
                .map_err(|e| CoreError::invalid_config(&path, e.to_string()))?,
            None => RawCentralRule::default(),
        };
        let id: RuleId = raw
            .id
            .unwrap_or(stem)
            .parse()
            .map_err(|e: CoreError| CoreError::invalid_config(&path, e.to_string()))?;
        let agents: Vec<AgentId> = match raw.agents {
            Some(list) => list
                .into_iter()
                .map(|a| a.parse())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e: CoreError| CoreError::invalid_config(&path, e.to_string()))?,
            None => manifest.defaults.agents.clone(),
        };
        let profiles: Option<Vec<ProfileId>> = raw
            .profiles
            .map(|list| {
                list.into_iter()
                    .map(|p| p.parse())
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(|e: CoreError| CoreError::invalid_config(&path, e.to_string()))?;
        if raw.load_mode == CentralLoadMode::Glob && raw.globs.is_empty() {
            return Err(CoreError::invalid_config(
                &path,
                "load_mode `glob` requires non-empty `globs`",
            ));
        }
        rules.push(CentralRule {
            id,
            description: raw.description.unwrap_or_default(),
            scope: raw.scope,
            load_mode: raw.load_mode,
            globs: raw.globs,
            agents,
            profiles,
            priority: raw.priority.unwrap_or(100),
            body: normalize_lf(split.body).into_owned(),
            path,
        });
    }
    rules.sort_by(|a, b| (a.priority, &a.id).cmp(&(b.priority, &b.id)));
    Ok(rules)
}

/// Load all central skills from `<store>/skills/<name>/`. Rejects symlinks,
/// placeholders, and escaping relative paths with exit code 3.
///
/// # Errors
/// Returns [`CoreError::Safety`] on symlinks/path traversal, or config errors.
pub fn load_skills(
    store_path: &Path,
    probe: &dyn PlaceholderProbe,
) -> Result<Vec<CentralSkill>, CoreError> {
    let skills_dir = store_path.join("skills");
    if !matches!(
        fsio::node_kind(&skills_dir),
        NodeKind::Dir | NodeKind::SymlinkToDir
    ) {
        return Ok(Vec::new());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&skills_dir)
        .map_err(|e| CoreError::io(&skills_dir, e))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| !n.starts_with('.'))
        })
        .collect();
    entries.sort();

    let mut skills = Vec::new();
    for dir in entries {
        match fsio::node_kind(&dir) {
            NodeKind::SymlinkToDir | NodeKind::SymlinkToFile | NodeKind::BrokenSymlink => {
                return Err(CoreError::Safety(format!(
                    "refusing symlink inside central skills: {}",
                    dir.display()
                )));
            }
            NodeKind::Dir => {}
            _ => continue,
        }
        let manifest = dir.join("SKILL.md");
        if fsio::node_kind(&manifest) == NodeKind::Missing {
            continue;
        }
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let id: SkillId = name
            .parse()
            .map_err(|e: CoreError| CoreError::invalid_config(&dir, e.to_string()))?;
        let Some(files) = bundle::bundle_files(&dir, "SKILL.md", probe) else {
            return Err(CoreError::Safety(format!(
                "refusing skill bundle containing symlink, placeholder, or unreadable file: {}",
                dir.display()
            )));
        };
        for f in &files {
            if !is_safe_rel_path(&f.rel_path) {
                return Err(CoreError::Safety(format!(
                    "unsafe relative path `{}` in skill `{id}`",
                    f.rel_path
                )));
            }
        }
        let digest = bundle::digest_of(&files);
        skills.push(CentralSkill {
            id,
            dir,
            files,
            digest,
        });
    }
    Ok(skills)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::env::OsProbe;

    #[test]
    fn loads_rules_sorted_by_priority_then_id() {
        let dir = tempfile::tempdir().unwrap();
        let rdir = dir.path().join("rules");
        std::fs::create_dir_all(&rdir).unwrap();
        std::fs::write(
            rdir.join("zebra.md"),
            "---\nid: zebra\npriority: 50\nscope: global\nload_mode: always_on\n---\nZ\n",
        )
        .unwrap();
        std::fs::write(
            rdir.join("alpha.md"),
            "---\nid: alpha\npriority: 100\n---\nA\n",
        )
        .unwrap();
        std::fs::write(
            rdir.join("beta.md"),
            "---\nid: beta\npriority: 50\n---\nB\n",
        )
        .unwrap();
        let rules = load_rules(dir.path(), &Manifest::default(), &OsProbe).unwrap();
        let ids: Vec<&str> = rules.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["beta", "zebra", "alpha"]);
    }

    #[test]
    fn safe_rel_path_rejects_traversal_and_roots() {
        assert!(is_safe_rel_path("SKILL.md"));
        assert!(is_safe_rel_path("scripts/run.sh"));
        assert!(!is_safe_rel_path("../escape"));
        assert!(!is_safe_rel_path("a/../b"));
        assert!(!is_safe_rel_path("/abs/path"));
        assert!(!is_safe_rel_path("a\\b"));
        assert!(!is_safe_rel_path(""));
    }

    #[test]
    fn format_markdown_roundtrips() {
        let rule = CentralRule {
            id: "rust-std".parse().unwrap(),
            description: "Idiomatic Rust: errors & lints".into(),
            scope: CentralScope::Global,
            load_mode: CentralLoadMode::Glob,
            globs: vec!["**/*.rs".into()],
            agents: vec!["claude".parse().unwrap()],
            profiles: Some(vec!["personal".parse().unwrap()]),
            priority: 42,
            body: "Use Result.\n".into(),
            path: PathBuf::from("rust-std.md"),
        };
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("rules")).unwrap();
        std::fs::write(dir.path().join("rules/rust-std.md"), rule.format_markdown()).unwrap();
        let loaded = load_rules(dir.path(), &Manifest::default(), &OsProbe).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, rule.id);
        assert_eq!(loaded[0].description, rule.description);
        assert_eq!(loaded[0].globs, rule.globs);
        assert_eq!(loaded[0].priority, 42);
        assert_eq!(loaded[0].body, "Use Result.\n");
    }
}
