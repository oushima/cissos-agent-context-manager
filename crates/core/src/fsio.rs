//! Guarded file access: every read goes through the cloud-placeholder probe
//! first, and is capped in size.

use std::io::ErrorKind as IoKind;
use std::path::{Path, PathBuf};

use crate::env::PlaceholderProbe;

/// Files larger than this are never read into memory.
pub(crate) const MAX_READ_BYTES: u64 = 8 * 1024 * 1024;

/// Outcome of a guarded read.
#[derive(Debug)]
pub(crate) enum ReadOutcome {
    /// File contents (lossy UTF-8) plus exact on-disk byte length.
    Text { text: String, bytes: u64 },
    /// Cloud placeholder: contents intentionally not read.
    Placeholder,
    /// Path does not exist.
    NotFound,
    /// File exceeds [`MAX_READ_BYTES`].
    TooLarge { bytes: u64 },
    /// Any other I/O error.
    Error(std::io::Error),
}

/// `true` when `path` (or, for a symlink, its resolved target) is a cloud
/// placeholder. Never opens file contents.
pub(crate) fn is_placeholder(probe: &dyn PlaceholderProbe, path: &Path) -> bool {
    if probe.is_cloud_placeholder(path) {
        return true;
    }
    let is_link = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    if is_link && let Ok(target) = dunce::canonicalize(path) {
        return probe.is_cloud_placeholder(&target);
    }
    false
}

/// Read a text file after the placeholder check.
pub(crate) fn read_text(probe: &dyn PlaceholderProbe, path: &Path) -> ReadOutcome {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == IoKind::NotFound => return ReadOutcome::NotFound,
        Err(e) => return ReadOutcome::Error(e),
        Ok(_) => {}
    }
    if is_placeholder(probe, path) {
        return ReadOutcome::Placeholder;
    }
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_READ_BYTES => {
            return ReadOutcome::TooLarge { bytes: meta.len() };
        }
        Ok(_) => {}
        Err(e) if e.kind() == IoKind::NotFound => return ReadOutcome::NotFound,
        Err(e) => return ReadOutcome::Error(e),
    }
    match std::fs::read(path) {
        Ok(raw) => {
            let bytes = raw.len() as u64;
            let text = match String::from_utf8(raw) {
                Ok(s) => s,
                Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
            };
            ReadOutcome::Text { text, bytes }
        }
        Err(e) if e.kind() == IoKind::NotFound => ReadOutcome::NotFound,
        Err(e) => ReadOutcome::Error(e),
    }
}

/// Lightweight `lstat` classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeKind {
    File,
    Dir,
    SymlinkToFile,
    SymlinkToDir,
    BrokenSymlink,
    Missing,
    Other,
}

pub(crate) fn node_kind(path: &Path) -> NodeKind {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return NodeKind::Missing;
    };
    let ft = meta.file_type();
    if ft.is_symlink() {
        return match std::fs::metadata(path) {
            Ok(m) if m.is_dir() => NodeKind::SymlinkToDir,
            Ok(m) if m.is_file() => NodeKind::SymlinkToFile,
            Ok(_) => NodeKind::Other,
            Err(_) => NodeKind::BrokenSymlink,
        };
    }
    if ft.is_dir() {
        NodeKind::Dir
    } else if ft.is_file() {
        NodeKind::File
    } else {
        NodeKind::Other
    }
}

/// Canonical path (Windows `\\?\` prefix stripped), falling back to the
/// input when canonicalization fails.
pub(crate) fn canonical_or_self(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// POSIX-style string form of a path (for JSON output and lock keys).
pub(crate) fn path_string(path: &Path) -> String {
    let s = path.to_string_lossy();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.into_owned()
    }
}
