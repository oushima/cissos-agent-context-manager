//! Skill-bundle digests (§3.4): SHA-256 over sorted
//! `"<rel_posix_path>\0<sha256>\0<exec_0_or_1>\n"` lines.

use std::path::Path;

use crate::env::PlaceholderProbe;
use crate::fsio::{self, NodeKind};
use crate::hash::{normalize_lf, sha256_bytes};
use crate::types::Sha256Hex;

/// One hashed file inside a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleFile {
    /// POSIX path relative to the bundle root.
    pub rel_path: String,
    /// File hash (LF-normalized for the manifest file, raw otherwise).
    pub sha256: Sha256Hex,
    /// POSIX executable bit.
    pub executable: bool,
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &std::fs::Metadata) -> bool {
    false
}

fn read_bytes(probe: &dyn PlaceholderProbe, path: &Path) -> Option<Vec<u8>> {
    if fsio::is_placeholder(probe, path) {
        return None;
    }
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.len() > fsio::MAX_READ_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

/// Hash every file of a bundle. Returns `None` if the bundle contains a
/// symlink, a cloud placeholder, or an unreadable file.
pub fn bundle_files(
    dir: &Path,
    manifest_filename: &str,
    probe: &dyn PlaceholderProbe,
) -> Option<Vec<BundleFile>> {
    if !matches!(fsio::node_kind(dir), NodeKind::Dir | NodeKind::SymlinkToDir) {
        return None;
    }
    let mut files = Vec::new();
    let walker = ignore::WalkBuilder::new(dir)
        .standard_filters(false)
        .hidden(false)
        .follow_links(false)
        .build();
    for entry in walker {
        let entry = entry.ok()?;
        if entry.depth() == 0 {
            continue;
        }
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            return None;
        }
        if ft.is_dir() {
            continue;
        }
        let path = entry.path();
        let rel = path.strip_prefix(dir).ok()?;
        let rel_path = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let raw = read_bytes(probe, path)?;
        let sha256 = if rel_path == manifest_filename {
            let text = String::from_utf8_lossy(&raw);
            sha256_bytes(normalize_lf(&text).as_bytes())
        } else {
            sha256_bytes(&raw)
        };
        let executable = std::fs::symlink_metadata(path).is_ok_and(|m| is_executable(&m));
        files.push(BundleFile {
            rel_path,
            sha256,
            executable,
        });
    }
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Some(files)
}

/// Bundle digest over already-hashed files.
pub fn digest_of(files: &[BundleFile]) -> Sha256Hex {
    let mut lines: Vec<String> = files
        .iter()
        .map(|f| format!("{}\0{}\0{}\n", f.rel_path, f.sha256, u8::from(f.executable)))
        .collect();
    lines.sort();
    sha256_bytes(lines.concat().as_bytes())
}

/// Bundle digest of a skill directory on disk.
pub fn bundle_digest(
    dir: &Path,
    manifest_filename: &str,
    probe: &dyn PlaceholderProbe,
) -> Option<Sha256Hex> {
    bundle_files(dir, manifest_filename, probe).map(|f| digest_of(&f))
}
