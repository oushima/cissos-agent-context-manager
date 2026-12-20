//! Advisory locking (`state.lock`), atomic same-directory writes, and
//! `lock.json` persistence.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tempfile::NamedTempFile;

use crate::error::CoreError;
use crate::schema::lock::LockFile;
use crate::schema::{SCHEMA_VERSION, parse_versioned_json};
use crate::time;

/// Maximum wait for acquiring `state.lock` (exit code 3 on timeout).
pub const LOCK_TIMEOUT: Duration = Duration::from_secs(5);
const LOCK_POLL_INTERVAL: Duration = Duration::from_millis(25);
const PERSIST_MAX_ATTEMPTS: usize = 5;
const PERSIST_BACKOFF: Duration = Duration::from_millis(50);

/// Advisory lock guard held for the duration of a mutating operation (or a
/// shared read of `lock.json`).
#[derive(Debug)]
pub struct StateLock {
    file: File,
    path: PathBuf,
}

impl StateLock {
    /// Acquire an exclusive lock on `<config_dir>/state.lock`.
    ///
    /// # Errors
    /// Returns [`CoreError::LockTimeout`] after `timeout` (exit code 3).
    pub fn exclusive(config_dir: &Path) -> Result<Self, CoreError> {
        Self::acquire(config_dir, true, LOCK_TIMEOUT)
    }

    /// Acquire an exclusive lock with a custom timeout (tests).
    ///
    /// # Errors
    /// Returns [`CoreError::LockTimeout`] after `timeout`.
    pub fn exclusive_with_timeout(config_dir: &Path, timeout: Duration) -> Result<Self, CoreError> {
        Self::acquire(config_dir, true, timeout)
    }

    /// Acquire a shared lock on `<config_dir>/state.lock`.
    ///
    /// # Errors
    /// Returns [`CoreError::LockTimeout`] after `timeout`.
    pub fn shared(config_dir: &Path) -> Result<Self, CoreError> {
        Self::acquire(config_dir, false, LOCK_TIMEOUT)
    }

    fn acquire(config_dir: &Path, exclusive: bool, timeout: Duration) -> Result<Self, CoreError> {
        std::fs::create_dir_all(config_dir).map_err(|e| CoreError::io(config_dir, e))?;
        let path = config_dir.join("state.lock");
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| CoreError::io(&path, e))?;
        let deadline = Instant::now() + timeout;
        loop {
            let res = if exclusive {
                file.try_lock()
            } else {
                file.try_lock_shared()
            };
            match res {
                Ok(()) => return Ok(Self { file, path }),
                Err(std::fs::TryLockError::WouldBlock) => {
                    if Instant::now() >= deadline {
                        return Err(CoreError::LockTimeout { path });
                    }
                    std::thread::sleep(LOCK_POLL_INTERVAL);
                }
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(CoreError::io(&path, e));
                }
            }
        }
    }

    /// Path of the lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// Atomically write `bytes` to `target` using a same-directory temp file,
/// `sync_all()`, and bounded retry on Windows sharing violations.
///
/// # Errors
/// Returns [`CoreError::Io`] on creation, sync, or persist failure.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8], executable: bool) -> Result<(), CoreError> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| CoreError::io(parent, e))?;
    let mut tmp = NamedTempFile::new_in(parent).map_err(|e| CoreError::io(parent, e))?;
    tmp.write_all(bytes).map_err(|e| CoreError::io(target, e))?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        tmp.as_file()
            .set_permissions(perms)
            .map_err(|e| CoreError::io(target, e))?;
    }
    #[cfg(not(unix))]
    let _ = executable;
    tmp.as_file()
        .sync_all()
        .map_err(|e| CoreError::io(target, e))?;

    let mut attempt = 0usize;
    let mut current = tmp;
    loop {
        match current.persist(target) {
            Ok(_) => return Ok(()),
            Err(pe) => {
                attempt += 1;
                let code = pe.error.raw_os_error();
                let retryable = cfg!(windows) && matches!(code, Some(5 | 32));
                if !retryable || attempt >= PERSIST_MAX_ATTEMPTS {
                    return Err(CoreError::io(target, pe.error));
                }
                current = pe.file;
                std::thread::sleep(PERSIST_BACKOFF);
            }
        }
    }
}

/// Read `<config_dir>/lock.json`, returning an empty `LockFile` if missing.
///
/// # Errors
/// Returns config or JSON errors if the existing file is invalid.
pub fn read_lock(config_dir: &Path) -> Result<LockFile, CoreError> {
    let path = config_dir.join("lock.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(LockFile {
                schema_version: SCHEMA_VERSION,
                generated_at: None,
                active_profile: None,
                entries: std::collections::BTreeMap::new(),
            });
        }
        Err(e) => return Err(CoreError::io(&path, e)),
    };
    parse_versioned_json(&path, &text)
}

/// Write `<config_dir>/lock.json` atomically with a fresh timestamp.
///
/// # Errors
/// Returns serialization or I/O errors.
pub fn write_lock(config_dir: &Path, lock: &mut LockFile) -> Result<(), CoreError> {
    lock.schema_version = SCHEMA_VERSION;
    lock.generated_at = Some(time::now_rfc3339());
    let mut json = serde_json::to_string_pretty(lock)
        .map_err(|e| CoreError::invalid_config(config_dir.join("lock.json"), e.to_string()))?;
    json.push('\n');
    atomic_write_bytes(&config_dir.join("lock.json"), json.as_bytes(), false)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn exclusive_lock_times_out_when_already_held() {
        let dir = tempfile::tempdir().unwrap();
        let _held = StateLock::exclusive(dir.path()).unwrap();
        let err =
            StateLock::exclusive_with_timeout(dir.path(), Duration::from_millis(120)).unwrap_err();
        assert!(matches!(err, CoreError::LockTimeout { .. }));
        assert_eq!(err.exit_code(), 3);
    }

    #[test]
    fn atomic_write_persists_content() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("sub/file.md");
        atomic_write_bytes(&target, b"hello\n", false).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "hello\n");
    }
}
