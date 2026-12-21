//! # cissos-mcp
//!
//! Full-parity stdio MCP server for Cissos. Every tool calls the same
//! `cissos-core` functions and serializes the same DTOs as `cissos-server` and
//! `cissos <command> --format json` so GUI and MCP capabilities never drift.
//!
//! Invariants:
//! - Strict 1:1 GUI ↔ MCP parity across reads, editing, 30-day history,
//!   profiles, adoption, planning, applying, pulling, and Git sync.
//! - Stateless: configuration is re-read from disk on every call.
//! - Project/context-file tools require explicit absolute paths.
//! - Accurate MCP annotations (`read_only_hint`, `destructive_hint`,
//!   `idempotent_hint`, `open_world_hint`) on every tool.
//! - Nothing but JSON-RPC frames is written to stdout.
//!
//! Follows the Microsoft Rust Guidelines throughout (`unsafe_code = "forbid"`,
//! `clippy::all = "deny"`, `clippy::pedantic = "warn"`, no `unwrap`/`expect`/`panic`
//! in library code, typed errors, documented `# Errors`).

use cissos_core::{
    AgentId, AgentSelection, ApplyOptions, CheckRequest, CoreError, DeleteEntryTarget, Env,
    ErrorKind, ExplainRequest, InspectRequest, ProfileId, ProjectPath, Publisher, Session,
};
use pulldown_cmark::{Options as MdOptions, Parser as MdParser, html as md_html};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData as McpError, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Default `max_entries` for `inspect_context`.
pub const DEFAULT_MAX_ENTRIES: u32 = 50;
/// Upper bound for `max_entries` (larger values are clamped).
pub const MAX_MAX_ENTRIES: u32 = 200;

/// Agent selector accepted by project and sync tools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AgentParam {
    /// Claude Code.
    Claude,
    /// OpenAI Codex.
    Codex,
    /// Gemini Antigravity.
    Antigravity,
    /// Every default agent.
    #[default]
    All,
}

impl AgentParam {
    fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::All => "all",
        }
    }
}

/// A single agent (no `all`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SingleAgentParam {
    /// Claude Code.
    Claude,
    /// OpenAI Codex.
    Codex,
    /// Gemini Antigravity.
    Antigravity,
}

impl SingleAgentParam {
    fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_max_entries() -> u32 {
    DEFAULT_MAX_ENTRIES
}

/// `list_projects` input.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListProjectsParams {
    /// Optional fallback absolute project path to prepend if not already listed.
    #[serde(default)]
    pub fallback_project: Option<String>,
}

/// `create_profile` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateProfileParams {
    /// Profile identifier (lowercased and validated against Cissos rules).
    pub name: String,
}

/// `inspect_context` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InspectContextParams {
    /// Absolute path of the project directory to inspect.
    pub project_path: String,
    /// Agent to inspect (default `all`).
    #[serde(default)]
    pub agent: AgentParam,
    /// Include entries not managed by Cissos (default `true`).
    #[serde(default = "default_true")]
    pub include_unmanaged: bool,
    /// Maximum entries per agent (default 50, max 200).
    #[serde(default = "default_max_entries")]
    pub max_entries: u32,
}

/// `check_context` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CheckContextParams {
    /// Absolute path of the project directory to check.
    pub project_path: String,
    /// Agent to check (default `all`).
    #[serde(default)]
    pub agent: AgentParam,
}

/// `explain_entry` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExplainEntryParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// Agent whose view to explain.
    pub agent: SingleAgentParam,
    /// File to explain (absolute, or relative to `project_path`).
    pub target_path: String,
}

/// `diff_entry` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DiffEntryParams {
    /// Path of the target file to diff against the central store.
    pub target: String,
}

/// `read_store_file` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadStoreFileParams {
    /// Relative path inside the central store (for example `rules/default.md`).
    pub path: String,
}

/// `write_store_file` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteStoreFileParams {
    /// Relative path inside the central store (for example `rules/default.md`).
    pub path: String,
    /// Markdown file contents to write atomically.
    pub content: String,
}

/// `read_context_file` and `list_context_history` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContextFileParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// Absolute path of the discovered context file.
    pub path: String,
}

/// `write_context_file` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct WriteContextFileParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// Absolute path of the discovered context file.
    pub path: String,
    /// New file contents to save (creates a 30-day local snapshot).
    pub content: String,
}

/// `read_context_snapshot` and `restore_context_snapshot` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContextSnapshotParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// Absolute path of the discovered context file.
    pub path: String,
    /// Snapshot identifier returned by `list_context_history`.
    pub id: String,
}

/// One context entry deletion target for `delete_context_entries`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteContextEntryTargetParam {
    /// Absolute path of the discovered context file (or skill `SKILL.md`).
    pub path: String,
    /// Optional providers to remove the entry from. When empty, targets every provider loading this entry.
    #[serde(default)]
    pub agents: Vec<SingleAgentParam>,
}

/// `delete_context_entries` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteContextEntriesParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// One or more context entries to preview or delete.
    pub targets: Vec<DeleteContextEntryTargetParam>,
    /// When `true` (default), returns a preview without modifying disk.
    #[serde(default = "default_true")]
    pub dry_run: bool,
    /// Allow deleting a single shared path that is also loaded by unselected providers.
    #[serde(default)]
    pub allow_shared: bool,
}

