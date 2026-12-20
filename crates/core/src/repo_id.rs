//! Canonical project paths and normalized Git remote fingerprints.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::env::PlaceholderProbe;
use crate::fsio::{self, NodeKind, ReadOutcome};
use crate::types::RepoFingerprint;

/// Location of a Git repository's metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitLocation {
    /// Working-tree root (directory containing `.git`).
    pub work_root: PathBuf,
    /// Per-worktree git dir.
    pub git_dir: PathBuf,
    /// Shared git dir (`commondir` for linked worktrees).
    pub common_dir: PathBuf,
}

/// Identity of a project directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct RepoIdentity {
    /// Canonical project path.
    pub canonical_path: PathBuf,
    /// Canonical repository root, when inside a Git repo.
    pub repo_root: Option<PathBuf>,
    /// Normalized remote fingerprint (`None` for local-only repos).
    pub fingerprint: Option<RepoFingerprint>,
    /// POSIX sub-path of the project inside the repo root.
    pub monorepo_subpath: Option<String>,
    /// Per-worktree git dir.
    #[serde(skip)]
    pub git_dir: Option<PathBuf>,
}

fn read_small(probe: &dyn PlaceholderProbe, path: &Path) -> Option<String> {
    match fsio::read_text(probe, path) {
        ReadOutcome::Text { text, .. } => Some(text),
        _ => None,
    }
}

/// Find the nearest enclosing Git repository, following `.git` files
/// (`gitdir: <path>`) and `commondir` for linked worktrees.
pub fn find_git(start: &Path, probe: &dyn PlaceholderProbe) -> Option<GitLocation> {
    for dir in start.ancestors() {
        let dot_git = dir.join(".git");
        match fsio::node_kind(&dot_git) {
            NodeKind::Dir | NodeKind::SymlinkToDir => {
                return Some(GitLocation {
                    work_root: dir.to_path_buf(),
                    git_dir: dot_git.clone(),
                    common_dir: dot_git,
                });
            }
            NodeKind::File | NodeKind::SymlinkToFile => {
                let text = read_small(probe, &dot_git)?;
                let target = text
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("gitdir:"))?
                    .trim();
                let git_dir = fsio::canonical_or_self(&dir.join(target));
                let common_dir = read_small(probe, &git_dir.join("commondir")).map_or_else(
                    || git_dir.clone(),
                    |c| fsio::canonical_or_self(&git_dir.join(c.trim())),
                );
                return Some(GitLocation {
                    work_root: dir.to_path_buf(),
                    git_dir,
                    common_dir,
                });
            }
            _ => {}
        }
    }
    None
}

/// Parse `[remote "<name>"] url = …` entries from a Git config file.
fn parse_remotes(config: &str) -> BTreeMap<String, String> {
    let mut remotes = BTreeMap::new();
    let mut current: Option<String> = None;
    for raw in config.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') {
            current = line
                .strip_prefix("[remote")
                .and_then(|rest| rest.trim().strip_suffix(']'))
                .and_then(|rest| {
                    let rest = rest.trim();
                    rest.strip_prefix('"')
                        .and_then(|r| r.strip_suffix('"'))
                        .or_else(|| rest.strip_prefix('.'))
                        .map(str::to_owned)
                });
            continue;
        }
        if let Some(name) = &current
            && let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case("url")
        {
            let value = value.trim().trim_matches('"').to_owned();
            remotes.entry(name.clone()).or_insert(value);
        }
    }
    remotes
}

/// Read the `origin` remote URL (fallback: lexicographically first remote).
pub fn read_remote_url(loc: &GitLocation, probe: &dyn PlaceholderProbe) -> Option<String> {
    let config = read_small(probe, &loc.common_dir.join("config"))?;
    let mut remotes = parse_remotes(&config);
    remotes
        .remove("origin")
        .or_else(|| remotes.into_values().next())
}

