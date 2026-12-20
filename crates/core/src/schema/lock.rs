//! `~/.config/cissos/lock.json` schema (local only, never synced).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::{AgentId, ProfileId, RenderKind, Sha256Hex};

/// One file inside a locked skill bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LockedFile {
    /// SHA-256 of the file (LF-normalized for `SKILL.md`, raw otherwise).
    pub sha256: Sha256Hex,
    /// POSIX executable bit.
    #[serde(default)]
    pub executable: bool,
}

/// One rendered target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LockEntry {
    /// Target agent.
    pub agent: AgentId,
    /// Target kind.
    pub kind: RenderKind,
    /// Central sources rendered into this target.
    #[serde(default)]
    pub source_ids: Vec<String>,
    /// Content hash (see the plan's §3.4 for each kind).
    pub content_sha256: Sha256Hex,
    /// Fence id for `fenced_block` targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fence_id: Option<String>,
    /// Per-file hashes for `skill_bundle` targets.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, LockedFile>,
}

/// `lock.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LockFile {
    /// Must be `1`.
    pub schema_version: u32,
    /// RFC 3339 generation timestamp.
    #[serde(default)]
    pub generated_at: Option<String>,
    /// Profile used for the last apply.
    #[serde(default)]
    pub active_profile: Option<ProfileId>,
    /// Entries keyed by canonical absolute target path.
    #[serde(default)]
    pub entries: BTreeMap<String, LockEntry>,
}
