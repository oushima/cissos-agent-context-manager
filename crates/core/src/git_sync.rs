//! Decoupled Git sync for the central store (§5.E).
//!
//! - Local Save and `apply` NEVER run network Git operations.
//! - Every `git` subprocess sets `GIT_TERMINAL_PROMPT=0`, a hard timeout
//!   (default 15s, kills child on timeout), and store-local config flags
//!   (`-c core.autocrlf=false -c core.eol=lf`, plus `-c commit.gpgsign=false`
//!   unless `machine.toml` sets `git.gpg_sign = true`).
//! - Pre-flight refuses to run if `.git/rebase-merge` or `.git/rebase-apply`
//!   exists.
//! - Pre-commit runs the secret/local-path gate over every staged file.
//! - On rebase conflict: `git rebase --abort`, create branch
//!   `conflict/<hostname>-<YYYYMMDDTHHMMSSZ>` preserving local commits, and
//!   return [`CoreError::GitConflict`] (exit code 3).

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::checks::SecretScanner;
use crate::error::CoreError;
use crate::schema::machine::GitSettings;
use crate::time;

/// Status of the central store Git repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SyncStatus {
    /// Whether the store path is a Git repository.
    pub is_repo: bool,
    /// Current branch name (if on a branch).
    pub branch: Option<String>,
    /// Whether a remote (`origin` or fallback) is configured.
    pub has_remote: bool,
    /// Remote name (`origin` or first remote).
    pub remote: Option<String>,
    /// Uncommitted changes in the store.
    pub dirty_count: usize,
    /// Local commits ahead of upstream.
    pub unpushed_count: usize,
    /// Commits behind upstream.
    pub behind_count: usize,
    /// True if a rebase is currently in progress.
    pub rebase_in_progress: bool,
    /// One-word label (`synced`, `unpushed`, `dirty`, `local`, `conflict`).
    pub label: String,
}

/// Outcome of a `sync` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SyncResult {
    /// Committed changes in this run.
    pub committed: bool,
    /// Pushed to remote.
    pub pushed: bool,
    /// Conflict branch created (if any).
    pub conflict_branch: Option<String>,
    /// Updated repository status.
    pub status: SyncStatus,
}

fn base_args(settings: &GitSettings) -> Vec<String> {
    let mut args = vec![
        "-c".to_owned(),
        "core.autocrlf=false".to_owned(),
        "-c".to_owned(),
        "core.eol=lf".to_owned(),
    ];
    if !settings.gpg_sign {
        args.push("-c".to_owned());
        args.push("commit.gpgsign=false".to_owned());
    }
    args
}

fn run_git(
    repo: &Path,
    settings: &GitSettings,
    args: &[&str],
) -> Result<(i32, String, String), CoreError> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .args(base_args(settings))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::Git(format!("failed to invoke git: {e}")))?;
    let timeout = Duration::from_secs(settings.timeout_secs.max(1));
    let deadline = Instant::now() + timeout;

    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CoreError::Git(format!(
                        "git {} timed out after {}s",
                        args.join(" "),
                        timeout.as_secs()
                    )));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(CoreError::Git(format!("git wait failed: {e}")));
            }
        }
    };

    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut stdout);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.read_to_string(&mut stderr);
    }
    let code = status.code().unwrap_or(-1);
    Ok((code, stdout, stderr))
}

fn rebase_in_progress(repo: &Path) -> bool {
    let git = repo.join(".git");
    git.join("rebase-merge").exists() || git.join("rebase-apply").exists()
}

fn sanitized_hostname() -> String {
    let raw = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .or_else(|_| {
            Command::new("hostname")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .ok_or(())
        })
        .unwrap_or_else(|()| "local".to_owned());
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "local".to_owned()
    } else {
        cleaned.chars().take(32).collect()
    }
}

