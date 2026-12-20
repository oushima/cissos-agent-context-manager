//! Process environment snapshot, path expansion, and the cloud-placeholder
//! probe seam.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::error::CoreError;

/// Host operating system family (selects OS-specific adapter paths).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HostOs {
    /// macOS.
    MacOs,
    /// Linux (including WSL).
    Linux,
    /// Windows.
    Windows,
    /// Anything else.
    Other,
}

impl HostOs {
    /// The OS this binary was compiled for.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

/// Immutable snapshot of everything Cissos reads from the process
/// environment. Tests construct it explicitly so they never touch the real
/// home directory.
#[derive(Debug, Clone)]
pub struct Env {
    home: PathBuf,
    config_dir: PathBuf,
    system_root: Option<PathBuf>,
    vars: BTreeMap<String, String>,
    os: HostOs,
}

impl Env {
    /// Build an environment rooted at `home`, with the Cissos config dir at
    /// `config_dir`.
    pub fn new(home: impl Into<PathBuf>, config_dir: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            config_dir: config_dir.into(),
            system_root: None,
            vars: BTreeMap::new(),
            os: HostOs::current(),
        }
    }

    /// Snapshot the real process environment.
    ///
    /// Config dir: `$XDG_CONFIG_HOME/cissos` when set (absolute), otherwise
    /// `~/.config/cissos`. `CISSOS_SYSTEM_ROOT` re-roots absolute OS paths
    /// (managed policy files, system skill dirs) for sandboxed runs.
    ///
    /// # Errors
    /// Returns [`CoreError::NoHomeDir`] if the home directory is unknown.
    pub fn from_process() -> Result<Self, CoreError> {
        let home = cissos_platform::home_dir().ok_or(CoreError::NoHomeDir)?;
        let vars: BTreeMap<String, String> = std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect();
        let config_dir = match vars.get("XDG_CONFIG_HOME") {
            Some(xdg) if Path::new(xdg).is_absolute() => Path::new(xdg).join("cissos"),
            _ => home.join(".config").join("cissos"),
        };
        let system_root = vars
            .get("CISSOS_SYSTEM_ROOT")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        Ok(Self {
            home,
            config_dir,
            system_root,
            vars,
            os: HostOs::current(),
        })
    }

    /// Set an environment variable in this snapshot.
    #[must_use]
    pub fn with_var(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.vars.insert(key.into(), value.into());
        self
    }

    /// Re-root absolute OS paths under `root`.
    #[must_use]
    pub fn with_system_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.system_root = Some(root.into());
        self
    }

    /// Override the host OS (for adapter path selection).
    #[must_use]
    pub fn with_os(mut self, os: HostOs) -> Self {
        self.os = os;
        self
    }

    /// User home directory.
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Cissos config directory (`~/.config/cissos`).
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Host OS family.
    pub fn os(&self) -> HostOs {
        self.os
    }

    /// Non-empty environment variable value.
    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// Expand `~/x` against the user home; return absolute paths unchanged;
    /// resolve other relative paths against `base`.
    pub fn expand(&self, raw: &str, base: &Path) -> PathBuf {
        if raw == "~" {
            return self.home.clone();
        }
        if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
            return self.home.join(rest);
        }
        let path = Path::new(raw);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            base.join(path)
        }
    }

    /// Resolve an absolute OS path, re-rooted under `CISSOS_SYSTEM_ROOT`
    /// when configured.
    pub fn system_path(&self, raw: &str) -> PathBuf {
        let path = Path::new(raw);
        match &self.system_root {
            None => path.to_path_buf(),
            Some(root) => {
                let mut out = root.clone();
                for comp in path.components() {
                    if let Component::Normal(part) = comp {
                        out.push(part);
                    }
                }
                // Windows-style paths parsed on Unix arrive as one component.
                if out == *root && !raw.is_empty() {
                    let cleaned = raw
                        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
                        .trim_start_matches(':')
                        .replace('\\', "/");
                    for part in cleaned.split('/').filter(|p| !p.is_empty() && *p != "..") {
                        out.push(part);
                    }
                }
                out
            }
        }
    }

    /// Human display form: replaces the home prefix with `~`.
    pub fn display_path(&self, path: &Path) -> String {
        match path.strip_prefix(&self.home) {
            Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Ok(rest) => format!("~/{}", rest.to_string_lossy().replace('\\', "/")),
            Err(_) => path.to_string_lossy().into_owned(),
        }
    }
}

/// Non-hydrating cloud-placeholder probe. The engine calls this before every
/// file open; tests inject fakes to prove placeholder files are never read.
pub trait PlaceholderProbe: fmt::Debug + Send + Sync {
    /// `true` when reading `path` would trigger a cloud download.
    fn is_cloud_placeholder(&self, path: &Path) -> bool;
}

/// Default probe backed by `cissos-platform`.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsProbe;

impl PlaceholderProbe for OsProbe {
    fn is_cloud_placeholder(&self, path: &Path) -> bool {
        cissos_platform::is_cloud_placeholder(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_handles_tilde_relative_and_absolute() {
        let env = Env::new("/h", "/h/.config/cissos");
        assert_eq!(
            env.expand("~/.agents/skills", Path::new("/x")),
            PathBuf::from("/h/.agents/skills")
        );
        assert_eq!(
            env.expand("skills", Path::new("/h/.codex")),
            PathBuf::from("/h/.codex/skills")
        );
        assert_eq!(
            env.expand("/etc/codex", Path::new("/x")),
            PathBuf::from("/etc/codex")
        );
    }

    #[test]
    fn system_paths_are_rerooted() {
        let env = Env::new("/h", "/c").with_system_root("/sandbox");
        assert_eq!(
            env.system_path("/etc/claude-code/CLAUDE.md"),
            PathBuf::from("/sandbox/etc/claude-code/CLAUDE.md")
        );
        let plain = Env::new("/h", "/c");
        assert_eq!(plain.system_path("/etc/x"), PathBuf::from("/etc/x"));
    }

    #[test]
    fn display_path_uses_tilde() {
        let env = Env::new("/h", "/c");
        assert_eq!(
            env.display_path(Path::new("/h/.codex/AGENTS.md")),
            "~/.codex/AGENTS.md"
        );
        assert_eq!(env.display_path(Path::new("/other")), "/other");
    }
}