/// Publisher value accepted by `set_entry_source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PublisherParam {
    /// Official Anthropic plugin.
    Anthropic,
    /// Official OpenAI built-in.
    Openai,
    /// Official Google built-in.
    Google,
    /// Official Apple guidance.
    Apple,
    /// Third-party plugin.
    Plugin,
    /// Third-party / community skill or rule (with `name`, e.g. `owner/repo`).
    ThirdParty,
    /// Created by the user.
    Custom,
    /// Clear override and return to automatic detection.
    Local,
}

impl PublisherParam {
    fn into_core(self) -> Option<Publisher> {
        match self {
            Self::Anthropic => Some(Publisher::Anthropic),
            Self::Openai => Some(Publisher::Openai),
            Self::Google => Some(Publisher::Google),
            Self::Apple => Some(Publisher::Apple),
            Self::Plugin => Some(Publisher::Plugin),
            Self::ThirdParty => Some(Publisher::ThirdParty),
            Self::Custom => Some(Publisher::Custom),
            Self::Local => None,
        }
    }
}

/// `set_entry_source` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetEntrySourceParams {
    /// Absolute path of the project directory.
    pub project_path: String,
    /// Absolute path of the discovered context file (or skill `SKILL.md`).
    pub path: String,
    /// Source category to assign. Omit or pass `local` to clear the override and fall back to auto-detection.
    #[serde(default)]
    pub publisher: Option<PublisherParam>,
    /// Optional developer, plugin, or `owner/repo` label (used for `third_party` and `plugin`).
    #[serde(default)]
    pub name: Option<String>,
}

/// `read_backup_file` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReadBackupFileParams {
    /// Backup set folder ID under `~/.config/cissos/backups/`.
    pub id: String,
    /// Relative POSIX file path inside that backup set.
    pub path: String,
}

/// `delete_backups` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteBackupsParams {
    /// Backup set IDs to delete (required when `delete_all` is `false`).
    #[serde(default)]
    pub ids: Vec<String>,
    /// When `true`, delete every backup set inside `~/.config/cissos/backups/`.
    #[serde(default)]
    pub delete_all: bool,
}

/// `preview_markdown` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PreviewMarkdownParams {
    /// Markdown source to render into XSS-safe HTML.
    pub markdown: String,
}

/// `adopt_rules` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AdoptRulesParams {
    /// Agent scope to scan (default `all`).
    #[serde(default)]
    pub agent: AgentParam,
    /// When `false` (default), returns a dry-run preview without modifying disk.
    #[serde(default)]
    pub apply: bool,
}

/// `plan_changes` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PlanChangesParams {
    /// Agent scope to plan (default `all`).
    #[serde(default)]
    pub agent: AgentParam,
    /// Optional profile name override.
    #[serde(default)]
    pub profile: Option<String>,
}

/// `apply_changes` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApplyChangesParams {
    /// Agent scope to apply (default `all`).
    #[serde(default)]
    pub agent: AgentParam,
    /// Optional profile name override.
    #[serde(default)]
    pub profile: Option<String>,
    /// Override drift protection checks when `true`.
    #[serde(default)]
    pub force: bool,
}

/// `pull_entry` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PullEntryParams {
    /// Target path whose local changes should be pulled into the central store.
    pub target: String,
}

/// `configure_sync_remote` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ConfigureSyncRemoteParams {
    /// Git remote URL controlled by the user.
    pub url: String,
}

/// `sync_store` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SyncStoreParams {
    /// Commit locally without pushing when `true`.
    #[serde(default)]
    pub no_push: bool,
    /// Optional commit message.
    #[serde(default)]
    pub message: Option<String>,
}

/// Sanitize Markdown into XSS-safe HTML (`pulldown-cmark` → `ammonia::clean`),
/// matching `cissos-server::render_safe_markdown` exactly.
pub fn render_safe_markdown(markdown: &str) -> String {
    let mut opts = MdOptions::empty();
    opts.insert(MdOptions::ENABLE_TABLES);
    opts.insert(MdOptions::ENABLE_STRIKETHROUGH);
    opts.insert(MdOptions::ENABLE_TASKLISTS);
    let parser = MdParser::new_ext(markdown, opts);
    let mut raw_html = String::new();
    md_html::push_html(&mut raw_html, parser);
    ammonia::clean(&raw_html)
}

/// Synchronous tool bodies: thin adapters from MCP params to `cissos-core`.
/// No business logic lives here.
pub mod tools {
    use super::{
        AdoptRulesParams, AgentId, AgentSelection, ApplyChangesParams, ApplyOptions,
        CheckContextParams, CheckRequest, ConfigureSyncRemoteParams, ContextFileParams,
        ContextSnapshotParams, CoreError, CreateProfileParams, DeleteBackupsParams,
        DeleteContextEntriesParams, DeleteEntryTarget, DiffEntryParams, Env, ExplainEntryParams,
        ExplainRequest, InspectContextParams, InspectRequest, ListProjectsParams, MAX_MAX_ENTRIES,
        Path, PathBuf, PlanChangesParams, PreviewMarkdownParams, ProfileId, ProjectPath,
        PullEntryParams, ReadBackupFileParams, ReadStoreFileParams, Session, SetEntrySourceParams,
        SingleAgentParam, SyncStoreParams, WriteContextFileParams, WriteStoreFileParams,
        render_safe_markdown,
    };

