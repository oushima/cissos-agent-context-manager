//! Local backup inspection, preview, and deletion under `<config_dir>/backups/`.
//!
//! Backups are created automatically before Cissos imports unmanaged rules
//! (`adopt`) or deletes context entries. This module lists every saved backup
//! set, lets front ends preview individual backed-up files safely, and removes
//! selected backup sets or all backups under `state.lock` without ever
//! following symlinks out of `<config_dir>/backups/`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::fsio;
use crate::lockfile::StateLock;

const BACKUPS_DIR_NAME: &str = "backups";
const MAX_READ_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ID_LEN: usize = 128;

/// Kind of backup set inferred from its folder naming convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    /// Created before importing unmanaged global rules (`adopt`).
    Adopt,
    /// Created before deleting context entries (`deleted-...`).
    Delete,
    /// Any other folder or file saved inside `<config_dir>/backups/`.
    Backup,
}

/// One file inside a backup set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupFileEntry {
    /// POSIX relative path inside the backup set (e.g. `claude/CLAUDE.md`).
    pub relative_path: String,
    /// File size in bytes (`0` for symlinks).
    pub bytes: u64,
    /// Last modification time in Unix epoch milliseconds, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_ms: Option<u64>,
    /// `true` when the saved entry is itself a symbolic link.
    #[serde(default)]
    pub is_symlink: bool,
}

/// One backup set stored inside `<config_dir>/backups/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupSet {
    /// Folder (or standalone file) name under `<config_dir>/backups/`.
    pub id: String,
    /// Inferred backup origin category.
    pub kind: BackupKind,
    /// Directory/file creation or modification timestamp in Unix ms, if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_ms: Option<u64>,
    /// Number of files contained in this backup set.
    pub file_count: usize,
    /// Total byte size across all files in this backup set.
    pub total_bytes: u64,
    /// Files inside this backup set, sorted by `relative_path`.
    pub files: Vec<BackupFileEntry>,
}

/// Full listing returned by [`crate::Session::list_backups`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupsReport {
    /// Absolute path to the backups root directory (`<config_dir>/backups`).
    pub backups_dir: String,
    /// Total number of backup sets present.
    pub total_backups: usize,
    /// Total number of files across all backup sets.
    pub total_files: usize,
    /// Total bytes occupied across all backup sets.
    pub total_bytes: u64,
    /// Backup sets ordered newest first.
    pub backups: Vec<BackupSet>,
}

/// Report returned by [`crate::Session::delete_backups`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteBackupsReport {
    /// Backup set IDs that were removed.
    pub deleted_ids: Vec<String>,
    /// Total number of files removed across deleted backup sets.
    pub deleted_files: usize,
    /// Total bytes freed across deleted backup sets.
    pub freed_bytes: u64,
    /// Requested IDs that were not found on disk.
    pub missing_ids: Vec<String>,
    /// Number of backup sets remaining after deletion.
    pub remaining_backups: usize,
    /// Total bytes remaining across kept backup sets.
    pub remaining_bytes: u64,
}

fn backups_root(config_dir: &Path) -> PathBuf {
    config_dir.join(BACKUPS_DIR_NAME)
}

fn system_time_ms(t: SystemTime) -> Option<u64> {
    let dur = t.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(dur.as_millis()).ok()
}

fn metadata_time_ms(meta: &fs::Metadata) -> Option<u64> {
    meta.modified().ok().and_then(system_time_ms)
}

fn infer_kind(id: &str) -> BackupKind {
    if id.starts_with("deleted-") {
        BackupKind::Delete
    } else if id.len() >= 13
        && id.as_bytes().get(8) == Some(&b'-')
        && id.bytes().take(8).all(|b| b.is_ascii_digit())
        && id.bytes().skip(9).take(4).all(|b| b.is_ascii_digit())
    {
        BackupKind::Adopt
    } else {
        BackupKind::Backup
    }
}

fn validate_backup_id(id: &str) -> Result<(), CoreError> {
    if id.is_empty() || id.len() > MAX_ID_LEN {
        return Err(CoreError::InvalidArgument(
            "backup id must be 1..=128 characters".to_owned(),
        ));
    }
    if id == "."
        || id == ".."
        || id.starts_with('.')
        || id.contains('/')
        || id.contains('\\')
        || id.chars().any(char::is_control)
    {
        return Err(CoreError::InvalidArgument(format!(
            "invalid backup id `{id}`"
        )));
    }
    Ok(())
}

