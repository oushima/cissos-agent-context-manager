//! Serializable report DTOs shared verbatim by the CLI (`--format json`),
//! the MCP server, and (later) the HTTP API.

use serde::Serialize;

use crate::types::{
    AgentId, EntryKind, LoadMode, Origin, Publisher, Scope, Severity, Sha256Hex, SyncState,
};

/// Current report schema version.
pub const REPORT_SCHEMA_VERSION: u32 = 1;

/// Skill metadata parsed from `SKILL.md` frontmatter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SkillMeta {
    /// Skill name (frontmatter `name`, else directory name).
    pub name: String,
    /// Frontmatter `description`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Claude `disable-model-invocation`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub disable_model_invocation: bool,
}

/// One effective context entry for one agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct ContextEntry {
    /// Discovered absolute path.
    pub path: String,
    /// Canonical path (omitted in compact output when equal to `path`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_path: Option<String>,
    /// Symlink target when `path` is a symlink.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symlink_target: Option<String>,
    /// Entry kind.
    pub kind: EntryKind,
    /// Scope.
    pub scope: Scope,
    /// Origin classification.
    pub origin: Origin,
    /// Verified on-disk publisher (`anthropic`, `openai`, `google`, `apple`, `plugin`, `third_party`, or `local`).
    #[serde(default, skip_serializing_if = "Publisher::is_local")]
    pub publisher: Publisher,
    /// Third-party plugin name or external source (for example `owner/repo`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher_name: Option<String>,
    /// Load mode.
    pub load_mode: LoadMode,
    /// Sync state vs `lock.json`.
    pub sync_state: SyncState,
    /// Exact on-disk bytes.
    pub bytes: u64,
    /// Bytes loaded into context for this entry.
    pub loaded_bytes: u64,
    /// Estimated tokens of the loaded content (never an exact count).
    pub est_tokens: u64,
    /// Why the entry has this state.
    pub reason: String,
    /// Conditional globs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub globs: Vec<String>,
    /// Including file for `include` entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub included_by: Option<String>,
    /// Include depth (0 for top-level files).
    #[serde(skip_serializing_if = "is_zero")]
    pub include_depth: u32,
    /// Skill metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<SkillMeta>,
    /// SHA-256 of the LF-normalized content (omitted in compact output).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_sha256: Option<Sha256Hex>,
    /// `true` when this entry is a 1:1 rule target in `lock.json` that supports pull-back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pullable: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes `&T`.
fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// Per-agent effective context.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AgentReport {
    /// Agent id.
    pub agent: AgentId,
    /// Human name.
    pub display_name: String,
    /// Resolved agent home.
    pub home: String,
    /// Bytes loaded at session start (always-on, truncated, metadata-only).
    pub total_bytes: u64,
    /// Estimated session-start tokens.
    pub total_est_tokens: u64,
    /// Project-chain byte budget, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_bytes: Option<u64>,
    /// Aggregate rule token budget, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_est_tokens: Option<u64>,
    /// Per-file byte cap, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_file_max_bytes: Option<u64>,
    /// Entries marked `truncated`.
    pub truncated_count: usize,
    /// Entries before projection.
    pub entry_count: usize,
    /// Entries dropped by `max_entries` / filters.
    #[serde(skip_serializing_if = "is_zero_usize")]
    pub entries_omitted: usize,
    /// Entries in load order.
    pub entries: Vec<ContextEntry>,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes `&T`.
fn is_zero_usize(v: &usize) -> bool {
    *v == 0
}

/// Project identity in reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct ProjectReport {
    /// Canonical project path.
    pub path: String,
    /// Canonical repo root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_root: Option<String>,
    /// Remote fingerprint (`null` for local-only repos).
    pub repo_fingerprint: Option<String>,
    /// Monorepo sub-path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monorepo_subpath: Option<String>,
}

/// Output of `inspect` / `inspect_context`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct InspectReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Project identity.
    pub project: ProjectReport,
    /// Per-agent results.
    pub agents: Vec<AgentReport>,
}

/// Projection applied identically by every front end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Projection {
    /// Keep entries whose origin is not `central_managed`.
    pub include_unmanaged: bool,
    /// Maximum entries per agent.
    pub max_entries: Option<usize>,
    /// Drop verbose fields (canonical paths equal to `path`, hashes).
    pub compact: bool,
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            include_unmanaged: true,
            max_entries: None,
            compact: false,
        }
    }
}

