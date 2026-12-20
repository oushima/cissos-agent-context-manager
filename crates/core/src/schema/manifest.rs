//! `store/manifest.toml` schema.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{AgentId, ProfileId};

/// Built-in default agent list.
pub fn default_agents() -> Vec<AgentId> {
    ["claude", "codex", "antigravity"]
        .into_iter()
        .map(AgentId::from_static)
        .collect()
}

fn default_profile_id() -> ProfileId {
    ProfileId::from_static("personal")
}

fn star() -> Vec<String> {
    vec!["*".to_owned()]
}

fn yes() -> bool {
    true
}

/// `[defaults]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ManifestDefaults {
    /// Agents targeted by `--agent all`.
    #[serde(default = "default_agents")]
    pub agents: Vec<AgentId>,
    /// Default profile.
    #[serde(default = "default_profile_id")]
    pub profile: ProfileId,
}

impl Default for ManifestDefaults {
    fn default() -> Self {
        Self {
            agents: default_agents(),
            profile: default_profile_id(),
        }
    }
}

/// `[profiles.<id>]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Profile {
    /// Included rule globs / ids.
    #[serde(default = "star")]
    pub include_rules: Vec<String>,
    /// Excluded rule globs / ids.
    #[serde(default)]
    pub exclude_rules: Vec<String>,
    /// Included skill globs / ids.
    #[serde(default = "star")]
    pub include_skills: Vec<String>,
    /// Excluded skill globs / ids.
    #[serde(default)]
    pub exclude_skills: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            include_rules: star(),
            exclude_rules: Vec::new(),
            include_skills: star(),
            exclude_skills: Vec::new(),
        }
    }
}

/// `[budgets]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Budgets {
    /// Advisory per-agent total `est_tokens` threshold.
    #[serde(default)]
    pub warn_total_est_tokens: Option<u64>,
    /// Fail `check` when any agent truncates context.
    #[serde(default = "yes")]
    pub fail_on_truncation: bool,
    /// Overrides every adapter's advisory per-file warning threshold.
    #[serde(default)]
    pub per_file_warn_bytes: Option<u64>,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            warn_total_est_tokens: None,
            fail_on_truncation: true,
            per_file_warn_bytes: None,
        }
    }
}

/// `[parity]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Parity {
    /// Run parity checks.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Missing global rules are errors (otherwise warnings).
    #[serde(default = "yes")]
    pub require_same_global_rules: bool,
    /// Rule ids (file stems) excluded from parity.
    #[serde(default)]
    pub ignore_rule_ids: Vec<String>,
}

impl Default for Parity {
    fn default() -> Self {
        Self {
            enabled: true,
            require_same_global_rules: true,
            ignore_rule_ids: Vec::new(),
        }
    }
}

/// `[secrets]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct SecretsConfig {
    /// Flag hardcoded home-directory paths.
    #[serde(default = "yes")]
    pub block_local_home_paths: bool,
    /// Regex allowlist for intentional matches.
    #[serde(default)]
    pub allow_patterns: Vec<String>,
}

impl Default for SecretsConfig {
    fn default() -> Self {
        Self {
            block_local_home_paths: true,
            allow_patterns: Vec::new(),
        }
    }
}

/// `store/manifest.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Manifest {
    /// Must be `1`.
    pub schema_version: u32,
    /// Defaults.
    #[serde(default)]
    pub defaults: ManifestDefaults,
    /// Profiles.
    #[serde(default)]
    pub profiles: BTreeMap<ProfileId, Profile>,
    /// Budgets.
    #[serde(default)]
    pub budgets: Budgets,
    /// Parity.
    #[serde(default)]
    pub parity: Parity,
    /// Secret / local-path scanning.
    #[serde(default)]
    pub secrets: SecretsConfig,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            schema_version: super::SCHEMA_VERSION,
            defaults: ManifestDefaults::default(),
            profiles: BTreeMap::new(),
            budgets: Budgets::default(),
            parity: Parity::default(),
            secrets: SecretsConfig::default(),
        }
    }
}