fn validate_relative_path(rel: &str) -> Result<PathBuf, CoreError> {
    if rel.is_empty() || rel.contains('\\') || rel.chars().any(char::is_control) {
        return Err(CoreError::InvalidArgument(format!(
            "invalid backup file path `{rel}`"
        )));
    }
    let path = Path::new(rel);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            _ => {
                return Err(CoreError::InvalidArgument(format!(
                    "invalid backup file path `{rel}`"
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(CoreError::InvalidArgument(format!(
            "invalid backup file path `{rel}`"
        )));
    }
    Ok(clean)
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<BackupFileEntry>) -> Result<(), CoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(it) => it,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(CoreError::io(dir, e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| CoreError::io(dir, e))?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| CoreError::io(&path, e))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            let rel = path.strip_prefix(base).unwrap_or(&path);
            out.push(BackupFileEntry {
                relative_path: to_posix_rel(rel),
                bytes: 0,
                modified_ms: metadata_time_ms(&meta),
                is_symlink: true,
            });
        } else if ft.is_dir() {
            collect_files(base, &path, out)?;
        } else if ft.is_file() {
            let rel = path.strip_prefix(base).unwrap_or(&path);
            out.push(BackupFileEntry {
                relative_path: to_posix_rel(rel),
                bytes: meta.len(),
                modified_ms: metadata_time_ms(&meta),
                is_symlink: false,
            });
        }
    }
    Ok(())
}

fn to_posix_rel(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn scan_backup_set(root: &Path, id: &str) -> Result<Option<BackupSet>, CoreError> {
    let path = root.join(id);
    let meta = match fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(CoreError::io(&path, e)),
    };
    let ft = meta.file_type();
    if ft.is_symlink() {
        return Ok(None);
    }
    let created_ms = meta
        .created()
        .ok()
        .and_then(system_time_ms)
        .or_else(|| metadata_time_ms(&meta));
    let mut files = Vec::new();
    if ft.is_dir() {
        collect_files(&path, &path, &mut files)?;
        files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    } else if ft.is_file() {
        files.push(BackupFileEntry {
            relative_path: id.to_owned(),
            bytes: meta.len(),
            modified_ms: metadata_time_ms(&meta),
            is_symlink: false,
        });
    } else {
        return Ok(None);
    }
    let total_bytes = files.iter().map(|f| f.bytes).sum();
    let file_count = files.len();
    Ok(Some(BackupSet {
        id: id.to_owned(),
        kind: infer_kind(id),
        created_ms,
        file_count,
        total_bytes,
        files,
    }))
}

/// List all local backup sets inside `<config_dir>/backups/`, newest first.
///
/// # Errors
/// Returns [`CoreError::Io`] if `<config_dir>/backups` exists and cannot be read.
pub(crate) fn list_backups(config_dir: &Path) -> Result<BackupsReport, CoreError> {
    let root = backups_root(config_dir);
    let mut backups = Vec::new();
    match fs::read_dir(&root) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(|e| CoreError::io(&root, e))?;
                let file_name = entry.file_name();
                let Some(id) = file_name.to_str() else {
                    continue;
                };
                if validate_backup_id(id).is_err() {
                    continue;
                }
                if let Some(set) = scan_backup_set(&root, id)? {
                    backups.push(set);
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(CoreError::io(&root, e)),
    }
    backups.sort_by(|a, b| {
        b.created_ms
            .cmp(&a.created_ms)
            .then_with(|| b.id.cmp(&a.id))
    });
    let total_backups = backups.len();
    let total_files = backups.iter().map(|b| b.file_count).sum();
    let total_bytes = backups.iter().map(|b| b.total_bytes).sum();
    Ok(BackupsReport {
        backups_dir: fsio::path_string(&root),
        total_backups,
        total_files,
        total_bytes,
        backups,
    })
}