    fn session() -> Result<Session, CoreError> {
        Session::load(Env::from_process()?)
    }

    fn to_json<T: serde::Serialize>(value: &T) -> Result<String, CoreError> {
        serde_json::to_string(value).map_err(|e| CoreError::InvalidArgument(e.to_string()))
    }

    fn parse_absolute_file(raw: &str) -> Result<PathBuf, CoreError> {
        let trimmed = raw.trim();
        let target = PathBuf::from(trimmed);
        if trimmed.is_empty() || !target.is_absolute() {
            return Err(CoreError::InvalidArgument("path must be absolute".into()));
        }
        Ok(target)
    }

    fn parse_optional_profile(raw: Option<&str>) -> Result<Option<ProfileId>, CoreError> {
        raw.filter(|s| !s.trim().is_empty())
            .map(str::parse::<ProfileId>)
            .transpose()
    }

    /// `list_projects`.
    ///
    /// # Errors
    /// Invalid fallback path, malformed configuration, or serialization error.
    pub fn list_projects(p: &ListProjectsParams) -> Result<String, CoreError> {
        let fallback = match p.fallback_project.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(parse_absolute_file(raw)?),
            _ => None,
        };
        let s = session()?;
        let projects = s.list_projects_with_fallback(fallback.as_deref());
        let store_files = s.list_store_files();
        let active_profile = s.active_profile(None).to_string();
        let profiles: Vec<String> = s
            .list_profiles()
            .into_iter()
            .map(|prof| prof.to_string())
            .collect();
        to_json(&serde_json::json!({
            "projects": projects,
            "store_files": store_files,
            "active_profile": active_profile,
            "profiles": profiles,
        }))
    }

    /// `list_adapters`.
    ///
    /// # Errors
    /// Malformed configuration.
    pub fn list_adapters() -> Result<String, CoreError> {
        to_json(&session()?.list_adapters())
    }

    /// `list_profiles`.
    ///
    /// # Errors
    /// Returns config load or serialization errors.
    pub fn list_profiles() -> Result<String, CoreError> {
        let s = session()?;
        let active_profile = s.active_profile(None).to_string();
        let profiles: Vec<String> = s
            .list_profiles()
            .into_iter()
            .map(|p| p.to_string())
            .collect();
        to_json(&serde_json::json!({
            "active_profile": active_profile,
            "profiles": profiles,
        }))
    }

    /// `create_profile`.
    ///
    /// # Errors
    /// Invalid profile name, I/O failure, or malformed configuration.
    pub fn create_profile(p: &CreateProfileParams) -> Result<String, CoreError> {
        let id: ProfileId = p.name.trim().to_ascii_lowercase().parse()?;
        let s = session()?;
        let profiles: Vec<String> = s
            .create_profile(&id)?
            .into_iter()
            .map(|prof| prof.to_string())
            .collect();
        to_json(&serde_json::json!({
            "active_profile": id.to_string(),
            "profiles": profiles,
        }))
    }

    /// `inspect_context`.
    ///
    /// # Errors
    /// Invalid paths, unknown agents, or malformed configuration.
    pub fn inspect_context(p: &InspectContextParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let agents: AgentSelection = p.agent.as_str().parse()?;
        let max = usize::try_from(p.max_entries.min(MAX_MAX_ENTRIES)).unwrap_or(usize::MAX);
        let req = InspectRequest::new(project)
            .agents(agents)
            .include_unmanaged(p.include_unmanaged)
            .max_entries(Some(max))
            .compact(true);
        to_json(&session()?.inspect(&req)?)
    }

    /// `check_context`.
    ///
    /// # Errors
    /// Invalid paths, unknown agents, or malformed configuration.
    pub fn check_context(p: &CheckContextParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let agents: AgentSelection = p.agent.as_str().parse()?;
        to_json(&session()?.check(&CheckRequest::new(project).agents(agents))?)
    }

    /// `explain_entry`.
    ///
    /// # Errors
    /// Invalid paths, unknown agents, or malformed configuration.
    pub fn explain_entry(p: &ExplainEntryParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        if p.target_path.trim().is_empty() {
            return Err(CoreError::InvalidArgument("target_path is required".into()));
        }
        let agent = p.agent.as_str().parse()?;
        let req = ExplainRequest::new(project, agent, p.target_path.trim());
        to_json(&session()?.explain(&req)?)
    }

    /// `diff_entry`.
    ///
    /// # Errors
    /// Invalid target path, I/O error, or malformed configuration.
    pub fn diff_entry(p: &DiffEntryParams) -> Result<String, CoreError> {
        if p.target.trim().is_empty() {
            return Err(CoreError::InvalidArgument("target is required".into()));
        }
        to_json(&session()?.diff(Path::new(p.target.trim()), None)?)
    }

    /// `read_store_file`.
    ///
    /// # Errors
    /// Missing file, unsafe path, or malformed configuration.
    pub fn read_store_file(p: &ReadStoreFileParams) -> Result<String, CoreError> {
        let content = session()?.read_store_file(&p.path)?;
        to_json(&serde_json::json!({
            "path": p.path,
            "content": content,
        }))
    }

    /// `write_store_file`.
    ///
    /// # Errors
    /// Unsafe path, I/O error, or malformed configuration.
    pub fn write_store_file(p: &WriteStoreFileParams) -> Result<String, CoreError> {
        let path = session()?.write_store_file(&p.path, &p.content)?;
        to_json(&serde_json::json!({ "path": path }))
    }

    /// `read_context_file`.
    ///
    /// # Errors
    /// Non-absolute path, outside allowed context roots, missing file, or config error.
    pub fn read_context_file(p: &ContextFileParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let (path, content, writable) = session()?.read_context_file(&project, &target)?;
        let html = render_safe_markdown(&content);
        to_json(&serde_json::json!({
            "path": path,
            "content": content,
            "html": html,
            "writable": writable,
        }))
    }

    /// `write_context_file`.
    ///
    /// # Errors
    /// Non-absolute path, read-only target, outside allowed roots, or I/O error.
    pub fn write_context_file(p: &WriteContextFileParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let saved = session()?.write_context_file(&project, &target, &p.content)?;
        let html = render_safe_markdown(&p.content);
        to_json(&serde_json::json!({ "path": saved, "html": html }))
    }

    /// `list_context_history`.
    ///
    /// # Errors
    /// Non-absolute path, outside allowed roots, or I/O error.
    pub fn list_context_history(p: &ContextFileParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let snapshots = session()?.list_context_history(&project, &target)?;
        to_json(&serde_json::json!({ "snapshots": snapshots }))
    }

    /// `read_context_snapshot`.
    ///
    /// # Errors
    /// Non-absolute path, unknown snapshot ID, or I/O error.
    pub fn read_context_snapshot(p: &ContextSnapshotParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let content = session()?.read_context_snapshot(&project, &target, &p.id)?;
        let html = render_safe_markdown(&content);
        to_json(&serde_json::json!({ "id": p.id, "content": content, "html": html }))
    }

    /// `restore_context_snapshot`.
    ///
    /// # Errors
    /// Non-absolute path, unknown snapshot ID, read-only target, or I/O error.
    pub fn restore_context_snapshot(p: &ContextSnapshotParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let (path, content) = session()?.restore_context_snapshot(&project, &target, &p.id)?;
        let html = render_safe_markdown(&content);
        to_json(&serde_json::json!({ "path": path, "content": content, "html": html }))
    }

    /// `delete_context_entries`.
    ///
    /// # Errors
    /// Invalid project path, empty targets, inspection error, backup error, or lock contention.
    pub fn delete_context_entries(p: &DeleteContextEntriesParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        if p.targets.is_empty() {
            return Err(CoreError::InvalidArgument(
                "targets must not be empty".into(),
            ));
        }
        let targets: Result<Vec<DeleteEntryTarget>, CoreError> = p
            .targets
            .iter()
            .map(|t| {
                let agents: Result<Vec<AgentId>, CoreError> = t
                    .agents
                    .iter()
                    .map(|a: &SingleAgentParam| a.as_str().parse::<AgentId>())
                    .collect();
                Ok(DeleteEntryTarget {
                    path: t.path.clone(),
                    agents: agents?,
                })
            })
            .collect();
        let report =
            session()?.delete_context_entries(&project, &targets?, p.dry_run, p.allow_shared)?;
        to_json(&report)
    }

    /// `set_entry_source`.
    ///
    /// # Errors
    /// Invalid project/file path, non-allowlisted entry, or lock/I/O error.
    pub fn set_entry_source(p: &SetEntrySourceParams) -> Result<String, CoreError> {
        let project = ProjectPath::from_untrusted_absolute(&p.project_path)?;
        let target = parse_absolute_file(&p.path)?;
        let publisher = p.publisher.and_then(super::PublisherParam::into_core);
        let report =
            session()?.set_entry_source(&project, &target, publisher, p.name.as_deref())?;
        to_json(&report)
    }

    /// `list_backups`.
    ///
    /// # Errors
    /// I/O error reading `<config_dir>/backups`.
    pub fn list_backups() -> Result<String, CoreError> {
        to_json(&session()?.list_backups()?)
    }

    /// `read_backup_file`.
    ///
    /// # Errors
    /// Invalid backup ID, path traversal, symlink, missing file, or file too large.
    pub fn read_backup_file(p: &ReadBackupFileParams) -> Result<String, CoreError> {
        let content = session()?.read_backup_file(&p.id, &p.path)?;
        let html = render_safe_markdown(&content);
        to_json(&serde_json::json!({
            "id": p.id,
            "path": p.path,
            "content": content,
            "html": html,
        }))
    }

    /// `delete_backups`.
    ///
    /// # Errors
    /// Empty selection when `delete_all` is `false`, invalid ID, symlink, or lock/I/O error.
    pub fn delete_backups(p: &DeleteBackupsParams) -> Result<String, CoreError> {
        to_json(&session()?.delete_backups(&p.ids, p.delete_all)?)
    }

    /// `preview_markdown`.
    ///
    /// # Errors
    /// Serialization error.
    pub fn preview_markdown(p: &PreviewMarkdownParams) -> Result<String, CoreError> {
        to_json(&serde_json::json!({ "html": render_safe_markdown(&p.markdown) }))
    }

    /// `adopt_rules`.
    ///
    /// # Errors
    /// Invalid agent, I/O error, or malformed configuration.
    pub fn adopt_rules(p: &AdoptRulesParams) -> Result<String, CoreError> {
        let sel: AgentSelection = p.agent.as_str().parse()?;
        to_json(&session()?.adopt(&sel, None, p.apply)?)
    }

    /// `plan_changes`.
    ///
    /// # Errors
    /// Invalid agent or profile, or malformed configuration.
    pub fn plan_changes(p: &PlanChangesParams) -> Result<String, CoreError> {
        let agents: AgentSelection = p.agent.as_str().parse()?;
        let profile = parse_optional_profile(p.profile.as_deref())?;
        to_json(&session()?.plan(profile.as_ref(), &agents, ApplyOptions::default())?)
    }

    /// `apply_changes`.
    ///
    /// # Errors
    /// Invalid agent or profile, drift conflict without `force`, or I/O error.
    pub fn apply_changes(p: &ApplyChangesParams) -> Result<String, CoreError> {
        let agents: AgentSelection = p.agent.as_str().parse()?;
        let profile = parse_optional_profile(p.profile.as_deref())?;
        to_json(&session()?.apply(
            profile.as_ref(),
            &agents,
            ApplyOptions {
                force: p.force,
                allow_symlink: false,
            },
        )?)
    }

    /// `pull_entry`.
    ///
    /// # Errors
    /// Missing target path, I/O error, or malformed configuration.
    pub fn pull_entry(p: &PullEntryParams) -> Result<String, CoreError> {
        if p.target.trim().is_empty() {
            return Err(CoreError::InvalidArgument("target is required".into()));
        }
        let central_path = session()?.pull(Path::new(p.target.trim()))?;
        to_json(&serde_json::json!({ "central_path": central_path }))
    }

    /// `sync_status`.
    ///
    /// # Errors
    /// Malformed configuration or serialization error.
    pub fn sync_status() -> Result<String, CoreError> {
        to_json(&session()?.sync_status())
    }

    /// `configure_sync_remote`.
    ///
    /// # Errors
    /// Invalid remote URL, Git error, or malformed configuration.
    pub fn configure_sync_remote(p: &ConfigureSyncRemoteParams) -> Result<String, CoreError> {
        to_json(&session()?.configure_git_remote(&p.url)?)
    }

    /// `sync_store`.
    ///
    /// # Errors
    /// Secret-scan failure, Git conflict, or malformed configuration.
    pub fn sync_store(p: &SyncStoreParams) -> Result<String, CoreError> {
        to_json(&session()?.sync(p.no_push, p.message.as_deref())?)
    }
}

