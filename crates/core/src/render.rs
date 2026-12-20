//! Rendering, planning, applying, pull-back, diffing, and adopting (M2).
//!
//! Safety guarantees:
//! - Every write acquires `state.lock` exclusively (5s timeout, exit 3).
//! - Every target is checked via `lstat` (symlink refusal unless
//!   `allow_symlink`), `platform::is_cloud_placeholder`, and drift against
//!   `lock.json` (halted without `force`).
//! - Writes go through same-directory `NamedTempFile` + `sync_all()` +
//!   bounded retry.
//! - Skill bundles copy `SKILL.md` LF-normalized and siblings verbatim
//!   preserving POSIX `+x`. Symlinks and escaping paths are refused (exit 3).
//! - Orphans are pruned ONLY when their on-disk hash still matches `lock.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::adapter::{Adapter, AdapterSet};
use crate::bundle;
use crate::central::{self, CentralLoadMode, CentralRule, CentralScope, CentralSkill};
use crate::env::{Env, PlaceholderProbe};
use crate::error::CoreError;
use crate::fence;
use crate::frontmatter;
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::hash::{normalize_lf, sha256_bytes, sha256_text_lf};
use crate::lockfile::{self, StateLock};
use crate::schema::adapter::RenderStrategy;
use crate::schema::lock::{LockEntry, LockFile, LockedFile};
use crate::schema::manifest::Manifest;
use crate::time;
use crate::types::{AgentId, ProfileId, RenderKind, Sha256Hex};

/// Kind of planned change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PlanAction {
    /// Target will be created.
    Create,
    /// Target will be updated.
    Update,
    /// Target is already up to date.
    Unchanged,
    /// Orphaned target matching `lock.json` will be removed.
    Prune,
    /// Target cannot be safely modified without intervention.
    Blocked,
}

/// One planned change for a single target path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct PlanItem {
    /// Canonical or planned target path.
    pub target: String,
    /// Target agent.
    pub agent: AgentId,
    /// Target kind.
    pub kind: RenderKind,
    /// Action.
    pub action: PlanAction,
    /// Central source ids rendered into this target.
    pub source_ids: Vec<String>,
    /// Fence id (for `fenced_block`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fence_id: Option<String>,
    /// Reason or blocking diagnostic.
    pub reason: String,
    /// Compact line diff preview (omitted when unchanged or skill bundle).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// Result of `plan` (no disk writes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct PlanReport {
    /// Active profile used for planning.
    pub profile: ProfileId,
    /// Planned actions in deterministic order.
    pub items: Vec<PlanItem>,
    /// True if any item is blocked.
    pub has_blocked: bool,
    /// Count of create/update/prune operations.
    pub change_count: usize,
}

/// Result of `apply`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct ApplyReport {
    /// Profile applied.
    pub profile: ProfileId,
    /// Created/updated targets.
    pub written: Vec<String>,
    /// Pruned targets.
    pub pruned: Vec<String>,
    /// Unchanged targets.
    pub unchanged: usize,
}

/// Diff between expected rendered content and current disk content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct DiffReport {
    /// Target path.
    pub target: String,
    /// Agent owning the target.
    pub agent: Option<AgentId>,
    /// Render kind.
    pub kind: Option<RenderKind>,
    /// Whether disk differs from expected (or lock).
    pub has_diff: bool,
    /// Unified diff text.
    pub unified: String,
}

/// One candidate discovered during `adopt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AdoptItem {
    /// Source unmanaged path on disk.
    pub source: String,
    /// Destination path in the central store.
    pub central_dest: String,
    /// Assigned rule or skill id.
    pub id: String,
    /// `rule` or `skill`.
    pub item_kind: String,
    /// Agent it came from.
    pub agent: AgentId,
    /// Whether it was written (`false` on dry-run).
    pub applied: bool,
}

/// Result of `adopt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AdoptReport {
    /// True when `--apply` wrote files.
    pub applied: bool,
    /// Timestamped backup directory created (when `applied`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_dir: Option<String>,
    /// Adopted items.
    pub items: Vec<AdoptItem>,
}

/// Options for `apply`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ApplyOptions {
    /// Overwrite drifted targets.
    pub force: bool,
    /// Allow writing through an existing symlink (never default).
    pub allow_symlink: bool,
}

/// Internal desired state for one target.
enum DesiredTarget {
    File {
        target: PathBuf,
        agent: AgentId,
        kind: RenderKind,
        source_ids: Vec<String>,
        fence_id: Option<String>,
        /// For `fenced_block`, this is the payload inside the fence.
        content: String,
        content_sha256: Sha256Hex,
    },
    Skill {
        target_dir: PathBuf,
        agent: AgentId,
        skill: CentralSkill,
    },
}

const DEFAULT_FENCE_ID: &str = "global-rules";