/// Read the text content of a single file inside `<config_dir>/backups/<id>`.
///
/// # Errors
/// Rejects invalid IDs, path traversal, symlinks, files larger than 2 MiB, or missing files.
pub(crate) fn read_backup_file(
    config_dir: &Path,
    id: &str,
    relative_path: &str,
) -> Result<String, CoreError> {
    validate_backup_id(id)?;
    let rel = validate_relative_path(relative_path)?;
    let root = backups_root(config_dir);
    let entry_path = root.join(id);
    let entry_meta = fs::symlink_metadata(&entry_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CoreError::InvalidArgument(format!("backup `{id}` not found"))
        } else {
            CoreError::io(&entry_path, e)
        }
    })?;
    if entry_meta.file_type().is_symlink() {
        return Err(CoreError::Safety(
            "Refusing to follow symlinked backup entry.".to_owned(),
        ));
    }

    let target = if entry_meta.file_type().is_file() {
        if relative_path != id {
            return Err(CoreError::InvalidArgument(format!(
                "backup file `{relative_path}` not found in `{id}`"
            )));
        }
        entry_path
    } else {
        // Walk each path segment checking that no intermediate component is a symlink.
        let mut cursor = entry_path;
        for comp in rel.components() {
            cursor.push(comp);
            let seg_meta = fs::symlink_metadata(&cursor).map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    CoreError::InvalidArgument(format!(
                        "backup file `{relative_path}` not found in `{id}`"
                    ))
                } else {
                    CoreError::io(&cursor, e)
                }
            })?;
            if seg_meta.file_type().is_symlink() {
                return Err(CoreError::Safety(
                    "Refusing to read through symlink inside backup.".to_owned(),
                ));
            }
        }
        cursor
    };

    let meta = fs::symlink_metadata(&target).map_err(|e| CoreError::io(&target, e))?;
    if !meta.file_type().is_file() {
        return Err(CoreError::InvalidArgument(format!(
            "`{relative_path}` is not a regular file"
        )));
    }
    if meta.len() > MAX_READ_BYTES {
        return Err(CoreError::Safety(
            "Backup file is too large to preview (max 2 MiB).".to_owned(),
        ));
    }
    let bytes = fs::read(&target).map_err(|e| CoreError::io(&target, e))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Delete selected backup sets or all backups inside `<config_dir>/backups/` under `state.lock`.