fn error_text(err: &CoreError) -> String {
    let mut msg = err.to_string();
    let mut source = std::error::Error::source(err);
    while let Some(s) = source {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        source = s.source();
    }
    msg
}

async fn run_blocking<F>(f: F) -> Result<CallToolResult, McpError>
where
    F: FnOnce() -> Result<String, CoreError> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(json)) => Ok(CallToolResult::success(vec![ContentBlock::text(json)])),
        Ok(Err(err)) if err.kind() == ErrorKind::InvalidInput => {
            Err(McpError::invalid_params(error_text(&err), None))
        }
        Ok(Err(err)) => Ok(CallToolResult::error(vec![ContentBlock::text(error_text(
            &err,
        ))])),
        Err(join) => Err(McpError::internal_error(join.to_string(), None)),
    }
}

/// Which tool subset the stdio MCP server exposes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum McpMode {
    /// Full 1:1 GUI ↔ MCP parity (all 28 tools).
    #[default]
    Full,
    /// Strictly read-only inspection, diff, history, and backup tools (16 tools).
    ReadOnly,
    /// Minimal low-token core inspection set (5 tools).
    Core,
}

const CORE_TOOLS: &[&str] = &[
    "check_context",
    "explain_entry",
    "inspect_context",
    "list_adapters",
    "list_projects",
];

