//! Local 30-day Time Machine snapshot history for context files edited through
//! Cissos. Every write snapshots the previous exact contents first, and any
//! snapshot older than 30 days is pruned automatically.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::hash;
use crate::lockfile;

/// Retention window: 30 days in milliseconds.
pub const RETENTION_MS: u64 = 30 * 24 * 60 * 60 * 1000;

/// Metadata for one saved snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySnapshot {
    /// Numeric Unix-epoch millisecond snapshot identifier.
    pub id: String,
    /// When this version was captured (Unix ms).
    pub timestamp_ms: u64,
    /// Size of the snapshot in bytes.
    pub bytes: u64,
    /// Short single-line excerpt for quick recognition.
    pub preview: String,
}

fn now_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

fn bucket_dir(config_dir: &Path, actual_path: &Path) -> PathBuf {
    let key = hash::sha256_bytes(actual_path.to_string_lossy().as_bytes());
    config_dir.join("history").join(key.as_str())
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
}

fn preview_line(content: &[u8]) -> String {
    let text = String::from_utf8_lossy(content);
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("---"))
        .unwrap_or("(empty file)")
        .chars()
        .take(90)
        .collect()
}

/// Prune snapshots older than 30 days inside `dir`.
fn prune_expired(dir: &Path, cutoff_ms: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if let Ok(ts) = stem.parse::<u64>()
            && ts < cutoff_ms
        {
            let _ = fs::remove_file(&path);
        }
    }
}

/// Save a snapshot of `previous_bytes` before overwriting `actual_path`.
/// Deduplicates if the exact latest snapshot already has identical bytes.
///
/// # Errors
/// Returns I/O or lockfile write errors.
pub fn record_snapshot(
    config_dir: &Path,
    actual_path: &Path,
    previous_bytes: &[u8],
) -> Result<(), CoreError> {
    let dir = bucket_dir(config_dir, actual_path);
    let now = now_ms();
    prune_expired(&dir, now.saturating_sub(RETENTION_MS));

    let prev_hash = hash::sha256_bytes(previous_bytes);
    if let Ok(mut list) = list_snapshots(config_dir, actual_path)
        && let Some(latest) = list.drain(..).next()
        && let Ok(existing) = read_snapshot(config_dir, actual_path, &latest.id)
        && hash::sha256_bytes(existing.as_bytes()) == prev_hash
    {
        return Ok(());
    }

    // Ensure unique strictly increasing id even for rapid edits within the same millisecond.
    let mut ts = now;
    while dir.join(format!("{ts}.md")).exists() {
        ts = ts.saturating_add(1);
    }
    let snap_path = dir.join(format!("{ts}.md"));
    lockfile::atomic_write_bytes(&snap_path, previous_bytes, false)?;
    Ok(())
}

/// List non-expired snapshots for `actual_path`, newest first.
///
/// # Errors
/// Returns I/O errors if the history directory cannot be read.
pub fn list_snapshots(
    config_dir: &Path,
    actual_path: &Path,
) -> Result<Vec<HistorySnapshot>, CoreError> {
    let dir = bucket_dir(config_dir, actual_path);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let cutoff = now_ms().saturating_sub(RETENTION_MS);
    prune_expired(&dir, cutoff);

    let mut out = Vec::new();
    for entry in fs::read_dir(&dir)
        .map_err(|e| CoreError::Safety(format!("could not read history: {e}")))?
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(timestamp_ms) = stem.parse::<u64>() else {
            continue;
        };
        if timestamp_ms < cutoff {
            continue;
        }
        let bytes = fs::read(&path).unwrap_or_default();
        out.push(HistorySnapshot {
            id: stem.to_owned(),
            timestamp_ms,
            bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            preview: preview_line(&bytes),
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.timestamp_ms));
    Ok(out)
}

/// Read the raw UTF-8 text of a specific snapshot id.
///
/// # Errors
/// Rejects invalid snapshot IDs or missing snapshots.
pub fn read_snapshot(
    config_dir: &Path,
    actual_path: &Path,
    id: &str,
) -> Result<String, CoreError> {
    if !is_safe_id(id) {
        return Err(CoreError::InvalidArgument(
            "invalid snapshot id".to_owned(),
        ));
    }
    let snap_path = bucket_dir(config_dir, actual_path).join(format!("{id}.md"));
    let raw = fs::read(&snap_path)
        .map_err(|_| CoreError::InvalidArgument("snapshot not found or expired".to_owned()))?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn records_lists_reads_and_prunes_expired() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cfg");
        let file = tmp.path().join("CLAUDE.md");

        record_snapshot(&cfg, &file, b"# First version\nHello\n").unwrap();
        record_snapshot(&cfg, &file, b"# First version\nHello\n").unwrap(); // dedup
        let list = list_snapshots(&cfg, &file).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].preview, "# First version");

        record_snapshot(&cfg, &file, b"# Second version\nUpdated\n").unwrap();
        let list2 = list_snapshots(&cfg, &file).unwrap();
        assert_eq!(list2.len(), 2);
        assert!(list2[0].timestamp_ms >= list2[1].timestamp_ms);

        let body = read_snapshot(&cfg, &file, &list2[0].id).unwrap();
        assert!(body.contains("Second version"));

        // Inject an expired snapshot (> 30 days old) and verify pruning.
        let old_ts = now_ms().saturating_sub(RETENTION_MS + 60_000);
        let old_path = bucket_dir(&cfg, &file).join(format!("{old_ts}.md"));
        fs::write(&old_path, b"old").unwrap();
        let list3 = list_snapshots(&cfg, &file).unwrap();
        assert_eq!(list3.len(), 2);
        assert!(!old_path.exists());
    }
}
