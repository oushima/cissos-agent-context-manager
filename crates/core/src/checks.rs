//! Checks: parity, budgets, cross-OS case collisions, fenced-block
//! integrity, and the secret / local-path scanner (also used as the M2
//! pre-commit gate).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use regex::Regex;

use crate::error::CoreError;
use crate::fence;
use crate::report::Finding;
use crate::resolver::Resolution;
use crate::schema::manifest::{Manifest, SecretsConfig};
use crate::types::{AgentId, EntryKind, LoadMode, Scope, Severity, SyncState};

/// Inline pragma that suppresses one finding on the same or next line.
pub const IGNORE_PRAGMA: &str = "<!-- cissos:ignore-secret -->";

/// One scanner hit (the matched value is never stored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretHit {
    /// Finding code (for example `secret.aws_access_key`).
    pub code: &'static str,
    /// Human label.
    pub label: &'static str,
    /// 1-based line.
    pub line: u32,
}

#[derive(Debug)]
struct Rule {
    code: &'static str,
    label: &'static str,
    re: Regex,
}

/// Secret and hardcoded-home-path scanner.
#[derive(Debug)]
pub struct SecretScanner {
    rules: Vec<Rule>,
    allow: Vec<Regex>,
}

const SECRET_RULES: [(&str, &str, &str); 7] = [
    (
        "secret.aws_access_key",
        "AWS access key",
        r"AKIA[0-9A-Z]{16}",
    ),
    (
        "secret.github_token",
        "GitHub token",
        r"gh[pousr]_[A-Za-z0-9]{30,}",
    ),
    (
        "secret.github_token",
        "GitHub fine-grained token",
        r"github_pat_[A-Za-z0-9_]{20,}",
    ),
    (
        "secret.api_key",
        "OpenAI/Anthropic API key",
        r"sk-(?:proj-|ant-)?[A-Za-z0-9_-]{20,}",
    ),
    (
        "secret.google_api_key",
        "Google API key",
        r"AIza[0-9A-Za-z_-]{35}",
    ),
    (
        "secret.slack_token",
        "Slack token",
        r"xox[baprs]-[0-9A-Za-z-]{10,}",
    ),
    (
        "secret.private_key",
        "private key header",
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----",
    ),
];

const HOME_PATH_RULE: (&str, &str, &str) = (
    "path.local_home",
    "hardcoded home-directory path",
    r"(?i)(/Users/[A-Za-z0-9._-]+/|/home/[A-Za-z0-9._-]+/|[A-Z]:\\Users\\[A-Za-z0-9._-]+\\)",
);

