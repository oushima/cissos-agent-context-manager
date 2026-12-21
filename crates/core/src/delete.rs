//! Safe, allowlisted deletion of discovered agent context entries (rules,
//! includes, and skill directories) with provider scoping, shared-path
//! protection, symlink safety, and local backups.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::{InspectRequest, Session};
use crate::error::CoreError;
use crate::fsio::{self, NodeKind};
use crate::history;
use crate::lockfile::{self, StateLock};
use crate::report::ContextEntry;
use crate::time;
use crate::types::{AgentId, EntryKind, Origin, Publisher, Scope, SyncState};

/// One context entry deletion request scoped to one or more agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteEntryTarget {
    /// Absolute path of the discovered context file (or skill `SKILL.md`).
    pub path: String,
    /// Optional agent IDs to remove the entry from. When empty, removes from
    /// every agent that currently references this resolved entry.
    #[serde(default)]
    pub agents: Vec<AgentId>,
}

/// Action outcome for one deletion unit during preview or execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeleteItemStatus {
    /// Will be deleted (`dry_run = true`) or was deleted (`dry_run = false`).
    Deleted,
    /// Refused because the path is protected, shared without opt-in, or not allowlisted.
    Blocked,
    /// Already missing on disk or not referenced by the requested agents.
    Skipped,
}

/// Detailed result for one deletion target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteEntryItem {
    /// Discovered path requested by the caller.
    pub path: String,
    /// Exact on-disk path removed (for skills, the skill directory; otherwise the file or symlink).
    pub target_path: Option<String>,
    /// One of `"file"`, `"skill_dir"`, `"symlink"`, or `"unknown"`.
    pub target_kind: String,
    /// Every agent that currently loads this exact on-disk path.
    pub affected_agents: Vec<AgentId>,
    /// `true` when deleting this path also removes it from agents not listed in the request.
    pub shared_with_unselected: bool,
    /// `true` when the entry is managed by Cissos's central store.
    pub central_managed: bool,
    /// Snapshot ID saved to 30-day history (when a regular file or `SKILL.md` was backed up).
    pub snapshot_id: Option<String>,
    /// Outcome status.
    pub status: DeleteItemStatus,
    /// Human-readable explanation.
    pub reason: String,
}

/// Report returned by [`Session::delete_context_entries`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteEntriesReport {
    /// `true` when this was a dry-run preview and nothing was removed from disk.
    pub dry_run: bool,
    /// Backup directory created under Cissos config (when non-dry-run deletions ran).
    pub backup_dir: Option<String>,
    /// Per-target results.
    pub items: Vec<DeleteEntryItem>,
    /// Number of items with status [`DeleteItemStatus::Deleted`].
    pub deleted_count: usize,
    /// Number of items with status [`DeleteItemStatus::Blocked`].
    pub blocked_count: usize,
    /// Number of items with status [`DeleteItemStatus::Skipped`].
    pub skipped_count: usize,
}

#[derive(Debug, Clone)]
struct DiscoveredOccurrence<'a> {
    agent: AgentId,
    entry: &'a ContextEntry,
    /// The agent-facing removal unit (skill dir or file path).
    link_unit: PathBuf,
    /// The canonical removal unit (real skill dir or real file path).
    real_unit: PathBuf,
    /// True when `link_unit` itself is a symlink.
    link_is_symlink: bool,
}

impl DiscoveredOccurrence<'_> {
    fn removal_unit(&self) -> (&Path, &'static str) {
        if self.link_is_symlink {
            (&self.link_unit, "symlink")
        } else if self.entry.kind == EntryKind::Skill {
            (&self.real_unit, "skill_dir")
        } else {
            (&self.real_unit, "file")
        }
    }

    fn key_matches(&self, requested: &str, req_canon: Option<&str>) -> bool {
        self.entry.path == requested
            || self.entry.canonical_path.as_deref() == Some(requested)
            || req_canon.is_some_and(|c| {
                self.entry.canonical_path.as_deref() == Some(c) || self.entry.path == c
            })
    }
}