/// Initialize a local Git repository inside `store_path` (if needed) and add
/// or update its `origin` remote URL. Never pushes or runs credential prompts.
///
/// # Errors
/// Returns [`CoreError::InvalidArgument`] for unsafe or malformed URLs and
/// [`CoreError::Git`] when git commands fail.
pub fn configure_remote(
    store_path: &Path,
    settings: &GitSettings,
    raw_url: &str,
) -> Result<SyncStatus, CoreError> {
    let url = raw_url.trim();
    if url.is_empty()
        || url.starts_with('-')
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(CoreError::InvalidArgument(
            "Enter a valid Git remote URL (for example https://github.com/you/cissos-store.git or git@github.com:you/cissos-store.git).".to_owned(),
        ));
    }
    let looks_valid = url.starts_with("https://")
        || url.starts_with("http://")
        || url.starts_with("ssh://")
        || url.starts_with("git://")
        || (url.contains('@') && url.contains(':'));
    if !looks_valid {
        return Err(CoreError::InvalidArgument(
            "Remote URL must start with https://, ssh://, git://, or use user@host:repo format."
                .to_owned(),
        ));
    }

    std::fs::create_dir_all(store_path)
        .map_err(|e| CoreError::Git(format!("could not create store directory: {e}")))?;
    if !store_path.join(".git").exists() {
        let (code, _, stderr) = run_git(store_path, settings, &["init"])?;
        if code != 0 {
            return Err(CoreError::Git(format!(
                "git init failed: {}",
                stderr.trim()
            )));
        }
    }

    let (has_origin, _, _) = run_git(store_path, settings, &["remote", "get-url", "origin"])?;
    let args = if has_origin == 0 {
        ["remote", "set-url", "origin", url]
    } else {
        ["remote", "add", "origin", url]
    };
    let (code, _, stderr) = run_git(store_path, settings, &args)?;
    if code != 0 {
        return Err(CoreError::Git(format!(
            "Could not set git remote: {}",
            stderr.trim()
        )));
    }

    Ok(status(store_path, settings))
}

/// Inspect the central store's Git status without touching the network.
pub fn status(store_path: &Path, settings: &GitSettings) -> SyncStatus {
    let is_repo = store_path.join(".git").exists();
    if !is_repo {
        return SyncStatus {
            is_repo: false,
            branch: None,
            has_remote: false,
            remote: None,
            dirty_count: 0,
            unpushed_count: 0,
            behind_count: 0,
            rebase_in_progress: false,
            label: "local".to_owned(),
        };
    }
    let rebasing = rebase_in_progress(store_path);
    let branch = run_git(store_path, settings, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .filter(|(c, _, _)| *c == 0)
        .map(|(_, o, _)| o.trim().to_owned())
        .filter(|b| !b.is_empty() && b != "HEAD");

    let remote = run_git(store_path, settings, &["remote"])
        .ok()
        .filter(|(c, _, _)| *c == 0)
        .and_then(|(_, o, _)| {
            let names: Vec<&str> = o.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
            if names.contains(&"origin") {
                Some("origin".to_owned())
            } else {
                names.first().map(|s| (*s).to_owned())
            }
        });

    let dirty_count = run_git(store_path, settings, &["status", "--porcelain"])
        .ok()
        .filter(|(c, _, _)| *c == 0)
        .map_or(0, |(_, o, _)| {
            o.lines().filter(|l| !l.trim().is_empty()).count()
        });

    let (unpushed_count, behind_count) = run_git(
        store_path,
        settings,
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
    )
    .ok()
    .filter(|(c, _, _)| *c == 0)
    .map_or((0, 0), |(_, o, _)| {
        let mut parts = o.split_whitespace();
        let ahead = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let behind = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        (ahead, behind)
    });

    let label = if rebasing {
        "conflict".to_owned()
    } else if remote.is_none() {
        "local".to_owned()
    } else if unpushed_count > 0 {
        format!("{unpushed_count} unpushed")
    } else if dirty_count > 0 {
        "dirty".to_owned()
    } else {
        "synced".to_owned()
    };

    SyncStatus {
        is_repo: true,
        branch,
        has_remote: remote.is_some(),
        remote,
        dirty_count,
        unpushed_count,
        behind_count,
        rebase_in_progress: rebasing,
        label,
    }
}

/// Scan every text file inside the store with `scanner` before committing.
fn secret_gate(store_path: &Path, scanner: &SecretScanner) -> Result<(), CoreError> {
    let mut findings = 0usize;
    let walker = ignore::WalkBuilder::new(store_path)
        .standard_filters(false)
        .hidden(false)
        .follow_links(false)
        .filter_entry(|e| !(e.depth() > 0 && e.file_name() == ".git"))
        .build();
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        findings += scanner.scan(&text).len();
    }
    if findings > 0 {
        return Err(CoreError::SecretGate { count: findings });
    }
    Ok(())
}

