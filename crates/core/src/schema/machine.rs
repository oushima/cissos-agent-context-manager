//! `~/.config/cissos/machine.toml` schema (local only, never synced).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::types::{AgentId, ProfileId, RepoFingerprint};

/// Extra agent home (for example a WSL2 home seen from Windows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ExtraHome {
    /// Display label.
    pub label: String,
    /// Home directory path.
    pub home_dir: PathBuf,
    /// Agents present in that home.
    #[serde(default)]
    pub agents: Vec<AgentId>,
}

/// `[git]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct GitSettings {
    /// Commit automatically on save (M2).
    #[serde(default)]
    pub auto_commit_on_save: bool,
    /// Sign commits.
    #[serde(default)]
    pub gpg_sign: bool,
    /// Hard timeout for git subprocesses.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_timeout() -> u64 {
    15
}

impl Default for GitSettings {
    fn default() -> Self {
        Self {
            auto_commit_on_save: false,
            gpg_sign: false,
            timeout_secs: default_timeout(),
        }
    }
}

/// `[[projects]]` local project binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ProjectBinding {
    /// Canonical absolute repo path (primary key).
    pub canonical_path: PathBuf,
    /// Portable remote fingerprint.
    #[serde(default)]
    pub repo_fingerprint: Option<RepoFingerprint>,
    /// Monorepo sub-path (POSIX).
    #[serde(default)]
    pub monorepo_subpath: Option<String>,
    /// Profile override.
    #[serde(default)]
    pub profile_override: Option<ProfileId>,
}

/// `machine.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct MachineConfig {
    /// Must be `1`.
    pub schema_version: u32,
    /// Active profile.
    #[serde(default)]
    pub active_profile: Option<ProfileId>,
    /// Central store path (absolute or `~/`).
    #[serde(default)]
    pub store_path: Option<String>,
    /// Workspace roots (expanded at runtime).
    #[serde(default)]
    pub workspace_roots: Vec<String>,
    /// Extra agent homes.
    #[serde(default)]
    pub extra_homes: Vec<ExtraHome>,
    /// Git settings.
    #[serde(default)]
    pub git: GitSettings,
    /// Project bindings.
    #[serde(default)]
    pub projects: Vec<ProjectBinding>,
}