/// The full-parity Cissos MCP server mirroring every GUI capability.
#[derive(Debug, Clone)]
pub struct CissosMcp {
    tool_router: ToolRouter<Self>,
}

impl Default for CissosMcp {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router(router = tool_router)]
impl CissosMcp {
    /// Build the server with its static full-parity tool catalog.
    pub fn new() -> Self {
        Self::with_mode(McpMode::Full)
    }

    /// Build the server exposing only the tools allowed by `mode`.
    pub fn with_mode(mode: McpMode) -> Self {
        let mut tool_router = Self::tool_router();
        if mode != McpMode::Full {
            let remove: Vec<String> = tool_router
                .list_all()
                .into_iter()
                .filter(|tool| match mode {
                    McpMode::Full => false,
                    McpMode::ReadOnly => {
                        tool.annotations.as_ref().and_then(|a| a.read_only_hint) != Some(true)
                    }
                    McpMode::Core => !CORE_TOOLS.contains(&tool.name.as_ref()),
                })
                .map(|tool| tool.name.into_owned())
                .collect();
            for name in remove {
                tool_router.remove_route(&name);
            }
        }
        Self { tool_router }
    }

    /// List discovered projects, central store files, profiles, and active default profile.
    #[tool(
        name = "list_projects",
        annotations(
            title = "List projects and store files",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_projects(
        &self,
        Parameters(p): Parameters<ListProjectsParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::list_projects(&p)).await
    }