impl SecretScanner {
    /// Build a scanner from `[secrets]` config.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidConfig`] for an invalid `allow_patterns`
    /// regex.
    pub fn new(cfg: &SecretsConfig) -> Result<Self, CoreError> {
        let mut specs: Vec<(&'static str, &'static str, &'static str)> = SECRET_RULES.to_vec();
        if cfg.block_local_home_paths {
            specs.push(HOME_PATH_RULE);
        }
        let rules = specs
            .into_iter()
            .map(|(code, label, pat)| {
                Regex::new(pat)
                    .map(|re| Rule { code, label, re })
                    .map_err(|e| {
                        CoreError::invalid_config("<built-in secret rules>", e.to_string())
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let allow = cfg
            .allow_patterns
            .iter()
            .map(|p| {
                Regex::new(p).map_err(|_| {
                    CoreError::invalid_config(
                        "manifest.toml",
                        format!("invalid secrets.allow_patterns regex `{p}`"),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { rules, allow })
    }

    /// Scan `text`. Matches allowed by `allow_patterns` or suppressed by
    /// [`IGNORE_PRAGMA`] (same or preceding line) are skipped.
    pub fn scan(&self, text: &str) -> Vec<SecretHit> {
        let mut hits = Vec::new();
        let mut prev_pragma = false;
        for (idx, line) in text.lines().enumerate() {
            let pragma = line.contains(IGNORE_PRAGMA);
            if !(pragma || prev_pragma) {
                for rule in &self.rules {
                    let flagged = rule
                        .re
                        .find_iter(line)
                        .any(|m| !self.allow.iter().any(|a| a.is_match(m.as_str())));
                    if flagged {
                        hits.push(SecretHit {
                            code: rule.code,
                            label: rule.label,
                            line: u32::try_from(idx + 1).unwrap_or(u32::MAX),
                        });
                    }
                }
            }
            prev_pragma = pragma && line.trim() == IGNORE_PRAGMA;
        }
        hits
    }
}

/// Group names that collide on case-insensitive file systems. Each returned
/// group has at least two distinct spellings.
pub fn find_case_collisions<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<Vec<String>> {
    let mut by_lower: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for name in names {
        by_lower
            .entry(name.to_lowercase())
            .or_default()
            .insert(name.to_owned());
    }
    by_lower
        .into_values()
        .filter(|set| set.len() > 1)
        .map(|set| set.into_iter().collect())
        .collect()
}

fn finding(
    code: &str,
    severity: Severity,
    agent: Option<&AgentId>,
    path: Option<&str>,
    line: Option<u32>,
    message: String,
) -> Finding {
    Finding {
        code: code.to_owned(),
        severity,
        agent: agent.cloned(),
        path: path.map(str::to_owned),
        line,
        message,
    }
}

fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn parity_findings(resolutions: &[Resolution], manifest: &Manifest, out: &mut Vec<Finding>) {
    let parity = &manifest.parity;
    if !parity.enabled || resolutions.len() < 2 {
        return;
    }
    let severity = if parity.require_same_global_rules {
        Severity::Error
    } else {
        Severity::Warning
    };
    let global_hashes: Vec<HashSet<_>> = resolutions
        .iter()
        .map(|r| {
            let mut set = HashSet::new();
            for (e, m) in r.report.entries.iter().zip(&r.meta) {
                if e.scope == Scope::Global
                    && matches!(e.kind, EntryKind::Rule | EntryKind::Include)
                {
                    if let Some(h) = &m.parity_hash {
                        set.insert(h.clone());
                    }
                    for h in &m.fenced_parity_hashes {
                        set.insert(h.clone());
                    }
                }
            }
            set
        })
        .collect();
    for (a_idx, a) in resolutions.iter().enumerate() {
        for (entry, meta) in a.report.entries.iter().zip(&a.meta) {
            let relevant = entry.scope == Scope::Global
                && matches!(entry.kind, EntryKind::Rule | EntryKind::Include)
                && entry.load_mode.is_eager();
            let Some(hash) = meta.parity_hash.as_ref().filter(|_| relevant) else {
                continue;
            };
            if parity.ignore_rule_ids.contains(&file_stem(&entry.path)) {
                continue;
            }
            for (b_idx, b) in resolutions.iter().enumerate() {
                if a_idx != b_idx && !global_hashes[b_idx].contains(hash) {
                    out.push(finding(
                        "parity.global_rule_missing",
                        severity,
                        Some(&b.report.agent),
                        Some(&entry.path),
                        None,
                        format!(
                            "global rule loaded by {} is not loaded by {} (no global file with identical content)",
                            a.report.agent, b.report.agent
                        ),
                    ));
                }
            }
        }
    }
}

fn budget_findings(r: &Resolution, manifest: &Manifest, out: &mut Vec<Finding>) {
    let agent = Some(&r.report.agent);
    let trunc_sev = if manifest.budgets.fail_on_truncation {
        Severity::Error
    } else {
        Severity::Warning
    };
    for e in &r.report.entries {
        match e.load_mode {
            LoadMode::Truncated => out.push(finding(
                "budget.truncated",
                trunc_sev,
                agent,
                Some(&e.path),
                None,
                format!("truncated: {} of {} bytes loaded", e.loaded_bytes, e.bytes),
            )),
            LoadMode::DemotedToPointer => out.push(finding(
                "budget.demoted",
                Severity::Warning,
                agent,
                Some(&e.path),
                None,
                "demoted to a pointer: aggregate rules budget exceeded".into(),
            )),
            _ => {}
        }
        if r.per_file_warn_bytes > 0
            && e.bytes > r.per_file_warn_bytes
            && e.kind != EntryKind::Skill
        {
            out.push(finding(
                "budget.per_file_size",
                Severity::Warning,
                agent,
                Some(&e.path),
                None,
                format!(
                    "{} bytes exceeds the advisory {}-byte per-file threshold",
                    e.bytes, r.per_file_warn_bytes
                ),
            ));
        }
    }
    if let Some(limit) = manifest.budgets.warn_total_est_tokens
        && r.report.total_est_tokens > limit
    {
        out.push(finding(
            "budget.total_est_tokens",
            Severity::Warning,
            agent,
            None,
            None,
            format!(
                "~{} est. tokens at session start exceeds the advisory {limit}",
                r.report.total_est_tokens
            ),
        ));
    }
    for d in &r.diagnostics {
        out.push(finding(
            d.code,
            Severity::Warning,
            agent,
            d.path.as_deref(),
            d.line,
            d.message.clone(),
        ));
    }
}

fn collision_findings(r: &Resolution, out: &mut Vec<Finding>) {
    let agent = Some(&r.report.agent);
    let mut by_dir: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in r
        .report
        .entries
        .iter()
        .filter(|e| e.kind != EntryKind::Skill)
    {
        let p = Path::new(&e.path);
        if let (Some(dir), Some(name)) = (p.parent(), p.file_name()) {
            by_dir
                .entry(dir.to_string_lossy().into_owned())
                .or_default()
                .push(name.to_string_lossy().into_owned());
        }
    }
    for (dir, names) in &by_dir {
        for group in find_case_collisions(names.iter().map(String::as_str)) {
            out.push(finding(
                "case_collision",
                Severity::Error,
                agent,
                Some(dir),
                None,
                format!(
                    "names collide on case-insensitive file systems: {}",
                    group.join(", ")
                ),
            ));
        }
    }
    let skill_names = r.meta.iter().filter_map(|m| m.skill_dir_name.as_deref());
    for group in find_case_collisions(skill_names) {
        out.push(finding(
            "case_collision",
            Severity::Error,
            agent,
            None,
            None,
            format!(
                "skill names collide on case-insensitive file systems: {}",
                group.join(", ")
            ),
        ));
    }
}

/// Run every check. Files shared by several agents are scanned once.
pub(crate) fn run_checks(
    resolutions: &[Resolution],
    manifest: &Manifest,
    scanner: &SecretScanner,
) -> Vec<Finding> {
    let mut out = Vec::new();
    parity_findings(resolutions, manifest, &mut out);
    let mut seen_files: HashSet<&Path> = HashSet::new();
    for r in resolutions {
        budget_findings(r, manifest, &mut out);
        collision_findings(r, &mut out);
        for (e, m) in r.report.entries.iter().zip(&r.meta) {
            let Some(body) = m.body.as_deref() else {
                continue;
            };
            if e.sync_state == SyncState::CloudPlaceholder
                || !seen_files.insert(m.canonical.as_path())
            {
                continue;
            }
            for hit in scanner.scan(body) {
                if hit.code == "path.local_home" && e.publisher.is_vendor_or_plugin() {
                    // Vendor/plugin skill docs are read-only upstream files that often contain example paths.
                    continue;
                }
                let msg = if hit.code == "path.local_home" {
                    "hardcoded home-directory path; use ${HOME} or ${WORKSPACE} instead".to_owned()
                } else {
                    format!("possible {} (value redacted)", hit.label)
                };
                out.push(finding(
                    hit.code,
                    Severity::Error,
                    None,
                    Some(&e.path),
                    Some(hit.line),
                    msg,
                ));
            }
            if fence::has_markers(body)
                && let Err(err) = fence::parse(body)
            {
                let line = u32::try_from(err.line()).ok();
                out.push(finding(
                    "fence.corrupt",
                    Severity::Error,
                    None,
                    Some(&e.path),
                    line,
                    err.to_string(),
                ));
            }
        }
    }
    out.sort_by(|a, b| {
        (b.severity, &a.code, &a.path, a.line, &a.agent)
            .cmp(&(a.severity, &b.code, &b.path, b.line, &b.agent))
    });
    out.dedup();
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn scanner() -> SecretScanner {
        SecretScanner::new(&SecretsConfig::default()).unwrap()
    }

    #[test]
    fn detects_secret_shapes_built_at_runtime() {
        let aws = format!("key = {}{}", "AKIA", "ABCDEFGHIJKLMNOP");
        let gh = format!("token {}{}", "ghp_", "a".repeat(36));
        let pk = format!("-----BEGIN {} PRIVATE KEY-----", "RSA");
        let text = format!("{aws}\n{gh}\n{pk}\n");
        let codes: Vec<&str> = scanner().scan(&text).iter().map(|h| h.code).collect();
        assert_eq!(
            codes,
            [
                "secret.aws_access_key",
                "secret.github_token",
                "secret.private_key"
            ]
        );
    }

    #[test]
    fn detects_home_paths_and_honors_pragma() {
        let home = format!("see /{}/{}/notes.md", "Users", "someone");
        let text = format!("{home}\n{home} {IGNORE_PRAGMA}\n{IGNORE_PRAGMA}\n{home}\n{home}\n");
        let lines: Vec<u32> = scanner().scan(&text).iter().map(|h| h.line).collect();
        assert_eq!(lines, [1, 5]);
    }

    #[test]
    fn allow_patterns_and_disabled_home_rule() {
        let cfg: Manifest = toml::from_str(
            "schema_version = 1\n[secrets]\nblock_local_home_paths = false\nallow_patterns = [\"^AKIAEXAMPLE\"]\n",
        )
        .unwrap();
        let s = SecretScanner::new(&cfg.secrets).unwrap();
        let text = format!("/{}/x/y\n{}{}\n", "home", "AKIAEXAMPLE", "ABCDEFGHI");
        assert_eq!(s.scan(&text), Vec::<SecretHit>::new());
    }

    #[test]
    fn case_collisions_group_distinct_spellings() {
        let groups = find_case_collisions(["Rules.md", "rules.md", "other.md", "other.md"]);
        assert_eq!(
            groups,
            vec![vec!["Rules.md".to_owned(), "rules.md".to_owned()]]
        );
    }
}