fn render_rule_for_agent(rule: &CentralRule, adapter: &Adapter) -> String {
    use std::fmt::Write as _;
    let body = normalize_lf(&rule.body);
    let body_trimmed = body.strip_suffix('\n').unwrap_or(body.as_ref());
    match adapter.spec().render.global_strategy {
        RenderStrategy::OneToOneDir => {
            // Antigravity frontmatter format.
            let mut fm = String::from("---\n");
            let _ = writeln!(fm, "trigger: {}", rule.load_mode.as_str());
            if rule.load_mode == CentralLoadMode::Glob && !rule.globs.is_empty() {
                let _ = writeln!(fm, "globs: \"{}\"", rule.globs.join(", "));
            }
            if !rule.description.is_empty() {
                let escaped = rule.description.replace('"', "\\\"");
                let _ = writeln!(fm, "description: \"{escaped}\"");
            }
            fm.push_str("---\n");
            if body_trimmed.is_empty() {
                fm
            } else {
                format!("{fm}{body_trimmed}\n")
            }
        }
        RenderStrategy::Compiled | RenderStrategy::FencedBlock => {
            let mut fm = String::new();
            if rule.load_mode == CentralLoadMode::Glob && !rule.globs.is_empty() {
                fm.push_str("---\npaths:\n");
                for g in &rule.globs {
                    let _ = writeln!(fm, "  - \"{g}\"");
                }
                fm.push_str("---\n");
            }
            if body_trimmed.is_empty() {
                fm
            } else {
                format!("{fm}{body_trimmed}\n")
            }
        }
    }
}

fn compile_rules(rules: &[&CentralRule]) -> String {
    let mut parts = Vec::new();
    for rule in rules {
        let body = normalize_lf(&rule.body);
        let trimmed = body.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_owned());
        }
    }
    parts.join("\n\n")
}