/// Normalize a Git remote URL into `host/org/repo` (lowercase). Local paths
/// and `file://` URLs return `None`.
pub fn normalize_remote_url(url: &str) -> Option<RepoFingerprint> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("file://") {
        return None;
    }
    let schemes = [
        "https://",
        "http://",
        "ssh://",
        "git+ssh://",
        "ssh+git://",
        "git://",
    ];
    let (authority, path) = if let Some(scheme) = schemes.iter().find(|s| lower.starts_with(**s)) {
        let rest = &url[scheme.len()..];
        let (auth, path) = rest.split_once('/').unwrap_or((rest, ""));
        (auth.to_owned(), path.to_owned())
    } else {
        // SCP-like syntax: [user@]host:path (a ':' before any '/').
        let colon = url.find(':')?;
        if url[..colon].contains('/') || colon < 2 {
            return None; // Local path or Windows drive letter.
        }
        (url[..colon].to_owned(), url[colon + 1..].to_owned())
    };
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority.as_str(), |(_, h)| h);
    let host = match host_port.rsplit_once(':') {
        Some((h, "22" | "80" | "443" | "")) => h.to_owned(),
        _ => host_port.to_owned(),
    };
    let mut path = path.trim_matches('/');
    if let Some(stripped) = path.strip_suffix(".git") {
        path = stripped.trim_end_matches('/');
    }
    if host.is_empty() || path.is_empty() {
        return None;
    }
    RepoFingerprint::try_from(format!("{host}/{path}").to_lowercase()).ok()
}

fn posix_relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(p) => Some(p.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Identify a project directory: canonical path, repo root, remote
/// fingerprint, and monorepo sub-path. `project` must exist.
pub fn identify(project: &Path, probe: &dyn PlaceholderProbe) -> RepoIdentity {
    let canonical_path = fsio::canonical_or_self(project);
    let Some(loc) = find_git(&canonical_path, probe) else {
        return RepoIdentity {
            canonical_path,
            repo_root: None,
            fingerprint: None,
            monorepo_subpath: None,
            git_dir: None,
        };
    };
    let repo_root = fsio::canonical_or_self(&loc.work_root);
    let fingerprint = read_remote_url(&loc, probe).and_then(|u| normalize_remote_url(&u));
    let monorepo_subpath = posix_relative(&repo_root, &canonical_path);
    RepoIdentity {
        canonical_path,
        repo_root: Some(repo_root),
        fingerprint,
        monorepo_subpath,
        git_dir: Some(loc.git_dir),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn fp(url: &str) -> Option<String> {
        normalize_remote_url(url).map(|f| f.as_str().to_owned())
    }

    #[test]
    fn normalizes_ssh_https_and_ports() {
        assert_eq!(
            fp("git@github.com:Org/Repo.git").as_deref(),
            Some("github.com/org/repo")
        );
        assert_eq!(
            fp("https://github.com/Org/Repo.git").as_deref(),
            Some("github.com/org/repo")
        );
        assert_eq!(
            fp("https://user:pw@GitHub.com:443/Org/Repo/").as_deref(),
            Some("github.com/org/repo")
        );
        assert_eq!(
            fp("ssh://git@gitlab.com:22/a/b/c.git").as_deref(),
            Some("gitlab.com/a/b/c")
        );
        assert_eq!(
            fp("git://example.org/x/y").as_deref(),
            Some("example.org/x/y")
        );
        assert_eq!(
            fp("https://h.example:8443/x/y.git").as_deref(),
            Some("h.example:8443/x/y")
        );
    }

    #[test]
    fn local_remotes_have_no_fingerprint() {
        assert_eq!(fp("/srv/git/repo.git"), None);
        assert_eq!(fp("../other"), None);
        assert_eq!(fp("file:///srv/git/repo.git"), None);
        assert_eq!(fp("C:\\repos\\x"), None);
        assert_eq!(fp(""), None);
    }

    #[test]
    fn parses_origin_and_falls_back_to_first_remote() {
        let cfg = "[core]\n\tbare = false\n[remote \"upstream\"]\n\turl = https://a.com/u/r\n[remote \"origin\"]\n\turl = git@b.com:o/r.git\n";
        let r = parse_remotes(cfg);
        assert_eq!(
            r.get("origin").map(String::as_str),
            Some("git@b.com:o/r.git")
        );
        let cfg2 = "[remote \"zeta\"]\nurl = https://z.com/a/b\n[remote \"alpha\"]\nurl = https://a.com/a/b\n";
        assert_eq!(
            parse_remotes(cfg2).into_values().next().as_deref(),
            Some("https://a.com/a/b")
        );
    }
}