    /// Loaded built-in adapters, applied `adapters.d` patches, and active byte/token limits.
    #[tool(
        name = "list_adapters",
        annotations(
            title = "List agent adapters",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_adapters(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::list_adapters).await
    }

    /// List configured Cissos rule profiles and the active default profile.
    #[tool(
        name = "list_profiles",
        annotations(
            title = "List profiles",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_profiles(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::list_profiles).await
    }

    /// Create a new Cissos rule profile in `<store>/manifest.toml`.
    #[tool(
        name = "create_profile",
        annotations(
            title = "Create profile",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn create_profile(
        &self,
        Parameters(p): Parameters<CreateProfileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::create_profile(&p)).await
    }

    /// Effective context entries for a project (origins, load modes, sync
    /// states, exact bytes, estimated tokens). Never returns file bodies.
    #[tool(
        name = "inspect_context",
        annotations(
            title = "Inspect agent context",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn inspect_context(
        &self,
        Parameters(p): Parameters<InspectContextParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::inspect_context(&p)).await
    }

    /// Parity, budget, case-collision, fenced-block, and secret/local-path checks for a project.
    #[tool(
        name = "check_context",
        annotations(
            title = "Check agent context",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn check_context(
        &self,
        Parameters(p): Parameters<CheckContextParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::check_context(&p)).await
    }

    /// Explain why one file is loaded, shadowed, truncated, demoted, or not discovered for one agent.
    #[tool(
        name = "explain_entry",
        annotations(
            title = "Explain one context entry",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn explain_entry(
        &self,
        Parameters(p): Parameters<ExplainEntryParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::explain_entry(&p)).await
    }

    /// Compute the unified diff between an agent target file and the central store.
    #[tool(
        name = "diff_entry",
        annotations(
            title = "Diff context entry",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn diff_entry(
        &self,
        Parameters(p): Parameters<DiffEntryParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::diff_entry(&p)).await
    }

    /// Read a markdown rule file from the central Cissos store.
    #[tool(
        name = "read_store_file",
        annotations(
            title = "Read central store file",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_store_file(
        &self,
        Parameters(p): Parameters<ReadStoreFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::read_store_file(&p)).await
    }

    /// Write a markdown rule file atomically into the central Cissos store.
    #[tool(
        name = "write_store_file",
        annotations(
            title = "Write central store file",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn write_store_file(
        &self,
        Parameters(p): Parameters<WriteStoreFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::write_store_file(&p)).await
    }

    /// Read any discovered agent or project context file along with safe rendered HTML.
    #[tool(
        name = "read_context_file",
        annotations(
            title = "Read context file",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_context_file(
        &self,
        Parameters(p): Parameters<ContextFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::read_context_file(&p)).await
    }

    /// Edit a discovered context file directly (automatically saves a 30-day local snapshot).
    #[tool(
        name = "write_context_file",
        annotations(
            title = "Write context file",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn write_context_file(
        &self,
        Parameters(p): Parameters<WriteContextFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::write_context_file(&p)).await
    }

    /// List 30-day local Time Machine snapshots for a discovered context file.
    #[tool(
        name = "list_context_history",
        annotations(
            title = "List context file history",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_context_history(
        &self,
        Parameters(p): Parameters<ContextFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::list_context_history(&p)).await
    }

    /// Preview a specific 30-day local snapshot of a context file.
    #[tool(
        name = "read_context_snapshot",
        annotations(
            title = "Read context file snapshot",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_context_snapshot(
        &self,
        Parameters(p): Parameters<ContextSnapshotParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::read_context_snapshot(&p)).await
    }

    /// Restore a context file from a 30-day local Time Machine snapshot.
    #[tool(
        name = "restore_context_snapshot",
        annotations(
            title = "Restore context file snapshot",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn restore_context_snapshot(
        &self,
        Parameters(p): Parameters<ContextSnapshotParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::restore_context_snapshot(&p)).await
    }

    /// Preview or delete one or more allowlisted context entries across selected providers (backs up before removing).
    #[tool(
        name = "delete_context_entries",
        annotations(
            title = "Delete context entries",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn delete_context_entries(
        &self,
        Parameters(p): Parameters<DeleteContextEntriesParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::delete_context_entries(&p)).await
    }

    /// Set or clear a persistent source attribution override (e.g. `custom`, `apple`, `third_party`) for a context entry without modifying the file itself.
    #[tool(
        name = "set_entry_source",
        annotations(
            title = "Set entry source attribution",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn set_entry_source(
        &self,
        Parameters(p): Parameters<SetEntrySourceParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::set_entry_source(&p)).await
    }

    /// List all local backup sets saved under `~/.config/cissos/backups/` along with every file and byte size.
    #[tool(
        name = "list_backups",
        annotations(
            title = "List local backups",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_backups(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::list_backups).await
    }