impl InspectReport {
    /// Apply a [`Projection`]. Totals always describe the full context.
    #[must_use]
    pub fn project(mut self, projection: &Projection) -> Self {
        for agent in &mut self.agents {
            let before = agent.entries.len();
            if !projection.include_unmanaged {
                agent.entries.retain(|e| e.origin == Origin::CentralManaged);
            }
            if let Some(max) = projection.max_entries {
                agent.entries.truncate(max);
            }
            agent.entries_omitted += before - agent.entries.len();
            if projection.compact {
                for e in &mut agent.entries {
                    if e.canonical_path.as_deref() == Some(e.path.as_str()) {
                        e.canonical_path = None;
                    }
                    e.content_sha256 = None;
                }
            }
        }
        self
    }
}

/// One `check` finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Finding {
    /// Stable finding code (for example `secret.github_token`).
    pub code: String,
    /// Severity.
    pub severity: Severity,
    /// Agent, when agent-specific.
    pub agent: Option<AgentId>,
    /// File path, when file-specific.
    pub path: Option<String>,
    /// 1-based line, when line-specific.
    pub line: Option<u32>,
    /// Human message (never contains secret values).
    pub message: String,
}

/// Finding counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct CheckSummary {
    /// Error-level findings.
    pub errors: usize,
    /// Warning-level findings.
    pub warnings: usize,
}

/// Output of `check` / `check_context`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct CheckReport {
    /// `true` when there are no errors (and, in strict mode, no warnings).
    pub ok: bool,
    /// Counts.
    pub summary: CheckSummary,
    /// Findings, sorted deterministically.
    pub findings: Vec<Finding>,
}

/// Budget arithmetic behind a truncation or demotion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct BudgetMath {
    /// Which limit applied (`project_total_max_bytes`, ...).
    pub limit_name: String,
    /// Limit value.
    pub limit: u64,
    /// Units: `bytes` or `est_tokens`.
    pub unit: String,
    /// Amount consumed before this entry.
    pub used_before: u64,
    /// This entry's full size.
    pub entry_size: u64,
    /// Amount of this entry that was loaded.
    pub loaded: u64,
}

/// One step in a precedence or search trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct TraceLine {
    /// Path examined.
    pub path: String,
    /// What happened (`loaded`, `shadowed`, `not_found`, ...).
    pub outcome: String,
    /// Detail.
    pub detail: String,
}

/// Output of `inspect --explain` / `explain_entry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct ExplainReport {
    /// Agent.
    pub agent: AgentId,
    /// Target as requested (absolute).
    pub target: String,
    /// `loaded`, `conditional`, `metadata_only`, `shadowed`, `truncated`,
    /// `demoted`, `cloud_placeholder`, or `not_discovered`.
    pub status: String,
    /// One-paragraph explanation.
    pub summary: String,
    /// The matching entry.
    pub entry: Option<ContextEntry>,
    /// Competing candidates in the same precedence group, in order.
    pub precedence: Vec<TraceLine>,
    /// Include chain from the top-level file down to the target.
    pub include_chain: Vec<String>,
    /// Budget arithmetic, when a budget affected the entry.
    pub budget: Option<BudgetMath>,
    /// Search locations examined (only when not discovered).
    pub search_locations: Vec<TraceLine>,
}

/// Active limits of one adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AdapterLimits {
    /// Per-file cap.
    pub per_file_max_bytes: u64,
    /// Advisory per-file threshold.
    pub per_file_warn_bytes: u64,
    /// Project-chain byte budget (after agent config overrides).
    pub project_total_max_bytes: u64,
    /// Where the project budget came from (`adapter` or a config file).
    pub project_total_source: String,
    /// Aggregate rule token budget.
    pub aggregate_rules_max_tokens: u64,
    /// Overflow behavior.
    pub on_overflow: String,
}

/// One adapter in `list_adapters`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AdapterSummary {
    /// Agent id.
    pub id: AgentId,
    /// Human name.
    pub display_name: String,
    /// `built-in`.
    pub source: String,
    /// Applied patch file names.
    pub patches: Vec<String>,
    /// Resolved agent home.
    pub home: String,
    /// Home override env var.
    pub home_env: Option<String>,
    /// Global rule files.
    pub global_files: Vec<String>,
    /// Project rule files.
    pub project_files: Vec<String>,
    /// Global skill dirs.
    pub global_skill_dirs: Vec<String>,
    /// Project skill dirs.
    pub project_skill_dirs: Vec<String>,
    /// Active limits.
    pub limits: AdapterLimits,
}

/// Output of `inspect --list-adapters` / `list_adapters`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct AdapterListReport {
    /// Report schema version.
    pub schema_version: u32,
    /// Adapters in built-in order.
    pub adapters: Vec<AdapterSummary>,
}