/// Run decoupled Git sync: pre-flight rebase check → secret gate → commit
/// staged store changes → `git fetch` → `git pull --rebase` → optional push.
///
/// On rebase conflict, aborts the rebase and creates
/// `conflict/<hostname>-<YYYYMMDDTHHMMSSZ>` preserving local commits.
///
/// # Errors
/// Returns [`CoreError::SecretGate`], [`CoreError::GitConflict`], or
/// [`CoreError::Git`] (all exit code 3).
pub fn sync(
    store_path: &Path,
    settings: &GitSettings,
    scanner: &SecretScanner,
    no_push: bool,
    message: Option<&str>,
) -> Result<SyncResult, CoreError> {
    if !store_path.join(".git").exists() {
        return Err(CoreError::Git(format!(
            "central store {} is not a git repository (run `git init` there first)",
            store_path.display()
        )));
    }
    if rebase_in_progress(store_path) {
        return Err(CoreError::Git(
            "a git rebase is already in progress in the central store; resolve or abort it first"
                .to_owned(),
        ));
    }

    // Secret/local-path gate runs before staging or committing anything.
    secret_gate(store_path, scanner)?;

    let mut committed = false;
    let pre = status(store_path, settings);
    if pre.dirty_count > 0 {
        let (c, _, err) = run_git(store_path, settings, &["add", "-A"])?;
        if c != 0 {
            return Err(CoreError::Git(format!("git add failed: {}", err.trim())));
        }
        let msg = message
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map_or_else(
                || format!("cissos sync {}", time::now_rfc3339()),
                str::to_owned,
            );
        let (c, _, err) = run_git(store_path, settings, &["commit", "-m", &msg])?;
        if c != 0 {
            return Err(CoreError::Git(format!("git commit failed: {}", err.trim())));
        }
        committed = true;
    }

    let mut pushed = false;
    let cur = status(store_path, settings);
    if let (Some(remote), Some(branch)) = (cur.remote.as_deref(), cur.branch.as_deref()) {
        let (c, _, err) = run_git(store_path, settings, &["fetch", remote])?;
        if c != 0 {
            return Err(CoreError::Git(format!("git fetch failed: {}", err.trim())));
        }
        // Only rebase if the remote tracking branch exists.
        let remote_ref = format!("refs/remotes/{remote}/{branch}");
        let has_remote_branch = run_git(
            store_path,
            settings,
            &["show-ref", "--verify", "--quiet", &remote_ref],
        )
        .is_ok_and(|(code, _, _)| code == 0);

        if has_remote_branch {
            let (c, _, err) = run_git(store_path, settings, &["pull", "--rebase", remote, branch])?;
            if c != 0 {
                // Conflict fallback: abort cleanly and preserve local commits on a branch.
                let _ = run_git(store_path, settings, &["rebase", "--abort"]);
                let host = sanitized_hostname();
                let ts = time::now_compact_utc();
                let conflict_branch = format!("conflict/{host}-{ts}");
                let (bc, _, berr) =
                    run_git(store_path, settings, &["branch", &conflict_branch, "HEAD"])?;
                if bc != 0 {
                    return Err(CoreError::Git(format!(
                        "rebase failed ({}) and conflict branch creation failed ({})",
                        err.trim(),
                        berr.trim()
                    )));
                }
                return Err(CoreError::GitConflict {
                    branch: conflict_branch,
                });
            }
        }
        if !no_push {
            let (c, _, err) = run_git(store_path, settings, &["push", "-u", remote, branch])?;
            if c != 0 {
                return Err(CoreError::Git(format!("git push failed: {}", err.trim())));
            }
            pushed = true;
        }
    }

    Ok(SyncResult {
        committed,
        pushed,
        conflict_branch: None,
        status: status(store_path, settings),
    })
}