    /// Preview the text contents of a single file inside a local backup set without modifying disk.
    #[tool(
        name = "read_backup_file",
        annotations(
            title = "Read backed-up file",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_backup_file(
        &self,
        Parameters(p): Parameters<ReadBackupFileParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::read_backup_file(&p)).await
    }

    /// Delete selected local backup sets or all backups under `~/.config/cissos/backups/`.
    #[tool(
        name = "delete_backups",
        annotations(
            title = "Delete local backups",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn delete_backups(
        &self,
        Parameters(p): Parameters<DeleteBackupsParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::delete_backups(&p)).await
    }

    /// Render Markdown into XSS-safe sanitized HTML matching the GUI preview.
    #[tool(
        name = "preview_markdown",
        annotations(
            title = "Preview sanitized Markdown",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn preview_markdown(
        &self,
        Parameters(p): Parameters<PreviewMarkdownParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::preview_markdown(&p)).await
    }

    /// Preview or apply importing unmanaged global rules/skills into the central store.
    #[tool(
        name = "adopt_rules",
        annotations(
            title = "Adopt unmanaged rules",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn adopt_rules(
        &self,
        Parameters(p): Parameters<AdoptRulesParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::adopt_rules(&p)).await
    }

    /// Compute the deterministic render/prune plan without touching disk.
    #[tool(
        name = "plan_changes",
        annotations(
            title = "Plan central store changes",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn plan_changes(
        &self,
        Parameters(p): Parameters<PlanChangesParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::plan_changes(&p)).await
    }

    /// Apply the central store to agent targets atomically under `state.lock`.
    #[tool(
        name = "apply_changes",
        annotations(
            title = "Apply central store changes",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn apply_changes(
        &self,
        Parameters(p): Parameters<ApplyChangesParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::apply_changes(&p)).await
    }

    /// Pull a local agent target file's edits back into the central store.
    #[tool(
        name = "pull_entry",
        annotations(
            title = "Pull local edits into store",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn pull_entry(
        &self,
        Parameters(p): Parameters<PullEntryParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::pull_entry(&p)).await
    }

    /// Inspect Git sync status for the central Cissos store.
    #[tool(
        name = "sync_status",
        annotations(
            title = "Get store sync status",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn sync_status(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::sync_status).await
    }

    /// Configure the user-owned Git remote URL for Store Sync.
    #[tool(
        name = "configure_sync_remote",
        annotations(
            title = "Configure Git sync remote",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn configure_sync_remote(
        &self,
        Parameters(p): Parameters<ConfigureSyncRemoteParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::configure_sync_remote(&p)).await
    }

    /// Run secret-gated Git sync for the central store (optionally commit-only with `no_push`).
    #[tool(
        name = "sync_store",
        annotations(
            title = "Sync central store via Git",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn sync_store(
        &self,
        Parameters(p): Parameters<SyncStoreParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::sync_store(&p)).await
    }
}

// `#[tool_handler]` expands to `async fn`s without `.await` (third-party macro).
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for CissosMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("cissos", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Full-parity MCP server for Cissos — Agent Context Manager (Claude Code, OpenAI \
                 Codex, Gemini Antigravity). Mirrors every GUI capability: inspect, check, \
                 explain, diff, read/write store & context files, 30-day Time Machine history, \
                 profiles, adopt, plan, apply, pull, and secret-gated Git sync. Pass absolute \
                 paths for project/context tools.",
            )
    }
}

/// Errors starting or running the stdio server.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum McpServeError {
    /// The async runtime could not start.
    #[error("failed to start the async runtime")]
    Runtime(#[source] std::io::Error),
    /// The MCP handshake failed.
    #[error("MCP initialization failed: {0}")]
    Init(String),
    /// The server task failed.
    #[error("MCP server task failed: {0}")]
    Task(String),
}

/// Serve MCP over stdin/stdout until the client disconnects. Blocks the
/// calling thread. Diagnostics must go to stderr only.
///
/// # Errors
/// Returns [`McpServeError`] if the runtime or handshake fails.
pub fn run_stdio() -> Result<(), McpServeError> {
    run_stdio_with_mode(McpMode::Full)
}

