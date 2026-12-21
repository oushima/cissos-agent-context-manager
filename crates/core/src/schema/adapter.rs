//! Adapter spec schema (`adapters/<agent>.toml`).

use serde::{Deserialize, Serialize};

use crate::types::AgentId;

/// Named config-reader primitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ConfigReader {
    /// No agent config is read.
    None,
    /// Read `$CODEX_HOME/config.toml` (`project_doc_max_bytes`,
    /// `project_doc_fallback_filenames`, `project_root_markers`).
    CodexToml,
    /// Read `$CLAUDE_CONFIG_DIR/settings.json` (`enabledPlugins`) and
    /// `$CLAUDE_CONFIG_DIR/plugins/installed_plugins.json` to discover
    /// user-scoped plugin skill directories.
    ClaudeJson,
}

/// Directory traversal primitive. Output is always ordered broadest →
/// narrowest (both agents concatenate in that order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Walk {
    /// Start at the project root and descend to `cwd`.
    RootToCwd,
    /// Start at `cwd` and ascend to the stop boundary.
    CwdToRoot,
}

/// Where the upward walk stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum StopAt {
    /// Nearest ancestor containing `.git` (or configured root markers).
    GitRoot,
    /// The user home directory (inclusive) or a mount boundary.
    HomeOrMount,
}

/// File-selection primitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Selection {
    /// Load every existing candidate.
    All,
    /// Load only the first existing candidate (global files).
    FirstMatch,
    /// Load only the first existing candidate per directory.
    FirstMatchPerDir,
}

/// How rule-file frontmatter maps onto load modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RuleFrontmatter {
    /// Frontmatter is not interpreted.
    None,
    /// Claude: `paths:` list ⇒ conditional glob, otherwise always-on.
    ClaudePaths,
    /// Antigravity: `trigger: always_on | glob | model_decision | manual`.
    AntigravityTrigger,
}

/// Include directive syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum IncludeSyntax {
    /// No include expansion.
    None,
    /// Claude `@path/to/file` imports.
    ClaudeAtInclude,
    /// Antigravity `@[label](path)` links.
    AntigravityAtLink,
}

/// What happens when an aggregate budget overflows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum OnOverflow {
    /// Load a byte prefix only.
    Truncate,
    /// Replace the entry with a pointer.
    DemoteToPointer,
    /// Only warn.
    WarnOnly,
}

/// Render strategy for the global target (used by M2 rendering).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RenderStrategy {
    /// Concatenate rules into one generated file.
    Compiled,
    /// Managed fenced block inside a user-owned file.
    FencedBlock,
    /// One file per rule in a directory.
    OneToOneDir,
}

/// Skill load mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SkillLoadMode {
    /// Only `SKILL.md` frontmatter is loaded at session start.
    MetadataOnly,
}

/// OS-specific absolute paths.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[non_exhaustive]
pub struct OsPaths {
    /// macOS paths.
    pub macos: Vec<String>,
    /// Linux paths.
    pub linux: Vec<String>,
    /// Windows paths.
    pub windows: Vec<String>,
}

/// `[rules]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct RulesSpec {
    /// Traversal primitive.
    pub walk: Walk,
    /// Walk boundary.
    pub stop_at: StopAt,
    /// Global files (relative to agent home, or `~/`).
    pub global_files: Vec<String>,
    /// Global selection (`all` | `first_match`).
    pub global_selection: Selection,
    /// Read-only OS managed-policy files.
    #[serde(default)]
    pub system_files: OsPaths,
    /// Per-directory project files.
    pub project_files: Vec<String>,
    /// Project selection (`all` | `first_match_per_dir`).
    pub project_selection: Selection,
    /// Files below `cwd` that load lazily.
    #[serde(default)]
    pub descendant_files: Vec<String>,
    /// Rule globs evaluated in every project-chain directory.
    #[serde(default)]
    pub project_rule_globs: Vec<String>,
    /// Rule globs relative to the agent home (or `~/`).
    #[serde(default)]
    pub global_rule_globs: Vec<String>,
    /// Frontmatter interpretation for glob-matched rule files.
    #[serde(default = "default_rule_frontmatter")]
    pub rule_frontmatter: RuleFrontmatter,
    /// Include syntax.
    pub include_syntax: IncludeSyntax,
    /// Maximum include hops.
    pub include_max_depth: u32,
    /// Skip files already loaded under the same canonical path.
    pub dedup_by_canonical_path: bool,
}

fn default_rule_frontmatter() -> RuleFrontmatter {
    RuleFrontmatter::None
}

/// `[skills]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct SkillsSpec {
    /// Global skill directories.
    pub global_dirs: Vec<String>,
    /// Skill directories evaluated in every project-chain directory.
    pub project_dirs: Vec<String>,
    /// Read-only OS skill directories.
    #[serde(default)]
    pub system_dirs: OsPaths,
    /// Manifest file name inside each skill directory.
    pub manifest_filename: String,
    /// Load mode.
    pub load_mode: SkillLoadMode,
}

/// `[limits]` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LimitsSpec {
    /// Per-file cap after include expansion (0 = unlimited).
    pub per_file_max_bytes: u64,
    /// Advisory per-file warning threshold (0 = none).
    #[serde(default)]
    pub per_file_warn_bytes: u64,
    /// Cumulative project-chain byte budget (0 = unlimited).
    pub project_total_max_bytes: u64,
    /// Global files do not consume the project budget.
    pub global_exempt_from_project_budget: bool,
    /// Aggregate always-on rule token budget (0 = unlimited).
    pub aggregate_rules_max_tokens: u64,
    /// Aggregate overflow behavior.
    pub on_overflow: OnOverflow,
}

/// `[render]` table (consumed by M2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct RenderSpec {
    /// Global target (relative to agent home).
    pub global_target: String,
    /// Global render strategy.
    pub global_strategy: RenderStrategy,
    /// Directory for 1:1 conditional rule files.
    #[serde(default)]
    pub conditional_rules_dir: String,
    /// Skill install directory.
    pub skill_install_dir: String,
}

/// A complete adapter spec.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct AdapterSpec {
    /// Must be `1`.
    pub schema_version: u32,
    /// Agent id.
    pub id: AgentId,
    /// Human name.
    pub display_name: String,
    /// Env var overriding the agent home.
    #[serde(default)]
    pub home_env: Option<String>,
    /// Agent home relative to `$HOME`.
    pub default_home_subdir: String,
    /// Config reader primitive.
    pub config_reader: ConfigReader,
    /// Rule discovery.
    pub rules: RulesSpec,
    /// Skill discovery.
    pub skills: SkillsSpec,
    /// Budgets.
    pub limits: LimitsSpec,
    /// Render targets.
    pub render: RenderSpec,
}

impl OsPaths {
    /// Paths for `os`.
    pub fn for_os(&self, os: crate::env::HostOs) -> &[String] {
        match os {
            crate::env::HostOs::MacOs => &self.macos,
            crate::env::HostOs::Linux => &self.linux,
            crate::env::HostOs::Windows => &self.windows,
            crate::env::HostOs::Other => &[],
        }
    }
}
