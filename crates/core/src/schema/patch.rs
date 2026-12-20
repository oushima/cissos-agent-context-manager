//! Additive adapter patches (`~/.config/cissos/adapters.d/*.patch.toml`).
//!
//! Patches may only append to path lists or override numeric limits; any
//! other key (including a full adapter body) is rejected.

use serde::{Deserialize, Serialize};

use crate::types::AgentId;

/// An additive adapter patch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct AdapterPatch {
    /// Must be `1`.
    pub schema_version: u32,
    /// Agent the patch applies to.
    pub target_agent: AgentId,
    /// Appended to `rules.global_files`.
    #[serde(default)]
    pub add_global_files: Vec<String>,
    /// Appended to `rules.project_files`.
    #[serde(default)]
    pub add_project_files: Vec<String>,
    /// Appended to `skills.global_dirs`.
    #[serde(default)]
    pub add_global_skill_dirs: Vec<String>,
    /// Appended to `skills.project_dirs`.
    #[serde(default)]
    pub add_project_skill_dirs: Vec<String>,
    /// Overrides `limits.per_file_max_bytes`.
    #[serde(default)]
    pub per_file_max_bytes: Option<u64>,
    /// Overrides `limits.project_total_max_bytes`.
    #[serde(default)]
    pub project_total_max_bytes: Option<u64>,
}