struct PlannedUnit {
    display_path: String,
    unit_path: PathBuf,
    target_kind: &'static str,
    node_kind: NodeKind,
    affected_agents: Vec<AgentId>,
    requested_agents: BTreeSet<AgentId>,
    all_agents_requested: bool,
    central_managed: bool,
    protected: Option<&'static str>,
    skill_manifest: Option<PathBuf>,
}

fn is_symlink_kind(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::SymlinkToFile | NodeKind::SymlinkToDir | NodeKind::BrokenSymlink
    )
}

fn unit_for_entry(entry: &ContextEntry, use_canonical: bool) -> PathBuf {
    let raw = if use_canonical {
        entry.canonical_path.as_deref().unwrap_or(&entry.path)
    } else {
        entry.path.as_str()
    };
    let p = PathBuf::from(raw);
    if entry.kind == EntryKind::Skill {
        p.parent().map_or(p.clone(), Path::to_path_buf)
    } else {
        p
    }
}

fn protected_reason(entry: &ContextEntry) -> Option<&'static str> {
    if entry.scope == Scope::ManagedPolicy {
        return Some("Managed policy files are read-only and cannot be deleted.");
    }
    if entry.sync_state == SyncState::CloudPlaceholder {
        return Some("Cannot delete a cloud-only placeholder without downloading it first.");
    }
    match entry.publisher {
        Publisher::Anthropic | Publisher::Openai | Publisher::Google => {
            Some("Built-in provider entries cannot be deleted here.")
        }
        Publisher::Plugin => {
            Some("Plugin-managed entries should be removed through the provider's plugin manager.")
        }
        Publisher::Apple | Publisher::ThirdParty | Publisher::Custom | Publisher::Local => None,
    }
}

fn backup_file_to(backup_root: &Path, idx: usize, path: &Path) -> Result<PathBuf, CoreError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("context-file");
    let dest = backup_root.join(format!("{idx:03}-{name}"));
    let bytes = std::fs::read(path).map_err(|e| CoreError::io(path, e))?;
    lockfile::atomic_write_bytes(&dest, &bytes, false)?;
    Ok(dest)
}

fn backup_dir_recursive(
    src: &Path,
    dst: &Path,
    symlink_notes: &mut Vec<String>,
) -> Result<(), CoreError> {
    std::fs::create_dir_all(dst).map_err(|e| CoreError::io(dst, e))?;
    for entry in std::fs::read_dir(src).map_err(|e| CoreError::io(src, e))? {
        let entry = entry.map_err(|e| CoreError::io(src, e))?;
        let p = entry.path();
        let out = dst.join(entry.file_name());
        match fsio::node_kind(&p) {
            NodeKind::Dir => backup_dir_recursive(&p, &out, symlink_notes)?,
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
                let target = std::fs::read_link(&p)
                    .map_or_else(|_| "<unreadable>".to_owned(), |t| fsio::path_string(&t));
                symlink_notes.push(format!("{} -> {target}", fsio::path_string(&p)));
            }
            _ => {}
        }
    }
    Ok(())
}

fn remove_symlink(path: &Path, kind: NodeKind) -> Result<(), CoreError> {
    #[cfg(windows)]
    if kind == NodeKind::SymlinkToDir {
        return std::fs::remove_dir(path).map_err(|e| CoreError::io(path, e));
    }
    let _ = kind;
    std::fs::remove_file(path).map_err(|e| CoreError::io(path, e))
}

fn push_blocked(items: &mut Vec<DeleteEntryItem>, path: String, reason: impl Into<String>) {
    items.push(DeleteEntryItem {
        path,
        target_path: None,
        target_kind: "unknown".to_owned(),
        affected_agents: Vec::new(),
        shared_with_unselected: false,
        central_managed: false,
        snapshot_id: None,
        status: DeleteItemStatus::Blocked,
        reason: reason.into(),
    });
}

fn finalize_counts(
    dry_run: bool,
    backup_dir: Option<String>,
    items: Vec<DeleteEntryItem>,
) -> DeleteEntriesReport {
    let deleted_count = items
        .iter()
        .filter(|i| i.status == DeleteItemStatus::Deleted)
        .count();
    let blocked_count = items
        .iter()
        .filter(|i| i.status == DeleteItemStatus::Blocked)
        .count();
    let skipped_count = items
        .iter()
        .filter(|i| i.status == DeleteItemStatus::Skipped)
        .count();
    DeleteEntriesReport {
        dry_run,
        backup_dir,
        items,
        deleted_count,
        blocked_count,
        skipped_count,
    }
}