///
/// # Errors
/// Rejects empty selection when `delete_all` is `false`, invalid backup IDs,
/// symlinked backup folders, or lock/I/O failures.
pub(crate) fn delete_backups(
    config_dir: &Path,
    ids: &[String],
    delete_all: bool,
) -> Result<DeleteBackupsReport, CoreError> {
    if !delete_all && ids.is_empty() {
        return Err(CoreError::InvalidArgument(
            "ids must not be empty when delete_all is false".to_owned(),
        ));
    }
    if !delete_all {
        for id in ids {
            validate_backup_id(id)?;
        }
    }

    let _guard = StateLock::exclusive(config_dir)?;
    let root = backups_root(config_dir);

    let targets: Vec<String> = if delete_all {
        let current = list_backups(config_dir)?;
        current.backups.into_iter().map(|b| b.id).collect()
    } else {
        let mut seen = BTreeSet::new();
        ids.iter()
            .filter(|id| seen.insert((*id).clone()))
            .cloned()
            .collect()
    };

    let mut deleted_ids = Vec::new();
    let mut deleted_files = 0usize;
    let mut freed_bytes = 0u64;
    let mut missing_ids = Vec::new();

    for id in targets {
        let path = root.join(&id);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                missing_ids.push(id);
                continue;
            }
            Err(e) => return Err(CoreError::io(&path, e)),
        };
        if meta.file_type().is_symlink() {
            return Err(CoreError::Safety(format!(
                "Refusing to delete symlinked backup entry `{id}`."
            )));
        }
        let (files_in_set, bytes_in_set) = match scan_backup_set(&root, &id)? {
            Some(set) => (set.file_count, set.total_bytes),
            None => (0, 0),
        };
        if meta.file_type().is_dir() {
            fs::remove_dir_all(&path).map_err(|e| CoreError::io(&path, e))?;
        } else if meta.file_type().is_file() {
            fs::remove_file(&path).map_err(|e| CoreError::io(&path, e))?;
        } else {
            return Err(CoreError::Safety(format!(
                "Refusing to delete non-file/non-directory backup entry `{id}`."
            )));
        }
        deleted_ids.push(id);
        deleted_files = deleted_files.saturating_add(files_in_set);
        freed_bytes = freed_bytes.saturating_add(bytes_in_set);
    }

    let after = list_backups(config_dir)?;
    Ok(DeleteBackupsReport {
        deleted_ids,
        deleted_files,
        freed_bytes,
        missing_ids,
        remaining_backups: after.total_backups,
        remaining_bytes: after.total_bytes,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn lists_reads_deletes_selected_and_all_backups_safely() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cissos");
        let b1 = cfg.join("backups/20261221-0250/claude");
        let b2 = cfg.join("backups/deleted-20261221-0310");
        fs::create_dir_all(&b1).unwrap();
        fs::create_dir_all(&b2).unwrap();
        fs::write(b1.join("CLAUDE.md"), "hello rule").unwrap();
        fs::write(b2.join("old-skill.md"), "old content!").unwrap();

        let listed = list_backups(&cfg).unwrap();
        assert_eq!(listed.total_backups, 2);
        assert_eq!(listed.total_files, 2);
        assert_eq!(listed.total_bytes, 22);
        let adopt = listed
            .backups
            .iter()
            .find(|b| b.id == "20261221-0250")
            .unwrap();
        assert_eq!(adopt.kind, BackupKind::Adopt);
        assert_eq!(adopt.files[0].relative_path, "claude/CLAUDE.md");

        let del_set = listed
            .backups
            .iter()
            .find(|b| b.id == "deleted-20261221-0310")
            .unwrap();
        assert_eq!(del_set.kind, BackupKind::Delete);

        // Safe preview read works; traversal is rejected.
        let content = read_backup_file(&cfg, "20261221-0250", "claude/CLAUDE.md").unwrap();
        assert_eq!(content, "hello rule");
        assert!(read_backup_file(&cfg, "../secret", "x").is_err());
        assert!(read_backup_file(&cfg, "20261221-0250", "../other").is_err());
        assert!(delete_backups(&cfg, &[], false).is_err());
        assert!(delete_backups(&cfg, &["../escape".to_owned()], false).is_err());

        // Delete one selected backup plus one missing ID.
        let partial = delete_backups(
            &cfg,
            &["20261221-0250".to_owned(), "does-not-exist".to_owned()],
            false,
        )
        .unwrap();
        assert_eq!(partial.deleted_ids, vec!["20261221-0250"]);
        assert_eq!(partial.deleted_files, 1);
        assert_eq!(partial.freed_bytes, 10);
        assert_eq!(partial.missing_ids, vec!["does-not-exist"]);
        assert_eq!(partial.remaining_backups, 1);
        assert_eq!(partial.remaining_bytes, 12);

        // Delete all remaining backups; root directory stays intact.
        let all = delete_backups(&cfg, &[], true).unwrap();
        assert_eq!(all.deleted_ids, vec!["deleted-20261221-0310"]);
        assert_eq!(all.freed_bytes, 12);
        assert_eq!(all.remaining_backups, 0);
        assert_eq!(all.remaining_bytes, 0);
        assert!(cfg.join("backups").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_backup_folder_and_file() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cissos");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(cfg.join("backups/real-backup")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.md"), "top secret").unwrap();

        std::os::unix::fs::symlink(&outside, cfg.join("backups/linked-dir")).unwrap();
        std::os::unix::fs::symlink(
            outside.join("secret.md"),
            cfg.join("backups/real-backup/link.md"),
        )
        .unwrap();

        // Symlinked backup folder is ignored in listing and rejected on direct delete/read.
        let listed = list_backups(&cfg).unwrap();
        assert_eq!(listed.total_backups, 1);
        assert!(read_backup_file(&cfg, "linked-dir", "secret.md").is_err());
        assert!(read_backup_file(&cfg, "real-backup", "link.md").is_err());
        assert!(delete_backups(&cfg, &["linked-dir".to_owned()], false).is_err());

        // Deleting real-backup removes the symlink entry without touching the target file.
        let rep = delete_backups(&cfg, &[], true).unwrap();
        assert_eq!(rep.deleted_ids, vec!["real-backup"]);
        assert!(outside.join("secret.md").is_file());
        assert_eq!(
            fs::read_to_string(outside.join("secret.md")).unwrap(),
            "top secret"
        );
    }

    #[test]
    fn empty_missing_backups_dir_returns_empty_report() {
        let tmp = tempfile::tempdir().unwrap();
        let rep = list_backups(&tmp.path().join("nope")).unwrap();
        assert_eq!(rep.total_backups, 0);
        assert_eq!(rep.total_files, 0);
        assert_eq!(rep.total_bytes, 0);
        assert_eq!(rep.backups, Vec::new());
    }
}
