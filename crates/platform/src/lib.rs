//! Isolated OS probes for Cissos.
//!
//! Every probe here is **non-hydrating**: it only inspects file-system
//! metadata (`lstat` / `GetFileAttributesW`) and never opens file contents, so
//! it is safe to call on iCloud Drive, `OneDrive`, or Dropbox placeholders
//! without triggering a download.

use std::path::{Path, PathBuf};

/// macOS `SF_DATALESS` flag from `<sys/stat.h>`: the file's data lives in the
/// cloud and reading it would trigger materialization.
#[cfg(target_os = "macos")]
const SF_DATALESS: u32 = 0x4000_0000;

/// Returns `true` when `path` is a cloud placeholder whose contents are not
/// present locally (reading it would trigger a network download or stall).
///
/// - macOS: `lstat` and test `st_flags & SF_DATALESS`.
/// - Windows: `GetFileAttributesW` and test `FILE_ATTRIBUTE_OFFLINE |
///   FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`.
/// - Other platforms: always `false`.
///
/// Missing or inaccessible paths return `false`; callers handle those through
/// their normal I/O error paths.
pub fn is_cloud_placeholder(path: &Path) -> bool {
    imp::is_cloud_placeholder(path)
}

/// Returns the current user's home directory, if it can be determined.
pub fn home_dir() -> Option<PathBuf> {
    std::env::home_dir().filter(|p| !p.as_os_str().is_empty())
}

/// Returns `true` when both paths live on the same mounted device (or when
/// that cannot be determined on this platform). Used to stop upward directory
/// walks at mount boundaries.
pub fn same_device(a: &Path, b: &Path) -> bool {
    imp::same_device(a, b)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::os::macos::fs::MetadataExt;
    use std::path::Path;

    pub(crate) fn is_cloud_placeholder(path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|m| m.st_flags() & super::SF_DATALESS != 0)
    }

    pub(crate) fn same_device(a: &Path, b: &Path) -> bool {
        super::unix_same_device(a, b)
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, GetFileAttributesW,
        INVALID_FILE_ATTRIBUTES,
    };

    pub(crate) fn is_cloud_placeholder(path: &Path) -> bool {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let attrs = file_attributes(&wide);
        attrs != INVALID_FILE_ATTRIBUTES
            && attrs & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) != 0
    }

    /// Safe wrapper around `GetFileAttributesW`.
    ///
    /// `wide` must be NUL-terminated; this is enforced by the only caller
    /// above, and checked again here so a malformed buffer returns
    /// `INVALID_FILE_ATTRIBUTES` instead of reading out of bounds.
    #[allow(unsafe_code)]
    fn file_attributes(wide: &[u16]) -> u32 {
        if wide.last() != Some(&0) {
            return INVALID_FILE_ATTRIBUTES;
        }
        // SAFETY: `wide` is a valid, NUL-terminated UTF-16 buffer (checked
        // above) that outlives this call. `GetFileAttributesW` only reads the
        // string and queries metadata; it never opens file contents and so
        // never triggers a cloud recall.
        unsafe { GetFileAttributesW(wide.as_ptr()) }
    }

    pub(crate) fn same_device(_a: &Path, _b: &Path) -> bool {
        true
    }
}

#[cfg(all(not(target_os = "macos"), not(windows)))]
mod imp {
    use std::path::Path;

    pub(crate) fn is_cloud_placeholder(_path: &Path) -> bool {
        false
    }

    pub(crate) fn same_device(a: &Path, b: &Path) -> bool {
        #[cfg(unix)]
        {
            super::unix_same_device(a, b)
        }
        #[cfg(not(unix))]
        {
            let _ = (a, b);
            true
        }
    }
}

#[cfg(unix)]
fn unix_same_device(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev(),
        _ => true,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn regular_temp_file_is_not_a_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("rules.md");
        std::fs::write(&file, "# rules\n").unwrap();
        assert!(!is_cloud_placeholder(&file));
        assert!(!is_cloud_placeholder(dir.path()));
    }

    #[test]
    fn missing_path_is_not_a_placeholder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_cloud_placeholder(&dir.path().join("missing.md")));
    }

    #[test]
    fn same_directory_is_same_device() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        assert!(same_device(dir.path(), &sub));
    }
}