/// Produce a compact unified-style diff between `old` and `new`.
pub fn unified_diff(label: &str, old: &str, new: &str) -> String {
    use std::fmt::Write as _;
    let old_n = normalize_lf(old);
    let new_n = normalize_lf(new);
    if old_n == new_n {
        return String::new();
    }
    let old_lines: Vec<&str> = old_n.lines().collect();
    let new_lines: Vec<&str> = new_n.lines().collect();
    let mut out = format!("--- a/{label}\n+++ b/{label}\n");
    // Simple prefix/suffix hunk so diffs stay readable with zero extra deps.
    let mut prefix = 0usize;
    while prefix < old_lines.len()
        && prefix < new_lines.len()
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut old_end = old_lines.len();
    let mut new_end = new_lines.len();
    while old_end > prefix && new_end > prefix && old_lines[old_end - 1] == new_lines[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    let ctx_start = prefix.saturating_sub(2);
    let old_ctx_end = (old_end + 2).min(old_lines.len());
    let new_ctx_end = (new_end + 2).min(new_lines.len());
    let old_count = old_ctx_end - ctx_start;
    let new_count = new_ctx_end - ctx_start;
    let _ = writeln!(
        out,
        "@@ -{},{} +{},{} @@",
        ctx_start + 1,
        old_count,
        ctx_start + 1,
        new_count
    );
    for line in &old_lines[ctx_start..prefix] {
        out.push(' ');
        out.push_str(line);
        out.push('\n');
    }
    for line in &old_lines[prefix..old_end] {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in &new_lines[prefix..new_end] {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    for line in &old_lines[old_end..old_ctx_end] {
        out.push(' ');
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn desired_targets(
    env: &Env,
    adapters: &AdapterSet,
    selected: &[AgentId],
    manifest: &Manifest,
    profile: &ProfileId,
    rules: &[CentralRule],
    skills: &[CentralSkill],
) -> Vec<DesiredTarget> {
    let mut desired = Vec::new();
    for agent_id in selected {
        let Some(adapter) = adapters.get(agent_id) else {
            continue;
        };
        let home = adapter.home(env);
        let render_spec = &adapter.spec().render;
        let global_rules: Vec<&CentralRule> = rules
            .iter()
            .filter(|r| {
                r.scope == CentralScope::Global
                    && r.applies_to_agent(agent_id)
                    && r.applies_to_profile(profile, manifest)
            })
            .collect();

        if !global_rules.is_empty() {
            match render_spec.global_strategy {
                RenderStrategy::FencedBlock => {
                    let target = env.expand(&render_spec.global_target, &home);
                    let payload = compile_rules(&global_rules);
                    let sha = sha256_bytes(payload.as_bytes());
                    let source_ids = global_rules.iter().map(|r| r.id.to_string()).collect();
                    desired.push(DesiredTarget::File {
                        target,
                        agent: agent_id.clone(),
                        kind: RenderKind::FencedBlock,
                        source_ids,
                        fence_id: Some(DEFAULT_FENCE_ID.to_owned()),
                        content: payload,
                        content_sha256: sha,
                    });
                }
                RenderStrategy::Compiled => {
                    let target = env.expand(&render_spec.global_target, &home);
                    let mut content = compile_rules(&global_rules);
                    if !content.is_empty() {
                        content.push('\n');
                    }
                    let sha = sha256_text_lf(&content);
                    let source_ids = global_rules.iter().map(|r| r.id.to_string()).collect();
                    desired.push(DesiredTarget::File {
                        target,
                        agent: agent_id.clone(),
                        kind: RenderKind::FileCompiled,
                        source_ids,
                        fence_id: None,
                        content,
                        content_sha256: sha,
                    });
                }
                RenderStrategy::OneToOneDir => {
                    let dir = env.expand(&render_spec.global_target, &home);
                    for rule in global_rules {
                        let target = dir.join(format!("{}.md", rule.id));
                        let content = render_rule_for_agent(rule, adapter);
                        let sha = sha256_text_lf(&content);
                        desired.push(DesiredTarget::File {
                            target,
                            agent: agent_id.clone(),
                            kind: RenderKind::File1to1,
                            source_ids: vec![rule.id.to_string()],
                            fence_id: None,
                            content,
                            content_sha256: sha,
                        });
                    }
                }
            }
        }

        let skill_root = env.expand(&render_spec.skill_install_dir, &home);
        for skill in skills {
            if skill.applies_to_profile(profile, manifest) {
                desired.push(DesiredTarget::Skill {
                    target_dir: skill_root.join(skill.id.as_str()),
                    agent: agent_id.clone(),
                    skill: skill.clone(),
                });
            }
        }
    }
    desired
}

fn target_key(path: &Path) -> String {
    fsio::path_string(&fsio::canonical_or_self(path))
}

fn check_disk_safety(
    target: &Path,
    probe: &dyn PlaceholderProbe,
    allow_symlink: bool,
) -> Result<Option<String>, (PlanAction, String)> {
    match fsio::node_kind(target) {
        NodeKind::Missing => Ok(None),
        NodeKind::SymlinkToFile | NodeKind::BrokenSymlink | NodeKind::SymlinkToDir
            if !allow_symlink =>
        {
            Err((
                PlanAction::Blocked,
                "target is a symlink (pass --allow-symlink to override)".to_owned(),
            ))
        }
        NodeKind::Dir | NodeKind::Other => Err((
            PlanAction::Blocked,
            "target path exists and is not a regular file".to_owned(),
        )),
        _ => match fsio::read_text(probe, target) {
            ReadOutcome::Text { text, .. } => Ok(Some(text)),
            ReadOutcome::Placeholder => Err((
                PlanAction::Blocked,
                "target is a cloud placeholder (not downloaded)".to_owned(),
            )),
            ReadOutcome::NotFound => Ok(None),
            ReadOutcome::TooLarge { .. } => {
                Err((PlanAction::Blocked, "target file is too large".to_owned()))
            }
            ReadOutcome::Error(e) => Err((PlanAction::Blocked, format!("cannot read target: {e}"))),
        },
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn evaluate_file(
    target: &Path,
    agent: &AgentId,
    kind: RenderKind,
    source_ids: &[String],
    fence_id: Option<&str>,
    content: &str,
    content_sha256: &Sha256Hex,
    lock: &LockFile,
    probe: &dyn PlaceholderProbe,
    opts: ApplyOptions,
) -> PlanItem {
    let key = target_key(target);
    let make_item = |action: PlanAction, reason: String, diff: Option<String>| PlanItem {
        target: key.clone(),
        agent: agent.clone(),
        kind,
        action,
        source_ids: source_ids.to_vec(),
        fence_id: fence_id.map(str::to_owned),
        reason,
        diff,
    };

    let disk_text = match check_disk_safety(target, probe, opts.allow_symlink) {
        Ok(t) => t,
        Err((action, reason)) => return make_item(action, reason, None),
    };

    let lock_entry = lock.entries.get(&key);
    let label = target
        .file_name()
        .map_or_else(|| "target".to_owned(), |n| n.to_string_lossy().into_owned());

    match (kind, disk_text) {
        (RenderKind::FencedBlock, Some(existing)) => {
            let fid = fence_id.unwrap_or(DEFAULT_FENCE_ID);
            let blocks = match fence::parse(&existing) {
                Ok(b) => b,
                Err(e) => {
                    return make_item(PlanAction::Blocked, format!("corrupt fence: {e}"), None);
                }
            };
            let current_payload = blocks
                .iter()
                .find(|b| b.id == fid)
                .map(|b| (b.payload.clone(), b.payload_sha256()));
            if let Some(le) = lock_entry
                && !opts.force
            {
                let disk_hash = current_payload.as_ref().map(|(_, h)| h);
                if disk_hash != Some(&le.content_sha256) {
                    return make_item(
                        PlanAction::Blocked,
                        "drifted fenced block (differs from lock.json; use --force)".to_owned(),
                        current_payload.map(|(p, _)| unified_diff(&label, &p, content)),
                    );
                }
            }
            if let Some((payload, sha)) = current_payload {
                if &sha == content_sha256 {
                    make_item(
                        PlanAction::Unchanged,
                        "fenced block matches central store".to_owned(),
                        None,
                    )
                } else {
                    make_item(
                        PlanAction::Update,
                        format!("update fenced block `{fid}`"),
                        Some(unified_diff(&label, &payload, content)),
                    )
                }
            } else {
                make_item(
                    PlanAction::Update,
                    format!("insert fenced block `{fid}` (preserving existing text)"),
                    Some(unified_diff(&label, "", content)),
                )
            }
        }
        (RenderKind::FencedBlock, None) => make_item(
            PlanAction::Create,
            "create file with fenced block".to_owned(),
            Some(unified_diff(&label, "", content)),
        ),
        (_, Some(existing)) => {
            let disk_sha = sha256_text_lf(&existing);
            if let Some(le) = lock_entry
                && !opts.force
                && disk_sha != le.content_sha256
            {
                return make_item(
                    PlanAction::Blocked,
                    "drifted target (differs from lock.json; use --force)".to_owned(),
                    Some(unified_diff(&label, &existing, content)),
                );
            }
            if &disk_sha == content_sha256 {
                make_item(
                    PlanAction::Unchanged,
                    "matches central store".to_owned(),
                    None,
                )
            } else {
                make_item(
                    PlanAction::Update,
                    "content updated in central store".to_owned(),
                    Some(unified_diff(&label, &existing, content)),
                )
            }
        }
        (_, None) => make_item(
            PlanAction::Create,
            "create target file".to_owned(),
            Some(unified_diff(&label, "", content)),
        ),
    }
}

fn evaluate_skill(
    target_dir: &Path,
    agent: &AgentId,
    skill: &CentralSkill,
    lock: &LockFile,
    probe: &dyn PlaceholderProbe,
    opts: ApplyOptions,
) -> PlanItem {
    let key = target_key(target_dir);
    let make_item = |action: PlanAction, reason: String| PlanItem {
        target: key.clone(),
        agent: agent.clone(),
        kind: RenderKind::SkillBundle,
        action,
        source_ids: vec![skill.id.to_string()],
        fence_id: None,
        reason,
        diff: None,
    };

    match fsio::node_kind(target_dir) {
        NodeKind::Missing => {
            return make_item(
                PlanAction::Create,
                format!(
                    "install skill `{}` ({} file(s))",
                    skill.id,
                    skill.files.len()
                ),
            );
        }
        NodeKind::SymlinkToDir | NodeKind::SymlinkToFile | NodeKind::BrokenSymlink => {
            return make_item(
                PlanAction::Blocked,
                "target skill directory is a symlink (refused)".to_owned(),
            );
        }
        NodeKind::Dir => {}
        _ => {
            return make_item(
                PlanAction::Blocked,
                "target skill path exists and is not a directory".to_owned(),
            );
        }
    }

    let Some(disk_files) = bundle::bundle_files(target_dir, "SKILL.md", probe) else {
        return make_item(
            PlanAction::Blocked,
            "target skill directory contains a symlink, cloud placeholder, or unreadable file"
                .to_owned(),
        );
    };
    let disk_digest = bundle::digest_of(&disk_files);
    if let Some(le) = lock.entries.get(&key)
        && !opts.force
        && disk_digest != le.content_sha256
    {
        return make_item(
            PlanAction::Blocked,
            "drifted skill bundle (differs from lock.json; use --force)".to_owned(),
        );
    }
    if disk_digest == skill.digest {
        make_item(
            PlanAction::Unchanged,
            "skill bundle matches central store".to_owned(),
        )
    } else {
        make_item(
            PlanAction::Update,
            format!("sync skill `{}` ({} file(s))", skill.id, skill.files.len()),
        )
    }
}

/// Compute a deterministic plan without modifying disk.
///
/// # Errors
/// Returns config or safety errors when loading central rules/skills.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn compute_plan(
    env: &Env,
    adapters: &AdapterSet,
    selected: &[AgentId],
    manifest: &Manifest,
    store_path: &Path,
    profile: &ProfileId,
    lock: &LockFile,
    probe: &dyn PlaceholderProbe,
    opts: ApplyOptions,
) -> Result<PlanReport, CoreError> {
    let rules = central::load_rules(store_path, manifest, probe)?;
    let skills = central::load_skills(store_path, probe)?;
    let desired = desired_targets(env, adapters, selected, manifest, profile, &rules, &skills);

    let mut desired_keys: BTreeSet<String> = BTreeSet::new();
    let mut items = Vec::new();
    for d in &desired {
        match d {
            DesiredTarget::File {
                target,
                agent,
                kind,
                source_ids,
                fence_id,
                content,
                content_sha256,
            } => {
                desired_keys.insert(target_key(target));
                items.push(evaluate_file(
                    target,
                    agent,
                    *kind,
                    source_ids,
                    fence_id.as_deref(),
                    content,
                    content_sha256,
                    lock,
                    probe,
                    opts,
                ));
            }
            DesiredTarget::Skill {
                target_dir,
                agent,
                skill,
            } => {
                desired_keys.insert(target_key(target_dir));
                items.push(evaluate_skill(target_dir, agent, skill, lock, probe, opts));
            }
        }
    }

    // Orphans recorded in lock.json for the selected agents.
    for (key, le) in &lock.entries {
        if !selected.contains(&le.agent) || desired_keys.contains(key) {
            continue;
        }
        let path = PathBuf::from(key);
        if fsio::node_kind(&path) == NodeKind::Missing {
            continue;
        }
        let unmodified = match le.kind {
            RenderKind::File1to1 | RenderKind::FileCompiled => {
                matches!(fsio::read_text(probe, &path), ReadOutcome::Text { text, .. } if sha256_text_lf(&text) == le.content_sha256)
            }
            RenderKind::FencedBlock => {
                match (fsio::read_text(probe, &path), le.fence_id.as_deref()) {
                    (ReadOutcome::Text { text, .. }, Some(fid)) => fence::parse(&text)
                        .ok()
                        .and_then(|bs| bs.into_iter().find(|b| b.id == fid))
                        .is_some_and(|b| b.payload_sha256() == le.content_sha256),
                    _ => false,
                }
            }
            RenderKind::SkillBundle => {
                bundle::bundle_digest(&path, "SKILL.md", probe).as_ref() == Some(&le.content_sha256)
            }
        };
        if unmodified || opts.force {
            items.push(PlanItem {
                target: key.clone(),
                agent: le.agent.clone(),
                kind: le.kind,
                action: PlanAction::Prune,
                source_ids: le.source_ids.clone(),
                fence_id: le.fence_id.clone(),
                reason: "orphaned managed target (matches lock.json)".to_owned(),
                diff: None,
            });
        } else {
            items.push(PlanItem {
                target: key.clone(),
                agent: le.agent.clone(),
                kind: le.kind,
                action: PlanAction::Blocked,
                source_ids: le.source_ids.clone(),
                fence_id: le.fence_id.clone(),
                reason: "orphaned target has local edits; keeping it (not pruning)".to_owned(),
                diff: None,
            });
        }
    }

    items.sort_by(|a, b| (&a.agent, &a.target).cmp(&(&b.agent, &b.target)));
    let has_blocked = items.iter().any(|i| i.action == PlanAction::Blocked);
    let change_count = items
        .iter()
        .filter(|i| {
            matches!(
                i.action,
                PlanAction::Create | PlanAction::Update | PlanAction::Prune
            )
        })
        .count();

    Ok(PlanReport {
        profile: profile.clone(),
        items,
        has_blocked,
        change_count,
    })
}

/// Apply the computed plan under exclusive `state.lock`, refusing on any
/// blocked item (exit code 3). Never touches the network.
///
/// # Errors
/// Returns [`CoreError::LockTimeout`], [`CoreError::Safety`],
/// [`CoreError::Drift`], [`CoreError::Fence`], or I/O errors.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn apply_plan(
    env: &Env,
    adapters: &AdapterSet,
    selected: &[AgentId],
    manifest: &Manifest,
    store_path: &Path,
    profile: &ProfileId,
    probe: &dyn PlaceholderProbe,
    opts: ApplyOptions,
) -> Result<ApplyReport, CoreError> {
    let _guard = StateLock::exclusive(env.config_dir())?;
    let mut lock = lockfile::read_lock(env.config_dir())?;
    let rules = central::load_rules(store_path, manifest, probe)?;
    let skills = central::load_skills(store_path, probe)?;
    let plan = compute_plan(
        env, adapters, selected, manifest, store_path, profile, &lock, probe, opts,
    )?;

    if let Some(blocked) = plan.items.iter().find(|i| i.action == PlanAction::Blocked) {
        if blocked.reason.contains("drifted") {
            return Err(CoreError::Drift {
                path: PathBuf::from(&blocked.target),
            });
        }
        if blocked.reason.contains("corrupt fence") {
            return Err(CoreError::Fence {
                path: PathBuf::from(&blocked.target),
                message: blocked.reason.clone(),
            });
        }
        return Err(CoreError::Safety(format!(
            "{}: {}",
            blocked.target, blocked.reason
        )));
    }

    let desired = desired_targets(env, adapters, selected, manifest, profile, &rules, &skills);
    let mut written = Vec::new();
    let mut unchanged = 0usize;

    for d in desired {
        match d {
            DesiredTarget::File {
                target,
                agent,
                kind,
                source_ids,
                fence_id,
                content,
                content_sha256,
            } => {
                let key = target_key(&target);
                let action = plan
                    .items
                    .iter()
                    .find(|i| i.target == key)
                    .map(|i| i.action);
                if action == Some(PlanAction::Unchanged) {
                    unchanged += 1;
                    // Ensure lock tracks unchanged target if matched.
                    lock.entries.insert(
                        key,
                        LockEntry {
                            agent,
                            kind,
                            source_ids,
                            content_sha256,
                            fence_id,
                            files: BTreeMap::new(),
                        },
                    );
                    continue;
                }
                let bytes_to_write = if kind == RenderKind::FencedBlock {
                    let existing = match fsio::read_text(probe, &target) {
                        ReadOutcome::Text { text, .. } => text,
                        ReadOutcome::Placeholder => {
                            return Err(CoreError::CloudPlaceholder { path: target });
                        }
                        _ => String::new(),
                    };
                    let fid = fence_id.as_deref().unwrap_or(DEFAULT_FENCE_ID);
                    fence::upsert(&existing, fid, &content).map_err(|e| CoreError::Fence {
                        path: target.clone(),
                        message: e.to_string(),
                    })?
                } else {
                    content.clone()
                };
                lockfile::atomic_write_bytes(&target, bytes_to_write.as_bytes(), false)?;
                let final_key = target_key(&target);
                lock.entries.insert(
                    final_key.clone(),
                    LockEntry {
                        agent,
                        kind,
                        source_ids,
                        content_sha256,
                        fence_id,
                        files: BTreeMap::new(),
                    },
                );
                written.push(final_key);
            }
            DesiredTarget::Skill {
                target_dir,
                agent,
                skill,
            } => {
                let key = target_key(&target_dir);
                let action = plan
                    .items
                    .iter()
                    .find(|i| i.target == key)
                    .map(|i| i.action);
                if action == Some(PlanAction::Unchanged) {
                    unchanged += 1;
                    continue;
                }
                let locked_files = sync_skill_dir(
                    &skill,
                    &target_dir,
                    lock.entries.get(&key),
                    probe,
                    opts.force,
                )?;
                let final_key = target_key(&target_dir);
                lock.entries.insert(
                    final_key.clone(),
                    LockEntry {
                        agent,
                        kind: RenderKind::SkillBundle,
                        source_ids: vec![skill.id.to_string()],
                        content_sha256: skill.digest,
                        fence_id: None,
                        files: locked_files,
                    },
                );
                written.push(final_key);
            }
        }
    }

    let mut pruned = Vec::new();
    for item in plan.items.iter().filter(|i| i.action == PlanAction::Prune) {
        let path = PathBuf::from(&item.target);
        match item.kind {
            RenderKind::SkillBundle => {
                if path.exists() {
                    std::fs::remove_dir_all(&path).map_err(|e| CoreError::io(&path, e))?;
                }
            }
            RenderKind::FencedBlock => {
                if let (ReadOutcome::Text { text, .. }, Some(fid)) =
                    (fsio::read_text(probe, &path), item.fence_id.as_deref())
                {
                    let updated = fence::remove(&text, fid).map_err(|e| CoreError::Fence {
                        path: path.clone(),
                        message: e.to_string(),
                    })?;
                    match updated {
                        Some(rem) => lockfile::atomic_write_bytes(&path, rem.as_bytes(), false)?,
                        None => std::fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?,
                    }
                }
            }
            RenderKind::File1to1 | RenderKind::FileCompiled => {
                if path.exists() {
                    std::fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?;
                }
            }
        }
        lock.entries.remove(&item.target);
        pruned.push(item.target.clone());
    }

    lock.active_profile = Some(profile.clone());
    lockfile::write_lock(env.config_dir(), &mut lock)?;

    Ok(ApplyReport {
        profile: profile.clone(),
        written,
        pruned,
        unchanged,
    })
}

fn sync_skill_dir(
    skill: &CentralSkill,
    target_dir: &Path,
    prev_lock: Option<&LockEntry>,
    probe: &dyn PlaceholderProbe,
    force: bool,
) -> Result<BTreeMap<String, LockedFile>, CoreError> {
    std::fs::create_dir_all(target_dir).map_err(|e| CoreError::io(target_dir, e))?;
    let mut desired_rels = BTreeSet::new();
    let mut locked = BTreeMap::new();

    for f in &skill.files {
        if !central::is_safe_rel_path(&f.rel_path) {
            return Err(CoreError::Safety(format!(
                "unsafe path `{}` in skill `{}`",
                f.rel_path, skill.id
            )));
        }
        desired_rels.insert(f.rel_path.clone());
        let src = skill.dir.join(&f.rel_path);
        let dst = target_dir.join(&f.rel_path);
        if matches!(
            fsio::node_kind(&dst),
            NodeKind::SymlinkToFile | NodeKind::SymlinkToDir | NodeKind::BrokenSymlink
        ) {
            return Err(CoreError::Safety(format!(
                "refusing symlink inside target skill: {}",
                dst.display()
            )));
        }
        let raw = std::fs::read(&src).map_err(|e| CoreError::io(&src, e))?;
        let out_bytes = if f.rel_path == "SKILL.md" {
            let text = String::from_utf8_lossy(&raw);
            normalize_lf(&text).into_owned().into_bytes()
        } else {
            raw
        };
        lockfile::atomic_write_bytes(&dst, &out_bytes, f.executable)?;
        locked.insert(
            f.rel_path.clone(),
            LockedFile {
                sha256: f.sha256.clone(),
                executable: f.executable,
            },
        );
    }

    // Prune deleted sibling files ONLY when their on-disk hash matches lock.json.
    if let Some(prev) = prev_lock
        && let Some(disk_files) = bundle::bundle_files(target_dir, "SKILL.md", probe)
    {
        for df in disk_files {
            if desired_rels.contains(&df.rel_path) {
                continue;
            }
            let matches_lock = prev
                .files
                .get(&df.rel_path)
                .is_some_and(|lf| lf.sha256 == df.sha256);
            if matches_lock || force {
                let p = target_dir.join(&df.rel_path);
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    Ok(locked)
}

/// Pull edits from a 1:1 rendered target back into the central rule,
/// preserving Central's agent-agnostic YAML frontmatter.
///
/// # Errors
/// Fails for compiled/fenced targets (one-way generated) or missing lock entry.
pub fn pull_target(
    env: &Env,
    store_path: &Path,
    manifest: &Manifest,
    target: &Path,
    probe: &dyn PlaceholderProbe,
) -> Result<String, CoreError> {
    let _guard = StateLock::exclusive(env.config_dir())?;
    let mut lock = lockfile::read_lock(env.config_dir())?;
    let key = target_key(target);
    let Some(entry) = lock.entries.get(&key).cloned() else {
        return Err(CoreError::InvalidArgument(format!(
            "target `{}` is not managed in lock.json",
            target.display()
        )));
    };
    if entry.kind != RenderKind::File1to1 || entry.source_ids.len() != 1 {
        return Err(CoreError::Safety(
            "only 1:1 rule targets support pull-back; compiled/fenced targets are one-way"
                .to_owned(),
        ));
    }
    let disk_text = match fsio::read_text(probe, target) {
        ReadOutcome::Text { text, .. } => text,
        ReadOutcome::Placeholder => {
            return Err(CoreError::CloudPlaceholder {
                path: target.to_path_buf(),
            });
        }
        ReadOutcome::NotFound => {
            return Err(CoreError::InvalidArgument(format!(
                "target `{}` does not exist on disk",
                target.display()
            )));
        }
        ReadOutcome::TooLarge { .. } => {
            return Err(CoreError::Safety("target file is too large".to_owned()));
        }
        ReadOutcome::Error(e) => return Err(CoreError::io(target, e)),
    };
    let rule_id = &entry.source_ids[0];
    let mut rules = central::load_rules(store_path, manifest, probe)?;
    let Some(rule) = rules.iter_mut().find(|r| r.id.as_str() == rule_id) else {
        return Err(CoreError::InvalidArgument(format!(
            "central rule `{rule_id}` not found in store"
        )));
    };
    // Preserve Central's agent-agnostic YAML frontmatter; update body only.
    let new_body = normalize_lf(frontmatter::split(&disk_text).body).into_owned();
    rule.body = new_body;
    let formatted = rule.format_markdown();
    lockfile::atomic_write_bytes(&rule.path, formatted.as_bytes(), false)?;

    let new_sha = sha256_text_lf(&disk_text);
    if let Some(le) = lock.entries.get_mut(&key) {
        le.content_sha256 = new_sha;
    }
    lockfile::write_lock(env.config_dir(), &mut lock)?;
    Ok(fsio::path_string(&rule.path))
}

/// Produce a diff report for a single managed target path.
///
/// # Errors
/// Returns config or I/O errors.
#[allow(clippy::too_many_arguments)]
pub fn diff_target(
    env: &Env,
    adapters: &AdapterSet,
    manifest: &Manifest,
    store_path: &Path,
    profile: &ProfileId,
    lock: &LockFile,
    target: &Path,
    probe: &dyn PlaceholderProbe,
) -> Result<DiffReport, CoreError> {
    let key = target_key(target);
    let selected = manifest.defaults.agents.clone();
    let plan = compute_plan(
        env,
        adapters,
        &selected,
        manifest,
        store_path,
        profile,
        lock,
        probe,
        ApplyOptions {
            force: true,
            allow_symlink: true,
        },
    )?;
    if let Some(item) = plan.items.into_iter().find(|i| i.target == key) {
        let unified = item.diff.unwrap_or_default();
        return Ok(DiffReport {
            target: key,
            agent: Some(item.agent),
            kind: Some(item.kind),
            has_diff: !unified.is_empty() || item.action != PlanAction::Unchanged,
            unified,
        });
    }
    Ok(DiffReport {
        target: key,
        agent: None,
        kind: None,
        has_diff: false,
        unified: String::new(),
    })
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), CoreError> {
    std::fs::create_dir_all(dst).map_err(|e| CoreError::io(dst, e))?;
    for entry in std::fs::read_dir(src).map_err(|e| CoreError::io(src, e))? {
        let entry = entry.map_err(|e| CoreError::io(src, e))?;
        let p = entry.path();
        let out = dst.join(entry.file_name());
        match fsio::node_kind(&p) {
            NodeKind::Dir => copy_dir_recursive(&p, &out)?,
            NodeKind::File => {
                let bytes = std::fs::read(&p).map_err(|e| CoreError::io(&p, e))?;
                #[cfg(unix)]
                let exec = {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::symlink_metadata(&p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
                };
                #[cfg(not(unix))]
                let exec = false;
                lockfile::atomic_write_bytes(&out, &bytes, exec)?;
            }
            NodeKind::SymlinkToFile | NodeKind::SymlinkToDir | NodeKind::BrokenSymlink => {
                return Err(CoreError::Safety(format!(
                    "refusing symlink while adopting/backing up: {}",
                    p.display()
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Adopt existing unmanaged global rules and skills into the Central Store.
/// Dry-run by default (`apply = false` makes zero filesystem mutations).
/// With `apply = true`, creates a timestamped backup directory first, writes
/// Central files, and updates `lock.json` under exclusive `state.lock`.
///
/// # Errors
/// Returns [`CoreError::LockTimeout`], [`CoreError::Safety`], or I/O errors.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn adopt(
    env: &Env,
    adapters: &AdapterSet,
    selected: &[AgentId],
    store_path: &Path,
    backup_dir: Option<&Path>,
    probe: &dyn PlaceholderProbe,
    apply: bool,
) -> Result<AdoptReport, CoreError> {
    let mut lock = lockfile::read_lock(env.config_dir())?;
    let mut items = Vec::new();
    let mut seen_rule_ids = BTreeSet::new();
    let mut seen_skill_ids = BTreeSet::new();
    let mut rule_sources: Vec<(PathBuf, String, AgentId, String, RenderKind, Option<String>)> =
        Vec::new();
    let mut skill_sources: Vec<(PathBuf, String, AgentId)> = Vec::new();

    for agent_id in selected {
        let Some(adapter) = adapters.get(agent_id) else {
            continue;
        };
        let home = adapter.home(env);
        let spec = adapter.spec();
        for raw in &spec.rules.global_files {
            let path = env.expand(raw, &home);
            let key = target_key(&path);
            if lock.entries.contains_key(&key) {
                continue;
            }
            let kind_node = fsio::node_kind(&path);
            if !matches!(kind_node, NodeKind::File) {
                continue;
            }
            let ReadOutcome::Text { text, .. } = fsio::read_text(probe, &path) else {
                continue;
            };
            let id = format!("{agent_id}-global");
            if !seen_rule_ids.insert(id.clone()) {
                continue;
            }
            let dest = store_path.join("rules").join(format!("{id}.md"));
            let (render_kind, fence_id) = match spec.render.global_strategy {
                RenderStrategy::FencedBlock => {
                    (RenderKind::FencedBlock, Some(DEFAULT_FENCE_ID.to_owned()))
                }
                RenderStrategy::Compiled => (RenderKind::FileCompiled, None),
                RenderStrategy::OneToOneDir => (RenderKind::File1to1, None),
            };
            items.push(AdoptItem {
                source: key,
                central_dest: fsio::path_string(&dest),
                id: id.clone(),
                item_kind: "rule".to_owned(),
                agent: agent_id.clone(),
                applied: apply,
            });
            rule_sources.push((path, id, agent_id.clone(), text, render_kind, fence_id));
        }

        // Adopt non-symlink global skill directories.
        for raw in &spec.skills.global_dirs {
            let dir = env.expand(raw, &home);
            if fsio::node_kind(&dir) != NodeKind::Dir {
                continue;
            }
            let Ok(read) = std::fs::read_dir(&dir) else {
                continue;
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
                if fsio::node_kind(&child) != NodeKind::Dir {
                    continue;
                }
                if fsio::node_kind(&child.join("SKILL.md")) != NodeKind::File {
                    continue;
                }
                let key = target_key(&child);
                if lock.entries.contains_key(&key) {
                    continue;
                }
                let name = child
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !seen_skill_ids.insert(name.clone()) {
                    continue;
                }
                let dest = store_path.join("skills").join(&name);
                items.push(AdoptItem {
                    source: key,
                    central_dest: fsio::path_string(&dest),
                    id: name.clone(),
                    item_kind: "skill".to_owned(),
                    agent: agent_id.clone(),
                    applied: apply,
                });
                skill_sources.push((child, name, agent_id.clone()));
            }
        }
    }

    if !apply {
        return Ok(AdoptReport {
            applied: false,
            backup_dir: None,
            items,
        });
    }

    let _guard = StateLock::exclusive(env.config_dir())?;
    let backup_root = backup_dir.map_or_else(
        || {
            env.config_dir()
                .join("backups")
                .join(time::now_compact_utc())
        },
        Path::to_path_buf,
    );
    std::fs::create_dir_all(&backup_root).map_err(|e| CoreError::io(&backup_root, e))?;

    for (src, id, agent_id, text, render_kind, fence_id) in rule_sources {
        // Backup original file verbatim.
        let backup_file = backup_root
            .join(agent_id.as_str())
            .join(src.file_name().unwrap_or_default());
        lockfile::atomic_write_bytes(&backup_file, text.as_bytes(), false)?;

        // Write central rule with agent-agnostic frontmatter.
        let dest = store_path.join("rules").join(format!("{id}.md"));
        let body = normalize_lf(frontmatter::split(&text).body).into_owned();
        let rule_id = id.parse()?;
        let rule = CentralRule {
            id: rule_id,
            description: format!("Adopted from {agent_id}"),
            scope: CentralScope::Global,
            load_mode: CentralLoadMode::AlwaysOn,
            globs: Vec::new(),
            agents: vec![agent_id.clone()],
            profiles: None,
            priority: 100,
            body,
            path: dest.clone(),
        };
        lockfile::atomic_write_bytes(&dest, rule.format_markdown().as_bytes(), false)?;

        // Wrap fenced_block targets in place so subsequent inspect reports Verified.
        let content_sha = if render_kind == RenderKind::FencedBlock {
            let fid = fence_id.as_deref().unwrap_or(DEFAULT_FENCE_ID);
            let payload = normalize_lf(&text).trim().to_owned();
            let wrapped = fence::upsert("", fid, &payload).map_err(|e| CoreError::Fence {
                path: src.clone(),
                message: e.to_string(),
            })?;
            lockfile::atomic_write_bytes(&src, wrapped.as_bytes(), false)?;
            sha256_bytes(payload.as_bytes())
        } else {
            sha256_text_lf(&text)
        };

        lock.entries.insert(
            target_key(&src),
            LockEntry {
                agent: agent_id,
                kind: render_kind,
                source_ids: vec![id],
                content_sha256: content_sha,
                fence_id,
                files: BTreeMap::new(),
            },
        );
    }

    for (src_dir, name, agent_id) in skill_sources {
        let backup_skill = backup_root
            .join(agent_id.as_str())
            .join("skills")
            .join(&name);
        copy_dir_recursive(&src_dir, &backup_skill)?;
        let dest_dir = store_path.join("skills").join(&name);
        copy_dir_recursive(&src_dir, &dest_dir)?;
        let Some(files) = bundle::bundle_files(&src_dir, "SKILL.md", probe) else {
            return Err(CoreError::Safety(format!(
                "skill `{name}` contains a symlink or placeholder"
            )));
        };
        let digest = bundle::digest_of(&files);
        let locked_files: BTreeMap<String, LockedFile> = files
            .into_iter()
            .map(|f| {
                (
                    f.rel_path,
                    LockedFile {
                        sha256: f.sha256,
                        executable: f.executable,
                    },
                )
            })
            .collect();
        lock.entries.insert(
            target_key(&src_dir),
            LockEntry {
                agent: agent_id,
                kind: RenderKind::SkillBundle,
                source_ids: vec![name],
                content_sha256: digest,
                fence_id: None,
                files: locked_files,
            },
        );
    }

    lockfile::write_lock(env.config_dir(), &mut lock)?;
    Ok(AdoptReport {
        applied: true,
        backup_dir: Some(fsio::path_string(&backup_root)),
        items,
    })
}