fn collect_occurrences(report: &crate::report::InspectReport) -> Vec<DiscoveredOccurrence<'_>> {
    let mut occs = Vec::new();
    for agent_rep in &report.agents {
        for entry in &agent_rep.entries {
            let link_unit = unit_for_entry(entry, false);
            let real_unit = unit_for_entry(entry, true);
            let link_is_symlink = is_symlink_kind(fsio::node_kind(&link_unit));
            occs.push(DiscoveredOccurrence {
                agent: agent_rep.agent.clone(),
                entry,
                link_unit,
                real_unit,
                link_is_symlink,
            });
        }
    }
    occs
}

fn agents_using_unit(occs: &[DiscoveredOccurrence<'_>], unit_key: &str) -> Vec<AgentId> {
    let mut set = BTreeSet::new();
    for occ in occs {
        let (path, _) = occ.removal_unit();
        if fsio::path_string(path) == unit_key {
            set.insert(occ.agent.clone());
        }
    }
    set.into_iter().collect()
}

fn plan_units(
    occs: &[DiscoveredOccurrence<'_>],
    targets: &[DeleteEntryTarget],
) -> (Vec<DeleteEntryItem>, BTreeMap<String, PlannedUnit>) {
    let mut immediate_items = Vec::new();
    let mut planned: BTreeMap<String, PlannedUnit> = BTreeMap::new();

    for req in targets {
        let req_path = Path::new(req.path.trim());
        if req.path.trim().is_empty() || !req_path.is_absolute() {
            push_blocked(
                &mut immediate_items,
                req.path.clone(),
                "Path must be an absolute path.",
            );
            continue;
        }
        let req_str = fsio::path_string(req_path);
        let req_canon = dunce::canonicalize(req_path)
            .ok()
            .map(|p| fsio::path_string(&p));
        let matched: Vec<&DiscoveredOccurrence<'_>> = occs
            .iter()
            .filter(|o| o.key_matches(&req_str, req_canon.as_deref()))
            .collect();
        if matched.is_empty() {
            push_blocked(
                &mut immediate_items,
                req_str,
                "File is not part of the active project's discovered agent context.",
            );
            continue;
        }

        let requested_set: BTreeSet<AgentId> = req.agents.iter().cloned().collect();
        let all_requested = requested_set.is_empty();
        let selected: Vec<&DiscoveredOccurrence<'_>> = matched
            .into_iter()
            .filter(|o| all_requested || requested_set.contains(&o.agent))
            .collect();
        if selected.is_empty() {
            immediate_items.push(DeleteEntryItem {
                path: req_str,
                target_path: None,
                target_kind: "unknown".to_owned(),
                affected_agents: Vec::new(),
                shared_with_unselected: false,
                central_managed: false,
                snapshot_id: None,
                status: DeleteItemStatus::Skipped,
                reason: "Entry is not loaded by any of the selected providers.".to_owned(),
            });
            continue;
        }

        for occ in selected {
            register_occurrence(occs, &mut planned, occ, all_requested);
        }
    }

    (immediate_items, planned)
}

fn register_occurrence(
    occs: &[DiscoveredOccurrence<'_>],
    planned: &mut BTreeMap<String, PlannedUnit>,
    occ: &DiscoveredOccurrence<'_>,
    all_requested: bool,
) {
    let (unit_path, target_kind) = occ.removal_unit();
    let unit_key = fsio::path_string(unit_path);
    let slot = planned.entry(unit_key.clone()).or_insert_with(|| {
        let affected_agents = agents_using_unit(occs, &unit_key);
        let skill_manifest =
            (occ.entry.kind == EntryKind::Skill && !occ.link_is_symlink).then(|| {
                PathBuf::from(
                    occ.entry
                        .canonical_path
                        .as_deref()
                        .unwrap_or(&occ.entry.path),
                )
            });
        PlannedUnit {
            display_path: occ.entry.path.clone(),
            unit_path: unit_path.to_path_buf(),
            target_kind,
            node_kind: fsio::node_kind(unit_path),
            affected_agents,
            requested_agents: BTreeSet::new(),
            all_agents_requested: false,
            central_managed: occ.entry.origin == Origin::CentralManaged,
            protected: protected_reason(occ.entry),
            skill_manifest,
        }
    });
    if all_requested {
        slot.all_agents_requested = true;
    } else {
        slot.requested_agents.insert(occ.agent.clone());
    }
    if occ.entry.origin == Origin::CentralManaged {
        slot.central_managed = true;
    }
    if slot.protected.is_none() {
        slot.protected = protected_reason(occ.entry);
    }
}

fn save_snapshot(config_dir: &Path, path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    history::record_snapshot(config_dir, path, &bytes).ok()?;
    history::list_snapshots(config_dir, path)
        .ok()
        .and_then(|list| list.into_iter().next().map(|s| s.id))
}

fn ensure_backup_dir(
    config_dir: &Path,
    backup_root: &mut Option<PathBuf>,
) -> Result<PathBuf, CoreError> {
    if let Some(existing) = backup_root.as_ref() {
        return Ok(existing.clone());
    }
    let dir = config_dir
        .join("backups")
        .join(format!("deleted-{}", time::now_compact_utc()));
    std::fs::create_dir_all(&dir).map_err(|e| CoreError::io(&dir, e))?;
    *backup_root = Some(dir.clone());
    Ok(dir)
}

fn blocked_or_skipped(unit: &PlannedUnit, allow_shared: bool) -> Option<DeleteEntryItem> {
    let unit_str = fsio::path_string(&unit.unit_path);
    let shared_with_unselected = !unit.all_agents_requested
        && unit
            .affected_agents
            .iter()
            .any(|a| !unit.requested_agents.contains(a));

    if let Some(reason) = unit.protected {
        return Some(DeleteEntryItem {
            path: unit.display_path.clone(),
            target_path: Some(unit_str),
            target_kind: unit.target_kind.to_owned(),
            affected_agents: unit.affected_agents.clone(),
            shared_with_unselected,
            central_managed: unit.central_managed,
            snapshot_id: None,
            status: DeleteItemStatus::Blocked,
            reason: reason.to_owned(),
        });
    }
    if unit.node_kind == NodeKind::Missing {
        return Some(DeleteEntryItem {
            path: unit.display_path.clone(),
            target_path: Some(unit_str),
            target_kind: unit.target_kind.to_owned(),
            affected_agents: unit.affected_agents.clone(),
            shared_with_unselected,
            central_managed: unit.central_managed,
            snapshot_id: None,
            status: DeleteItemStatus::Skipped,
            reason: "Already absent on disk.".to_owned(),
        });
    }
    if shared_with_unselected && !allow_shared {
        let extra: Vec<&str> = unit
            .affected_agents
            .iter()
            .filter(|a| !unit.requested_agents.contains(*a))
            .map(AgentId::as_str)
            .collect();
        let reason = format!(
            "Shared path is also loaded by unselected provider(s): {}. Include all affected providers or confirm shared deletion.",
            extra.join(", ")
        );
        return Some(DeleteEntryItem {
            path: unit.display_path.clone(),
            target_path: Some(unit_str),
            target_kind: unit.target_kind.to_owned(),
            affected_agents: unit.affected_agents.clone(),
            shared_with_unselected: true,
            central_managed: unit.central_managed,
            snapshot_id: None,
            status: DeleteItemStatus::Blocked,
            reason,
        });
    }
    None
}

fn execute_unit(
    config_dir: &Path,
    idx: usize,
    unit: PlannedUnit,
    dry_run: bool,
    allow_shared: bool,
    backup_root: &mut Option<PathBuf>,
    symlink_notes: &mut Vec<String>,
) -> Result<DeleteEntryItem, CoreError> {
    if let Some(early) = blocked_or_skipped(&unit, allow_shared) {
        return Ok(early);
    }

    let unit_str = fsio::path_string(&unit.unit_path);
    let shared_with_unselected = !unit.all_agents_requested
        && unit
            .affected_agents
            .iter()
            .any(|a| !unit.requested_agents.contains(a));
    let suffix = if unit.central_managed {
        " Managed by Cissos central store; also remove it from the store to prevent Apply from recreating it."
    } else {
        ""
    };

    if dry_run {
        let prefix = match unit.target_kind {
            "symlink" => "Will remove provider symlink.",
            "skill_dir" => "Will back up and delete skill folder.",
            _ => "Will back up and delete file.",
        };
        return Ok(DeleteEntryItem {
            path: unit.display_path,
            target_path: Some(unit_str),
            target_kind: unit.target_kind.to_owned(),
            affected_agents: unit.affected_agents,
            shared_with_unselected,
            central_managed: unit.central_managed,
            snapshot_id: None,
            status: DeleteItemStatus::Deleted,
            reason: format!("{prefix}{suffix}"),
        });
    }

    let bdir = ensure_backup_dir(config_dir, backup_root)?;
    let snapshot_id = match unit.target_kind {
        "symlink" => {
            let target = std::fs::read_link(&unit.unit_path)
                .map_or_else(|_| "<unreadable>".to_owned(), |t| fsio::path_string(&t));
            symlink_notes.push(format!("{unit_str} -> {target}"));
            remove_symlink(&unit.unit_path, unit.node_kind)?;
            None
        }
        "skill_dir" => {
            let snap = unit
                .skill_manifest
                .as_deref()
                .and_then(|m| save_snapshot(config_dir, m));
            let name = unit
                .unit_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("skill");
            let dest = bdir.join(format!("{idx:03}-{name}"));
            backup_dir_recursive(&unit.unit_path, &dest, symlink_notes)?;
            std::fs::remove_dir_all(&unit.unit_path)
                .map_err(|e| CoreError::io(&unit.unit_path, e))?;
            snap
        }
        _ => {
            let snap = save_snapshot(config_dir, &unit.unit_path);
            let _ = backup_file_to(&bdir, idx, &unit.unit_path)?;
            std::fs::remove_file(&unit.unit_path).map_err(|e| CoreError::io(&unit.unit_path, e))?;
            snap
        }
    };

    let prefix = match unit.target_kind {
        "symlink" => "Removed provider symlink (original target untouched).",
        "skill_dir" => "Backed up and deleted skill folder.",
        _ => "Backed up and deleted file.",
    };
    Ok(DeleteEntryItem {
        path: unit.display_path,
        target_path: Some(unit_str),
        target_kind: unit.target_kind.to_owned(),
        affected_agents: unit.affected_agents,
        shared_with_unselected,
        central_managed: unit.central_managed,
        snapshot_id,
        status: DeleteItemStatus::Deleted,
        reason: format!("{prefix}{suffix}"),
    })
}

/// Preview or delete one or more allowlisted context entries across selected
/// providers, preserving safety checks and saving backups before removal.
///
/// # Errors
/// Returns [`CoreError`] when project inspection fails, backups cannot be
/// written, or `state.lock` cannot be acquired.
pub(crate) fn delete_context_entries(
    session: &Session,
    project: &crate::engine::ProjectPath,
    targets: &[DeleteEntryTarget],
    dry_run: bool,
    allow_shared: bool,
) -> Result<DeleteEntriesReport, CoreError> {
    let report = session.inspect(&InspectRequest::new(project.clone()))?;
    let occs = collect_occurrences(&report);
    let (mut items, planned) = plan_units(&occs, targets);

    let config_dir = session.env().config_dir();
    let _guard = if !dry_run && !planned.is_empty() {
        Some(StateLock::exclusive(config_dir)?)
    } else {
        None
    };

    let mut backup_root: Option<PathBuf> = None;
    let mut symlink_notes: Vec<String> = Vec::new();
    for (idx, unit) in planned.into_values().enumerate() {
        items.push(execute_unit(
            config_dir,
            idx,
            unit,
            dry_run,
            allow_shared,
            &mut backup_root,
            &mut symlink_notes,
        )?);
    }

    if let Some(ref bdir) = backup_root
        && !symlink_notes.is_empty()
    {
        let content = format!("{}\n", symlink_notes.join("\n"));
        let _ = lockfile::atomic_write_bytes(&bdir.join("symlinks.txt"), content.as_bytes(), false);
    }

    Ok(finalize_counts(
        dry_run,
        backup_root.as_deref().map(fsio::path_string),
        items,
    ))
}
