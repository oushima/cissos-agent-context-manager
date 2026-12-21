//! User- and MCP-assigned source overrides stored in `<config_dir>/sources.json`.
//!
//! Overrides never mutate agent rule or skill files (preserving file hashes and
//! token budgets). When set, an entry's canonical path maps to a verified
//! [`Publisher`] and optional developer/repository name.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::engine::{InspectRequest, ProjectPath, Session};
use crate::error::CoreError;
use crate::fsio;
use crate::lockfile::{self, StateLock};
use crate::types::Publisher;

const SCHEMA_VERSION: u32 = 1;
const SOURCES_FILENAME: &str = "sources.json";

/// One stored source override.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceOverride {
    /// Assigned publisher category.
    pub publisher: Publisher,
    /// Optional author, plugin, or `owner/repo` label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SourcesFile {
    #[serde(default = "default_schema")]
    schema_version: u32,
    #[serde(default)]
    entries: BTreeMap<String, SourceOverride>,
}

fn default_schema() -> u32 {
    SCHEMA_VERSION
}

/// Report returned by [`Session::set_entry_source`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetEntrySourceReport {
    /// Canonical path whose source override was updated or cleared.
    pub path: String,
    /// Resulting publisher (`null` when cleared back to auto-detection).
    pub publisher: Option<Publisher>,
    /// Resulting label (`null` when cleared or not applicable).
    pub name: Option<String>,
    /// `true` when the override was cleared instead of set.
    pub cleared: bool,
}

fn sources_path(config_dir: &Path) -> std::path::PathBuf {
    config_dir.join(SOURCES_FILENAME)
}

/// Read `<config_dir>/sources.json` if present. Never creates files on disk.
pub(crate) fn load_sources(config_dir: &Path) -> BTreeMap<String, SourceOverride> {
    let p = sources_path(config_dir);
    let Ok(raw) = std::fs::read_to_string(p) else {
        return BTreeMap::new();
    };
    let Ok(parsed) = serde_json::from_str::<SourcesFile>(&raw) else {
        return BTreeMap::new();
    };
    parsed.entries
}

fn normalize_name(name: Option<&str>) -> Option<String> {
    name.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(120).collect())
}

/// Set or clear a persistent source override for an allowlisted context entry.
///
/// # Errors
/// Rejects relative paths, paths not in the active project's discovered context,
/// missing names for `third_party`/`plugin` if invalid, or lock/I/O failures.
pub(crate) fn set_entry_source(
    session: &Session,
    project: &ProjectPath,
    target: &Path,
    publisher: Option<Publisher>,
    name: Option<&str>,
) -> Result<SetEntrySourceReport, CoreError> {
    if !target.is_absolute() {
        return Err(CoreError::InvalidArgument(
            "path must be absolute".to_owned(),
        ));
    }
    let report = session.inspect(&InspectRequest::new(project.clone()))?;
    let req_str = fsio::path_string(target);
    let req_canon = dunce::canonicalize(target)
        .ok()
        .map(|p| fsio::path_string(&p));

    let mut matched_key: Option<String> = None;
    for ag in &report.agents {
        for entry in &ag.entries {
            let matches = entry.path == req_str
                || entry.canonical_path.as_deref() == Some(req_str.as_str())
                || req_canon.as_ref().is_some_and(|c| {
                    entry.canonical_path.as_deref() == Some(c.as_str()) || entry.path == *c
                });
            if matches {
                matched_key = Some(
                    entry
                        .canonical_path
                        .clone()
                        .unwrap_or_else(|| entry.path.clone()),
                );
                break;
            }
        }
        if matched_key.is_some() {
            break;
        }
    }

    let Some(key) = matched_key else {
        return Err(CoreError::Safety(
            "File is not part of the active project's discovered agent context.".to_owned(),
        ));
    };

    let config_dir = session.env().config_dir();
    let _guard = StateLock::exclusive(config_dir)?;
    let mut entries = load_sources(config_dir);

    let result = if let Some(pub_kind) = publisher {
        if pub_kind == Publisher::Local {
            entries.remove(&key);
            SetEntrySourceReport {
                path: key,
                publisher: None,
                name: None,
                cleared: true,
            }
        } else {
            let clean_name = match pub_kind {
                Publisher::Plugin | Publisher::ThirdParty => normalize_name(name),
                _ => None,
            };
            entries.insert(
                key.clone(),
                SourceOverride {
                    publisher: pub_kind,
                    name: clean_name.clone(),
                },
            );
            SetEntrySourceReport {
                path: key,
                publisher: Some(pub_kind),
                name: clean_name,
                cleared: false,
            }
        }
    } else {
        entries.remove(&key);
        SetEntrySourceReport {
            path: key,
            publisher: None,
            name: None,
            cleared: true,
        }
    };

    let file = SourcesFile {
        schema_version: SCHEMA_VERSION,
        entries,
    };
    let bytes =
        serde_json::to_vec_pretty(&file).map_err(|e| CoreError::InvalidArgument(e.to_string()))?;
    lockfile::atomic_write_bytes(&sources_path(config_dir), &bytes, false)?;
    Ok(result)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::env::Env;

    #[test]
    fn sets_persists_and_clears_source_override_without_touching_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let cfg = home.join(".config/cissos");
        let repo = home.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let skill_dir = home.join(".agents/skills/my-skill");
        std::fs::create_dir_all(&skill_dir).unwrap();
        let skill_md = skill_dir.join("SKILL.md");
        std::fs::write(&skill_md, "---\nname: my-skill\n---\nbody\n").unwrap();

        let env = Env::new(&home, &cfg).with_system_root(root.join("sys"));
        let session = Session::load(env).unwrap();
        let project = ProjectPath::from_cli(&repo).unwrap();

        // Set to third_party with owner/repo.
        let rep = session
            .set_entry_source(
                &project,
                &skill_md,
                Some(Publisher::ThirdParty),
                Some("acme/my-skill"),
            )
            .unwrap();
        assert!(!rep.cleared);
        assert_eq!(rep.publisher, Some(Publisher::ThirdParty));
        assert_eq!(rep.name.as_deref(), Some("acme/my-skill"));

        // Inspect reflects override immediately.
        let inspected = session
            .inspect(&InspectRequest::new(project.clone()))
            .unwrap();
        let entry = inspected
            .agents
            .iter()
            .flat_map(|a| &a.entries)
            .find(|e| e.skill.as_ref().is_some_and(|s| s.name == "my-skill"))
            .expect("discovered skill");
        assert_eq!(entry.publisher, Publisher::ThirdParty);
        assert_eq!(entry.publisher_name.as_deref(), Some("acme/my-skill"));

        // Clear override -> reverts to auto-detected Local.
        let cleared = session
            .set_entry_source(&project, &skill_md, None, None)
            .unwrap();
        assert!(cleared.cleared);
        let inspected2 = session.inspect(&InspectRequest::new(project)).unwrap();
        let entry2 = inspected2
            .agents
            .iter()
            .flat_map(|a| &a.entries)
            .find(|e| e.skill.as_ref().is_some_and(|s| s.name == "my-skill"))
            .expect("discovered skill");
        assert_eq!(entry2.publisher, Publisher::Local);
        assert!(entry2.publisher_name.is_none());

        // Original SKILL.md was never mutated.
        assert_eq!(
            std::fs::read_to_string(&skill_md).unwrap(),
            "---\nname: my-skill\n---\nbody\n"
        );
    }
}