/// Serve MCP over stdin/stdout exposing only the tools allowed by `mode`.
///
/// # Errors
/// Returns [`McpServeError`] if the runtime or handshake fails.
pub fn run_stdio_with_mode(mode: McpMode) -> Result<(), McpServeError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(McpServeError::Runtime)?;
    runtime.block_on(async {
        let service = CissosMcp::with_mode(mode)
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| McpServeError::Init(e.to_string()))?;
        service
            .waiting()
            .await
            .map_err(|e| McpServeError::Task(e.to_string()))?;
        Ok(())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn mcp_modes_filter_tool_catalog() {
        let core = CissosMcp::with_mode(McpMode::Core);
        let mut core_names: Vec<String> = core
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.into_owned())
            .collect();
        core_names.sort();
        assert_eq!(
            core_names,
            [
                "check_context",
                "explain_entry",
                "inspect_context",
                "list_adapters",
                "list_projects",
            ]
        );

        let ro = CissosMcp::with_mode(McpMode::ReadOnly);
        let ro_tools = ro.tool_router.list_all();
        assert_eq!(ro_tools.len(), 16);
        for t in &ro_tools {
            assert_eq!(
                t.annotations.as_ref().and_then(|a| a.read_only_hint),
                Some(true),
                "non-read-only tool leaked into ReadOnly mode: {}",
                t.name
            );
        }
    }

    #[test]
    fn catalog_matches_full_gui_parity() {
        let server = CissosMcp::new();
        let tools = server.tool_router.list_all();
        let mut names: Vec<String> = tools.iter().map(|t| t.name.to_string()).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "adopt_rules",
                "apply_changes",
                "check_context",
                "configure_sync_remote",
                "create_profile",
                "delete_backups",
                "delete_context_entries",
                "diff_entry",
                "explain_entry",
                "inspect_context",
                "list_adapters",
                "list_backups",
                "list_context_history",
                "list_profiles",
                "list_projects",
                "plan_changes",
                "preview_markdown",
                "pull_entry",
                "read_backup_file",
                "read_context_file",
                "read_context_snapshot",
                "read_store_file",
                "restore_context_snapshot",
                "set_entry_source",
                "sync_status",
                "sync_store",
                "write_context_file",
                "write_store_file",
            ]
        );
        for t in &tools {
            let a = t.annotations.as_ref().expect("annotations");
            assert!(a.read_only_hint.is_some(), "{}", t.name);
            assert!(a.destructive_hint.is_some(), "{}", t.name);
            assert!(a.idempotent_hint.is_some(), "{}", t.name);
            assert!(a.open_world_hint.is_some(), "{}", t.name);
        }
        let apply = tools
            .iter()
            .find(|t| t.name == "apply_changes")
            .expect("apply_changes");
        assert_eq!(
            apply.annotations.as_ref().expect("ann").destructive_hint,
            Some(true)
        );
        let inspect = tools
            .iter()
            .find(|t| t.name == "inspect_context")
            .expect("inspect_context");
        assert_eq!(
            inspect.annotations.as_ref().expect("ann").read_only_hint,
            Some(true)
        );
    }

    #[test]
    fn rejects_relative_and_empty_project_paths() {
        let mut p = InspectContextParams {
            project_path: "relative/path".into(),
            agent: AgentParam::All,
            include_unmanaged: true,
            max_entries: 10,
        };
        let err = tools::inspect_context(&p).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        p.project_path = "  ".into();
        assert_eq!(
            tools::inspect_context(&p).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }

    #[test]
    fn rejects_relative_context_file_paths() {
        let p = ContextFileParams {
            project_path: "/tmp".into(),
            path: "relative.md".into(),
        };
        assert_eq!(
            tools::read_context_file(&p).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }

    #[test]
    fn preview_markdown_sanitizes_scripts() {
        let html = render_safe_markdown("# Hello\n\n<script>alert(1)</script>\n\n**ok**");
        assert!(html.contains("<h1>Hello</h1>"));
        assert!(html.contains("<strong>ok</strong>"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn params_apply_plan_defaults() {
        let p: InspectContextParams = serde_json::from_str(r#"{"project_path":"/x"}"#).unwrap();
        assert_eq!(p.agent, AgentParam::All);
        assert!(p.include_unmanaged);
        assert_eq!(p.max_entries, DEFAULT_MAX_ENTRIES);

        let adopt: AdoptRulesParams = serde_json::from_str("{}").unwrap();
        assert_eq!(adopt.agent, AgentParam::All);
        assert!(!adopt.apply);

        let apply: ApplyChangesParams = serde_json::from_str("{}").unwrap();
        assert_eq!(apply.agent, AgentParam::All);
        assert!(!apply.force);

        let del: DeleteContextEntriesParams =
            serde_json::from_str(r#"{"project_path":"/x","targets":[{"path":"/x/AGENTS.md"}]}"#)
                .unwrap();
        assert!(del.dry_run);
        assert!(!del.allow_shared);
        assert_eq!(del.targets[0].agents, [] as [SingleAgentParam; 0]);
    }

    #[test]
    fn delete_rejects_empty_targets_and_relative_project() {
        let empty = DeleteContextEntriesParams {
            project_path: "/tmp".into(),
            targets: Vec::new(),
            dry_run: true,
            allow_shared: false,
        };
        assert_eq!(
            tools::delete_context_entries(&empty).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        let rel = DeleteContextEntriesParams {
            project_path: "relative/project".into(),
            targets: vec![DeleteContextEntryTargetParam {
                path: "/tmp/AGENTS.md".into(),
                agents: Vec::new(),
            }],
            dry_run: true,
            allow_shared: false,
        };
        assert_eq!(
            tools::delete_context_entries(&rel).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        let src_rel = SetEntrySourceParams {
            project_path: "/tmp".into(),
            path: "relative/SKILL.md".into(),
            publisher: Some(PublisherParam::Custom),
            name: None,
        };
        assert_eq!(
            tools::set_entry_source(&src_rel).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        let empty_backups = DeleteBackupsParams {
            ids: Vec::new(),
            delete_all: false,
        };
        assert_eq!(
            tools::delete_backups(&empty_backups).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );

        let traversal_backup = ReadBackupFileParams {
            id: "../escape".into(),
            path: "secret.md".into(),
        };
        assert_eq!(
            tools::read_backup_file(&traversal_backup)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidInput
        );
    }
}
