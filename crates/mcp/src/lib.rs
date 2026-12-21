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

/// `list_chat_providers` input.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListChatProvidersParams {}

/// Permission mode accepted by `run_chat_prompt` and `set_chat_prefs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatPermissionParam {
    /// Automatic approval mode.
    #[default]
    Auto,
    /// Auto-accept file edits only.
    AcceptEdits,
    /// Read-only plan mode.
    Plan,
    /// Skip all permission prompts and sandboxing.
    Bypass,
}

impl ChatPermissionParam {
    fn into_core(self) -> cissos_core::ChatPermissionMode {
        match self {
            Self::Auto => cissos_core::ChatPermissionMode::Auto,
            Self::AcceptEdits => cissos_core::ChatPermissionMode::AcceptEdits,
            Self::Plan => cissos_core::ChatPermissionMode::Plan,
            Self::Bypass => cissos_core::ChatPermissionMode::Bypass,
        }
    }
}

/// `list_chats` input.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ListChatsParams {
    /// When `true`, include archived chats.
    #[serde(default)]
    pub include_archived: bool,
}

/// `delete_all_chats` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteAllChatsParams {
    /// When `true` (default), delete archived chats too. When `false`, delete active chats only.
    #[serde(default = "default_true")]
    pub include_archived: bool,
}

/// `get_chat` and `delete_chat` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ChatIdParams {
    /// Persisted chat thread ID.
    pub id: String,
}

/// `archive_chat` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ArchiveChatParams {
    /// Persisted chat thread ID.
    pub id: String,
    /// `true` to archive, `false` to restore to active list.
    pub archived: bool,
}

/// Follow-up behavior when submitting a message while an agent turn is streaming.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatFollowUpParam {
    /// Queue the follow-up message and send it automatically when the current turn ends.
    #[default]
    Queue,
    /// Interrupt the current run immediately and continue with the follow-up message.
    Steer,
}

impl ChatFollowUpParam {
    fn into_core(self) -> cissos_core::ChatFollowUpMode {
        match self {
            Self::Queue => cissos_core::ChatFollowUpMode::Queue,
            Self::Steer => cissos_core::ChatFollowUpMode::Steer,
        }
    }
}

/// `set_chat_prefs` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SetChatPrefsParams {
    /// Active provider (`antigravity`, `claude`, or `codex`).
    pub provider: SingleAgentParam,
    /// Saved model ID per provider.
    #[serde(default)]
    pub model_by_provider: std::collections::BTreeMap<String, String>,
    /// Saved effort level per provider.
    #[serde(default)]
    pub effort_by_provider: std::collections::BTreeMap<String, String>,
    /// Saved permission mode per provider.
    #[serde(default)]
    pub permission_by_provider: std::collections::BTreeMap<String, ChatPermissionParam>,
    /// Saved follow-up behavior (`queue` or `steer`) per provider while streaming.
    #[serde(default)]
    pub follow_up_by_provider: std::collections::BTreeMap<String, ChatFollowUpParam>,
}

/// `run_chat_prompt` input.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RunChatPromptParams {
    /// Target CLI provider (`antigravity`, `claude`, or `codex`).
    pub provider: SingleAgentParam,
    /// Prompt message to send.
    pub prompt: String,
    /// Optional model ID (`default` or omitted uses provider default).
    #[serde(default)]
    pub model: Option<String>,
    /// Optional reasoning effort (`low`, `medium`, `high`, `xhigh`, `max`).
    #[serde(default)]
    pub effort: Option<String>,
    /// Optional absolute project directory to run inside.
    #[serde(default)]
    pub project_path: Option<String>,
    /// Optional existing conversation/session/thread ID to resume.
    #[serde(default)]
    pub conversation_id: Option<String>,
    /// Approval / sandbox mode (`auto`, `accept_edits`, `plan`, or `bypass`).
    #[serde(default)]
    pub permission: ChatPermissionParam,
    /// Optional absolute paths to local PNG, JPEG, WebP, or GIF images to attach.
    #[serde(default)]
    pub image_paths: Vec<String>,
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
        ArchiveChatParams, ChatIdParams, CheckContextParams, CheckRequest,
        ConfigureSyncRemoteParams, ContextFileParams, ContextSnapshotParams, CoreError,
        CreateProfileParams, DeleteAllChatsParams, DeleteBackupsParams, DeleteContextEntriesParams,
        DeleteEntryTarget, DiffEntryParams, Env, ExplainEntryParams, ExplainRequest,
        InspectContextParams, InspectRequest, ListChatsParams, ListProjectsParams, MAX_MAX_ENTRIES,
        Path, PathBuf, PlanChangesParams, PreviewMarkdownParams, ProfileId, ProjectPath,
        PullEntryParams, ReadBackupFileParams, ReadStoreFileParams, RunChatPromptParams, Session,
        SetChatPrefsParams, SetEntrySourceParams, SingleAgentParam, SyncStoreParams,
        WriteContextFileParams, WriteStoreFileParams, render_safe_markdown,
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

    /// `list_chat_providers`.
    ///
    /// # Errors
    /// Environment or serialization error.
    pub fn list_chat_providers() -> Result<String, CoreError> {
        let env = Env::from_process()?;
        to_json(&cissos_core::chat::discover_providers(env.home()))
    }

    /// `get_chat_prefs`.
    ///
    /// # Errors
    /// Session load or serialization error.
    pub fn get_chat_prefs() -> Result<String, CoreError> {
        to_json(&session()?.chat_prefs())
    }

    /// `list_chats`.
    ///
    /// # Errors
    /// I/O or serialization error.
    pub fn list_chats(p: &ListChatsParams) -> Result<String, CoreError> {
        to_json(&session()?.list_chats(p.include_archived)?)
    }

    /// `get_chat`.
    ///
    /// # Errors
    /// Invalid ID, missing thread, symlink, or corrupt JSON.
    pub fn get_chat(p: &ChatIdParams) -> Result<String, CoreError> {
        to_json(&session()?.get_chat(&p.id)?)
    }

    /// `archive_chat`.
    ///
    /// # Errors
    /// Invalid ID, missing thread, or lock/I/O error.
    pub fn archive_chat(p: &ArchiveChatParams) -> Result<String, CoreError> {
        to_json(&session()?.set_chat_archived(&p.id, p.archived)?)
    }

    /// `delete_chat`.
    ///
    /// # Errors
    /// Invalid ID, symlink, or lock/I/O error.
    pub fn delete_chat(p: &ChatIdParams) -> Result<String, CoreError> {
        let deleted = session()?.delete_chat(&p.id)?;
        to_json(&serde_json::json!({ "deleted": deleted, "id": p.id }))
    }

    /// `delete_all_chats`.
    ///
    /// # Errors
    /// Lock or I/O error while removing saved chat files.
    pub fn delete_all_chats(p: &DeleteAllChatsParams) -> Result<String, CoreError> {
        let s = session()?;
        let deleted = s.delete_all_chats(p.include_archived)?;
        let remaining = s.list_chats(true)?.len();
        to_json(&serde_json::json!({ "deleted": deleted, "remaining": remaining }))
    }

    /// `set_chat_prefs`.
    ///
    /// # Errors
    /// Rejects unknown providers, invalid model/effort values, or lock/I/O failures.
    pub fn set_chat_prefs(p: &SetChatPrefsParams) -> Result<String, CoreError> {
        let parse_prov = |s: &str| -> Result<cissos_core::ChatProviderId, CoreError> {
            match s {
                "antigravity" => Ok(cissos_core::ChatProviderId::Antigravity),
                "claude" => Ok(cissos_core::ChatProviderId::Claude),
                "codex" => Ok(cissos_core::ChatProviderId::Codex),
                _ => Err(CoreError::InvalidArgument(format!(
                    "unknown chat provider `{s}`"
                ))),
            }
        };
        let provider = match p.provider {
            SingleAgentParam::Antigravity => cissos_core::ChatProviderId::Antigravity,
            SingleAgentParam::Claude => cissos_core::ChatProviderId::Claude,
            SingleAgentParam::Codex => cissos_core::ChatProviderId::Codex,
        };
        let mut prefs = cissos_core::ChatPrefs {
            provider,
            ..cissos_core::ChatPrefs::default()
        };
        for (k, v) in &p.model_by_provider {
            prefs.model_by_provider.insert(parse_prov(k)?, v.clone());
        }
        for (k, v) in &p.effort_by_provider {
            prefs.effort_by_provider.insert(parse_prov(k)?, v.clone());
        }
        for (k, v) in &p.permission_by_provider {
            prefs
                .permission_by_provider
                .insert(parse_prov(k)?, v.into_core());
        }
        for (k, v) in &p.follow_up_by_provider {
            prefs
                .follow_up_by_provider
                .insert(parse_prov(k)?, v.into_core());
        }
        to_json(&session()?.save_chat_prefs(&prefs)?)
    }

    /// `run_chat_prompt`.
    ///
    /// # Errors
    /// Refuses nested recursive calls, invalid arguments, missing CLI binary, or execution errors.
    #[allow(clippy::too_many_lines)]
    pub fn run_chat_prompt(p: &RunChatPromptParams) -> Result<String, CoreError> {
        if std::env::var_os("CISSOS_CHAT_NESTED").is_some() {
            return Err(CoreError::Safety(
                "Refusing recursive run_chat_prompt inside an already-spawned agent turn.".into(),
            ));
        }
        let provider = match p.provider {
            SingleAgentParam::Antigravity => cissos_core::ChatProviderId::Antigravity,
            SingleAgentParam::Claude => cissos_core::ChatProviderId::Claude,
            SingleAgentParam::Codex => cissos_core::ChatProviderId::Codex,
        };
        let cwd = if let Some(raw) = p.project_path.as_deref().filter(|s| !s.is_empty()) {
            let proj = ProjectPath::from_untrusted_absolute(raw)?;
            Some(proj.as_path().to_path_buf())
        } else {
            None
        };
        let spec = cissos_core::ChatRequestSpec {
            provider,
            model: p.model.clone(),
            effort: p.effort.clone(),
            prompt: p.prompt.clone(),
            project_path: cwd.as_ref().map(|d| d.to_string_lossy().into_owned()),
            conversation_id: p.conversation_id.clone(),
            permission: p.permission.into_core(),
            image_paths: p.image_paths.clone(),
        };
        cissos_core::chat::validate_request(&spec)?;
        let bin = cissos_core::chat::find_binary(provider).ok_or_else(|| {
            CoreError::InvalidArgument(format!(
                "{} CLI (`{}`) is not installed.",
                provider.display_name(),
                provider.binary_name()
            ))
        })?;
        let env = Env::from_process()?;
        let catalog = cissos_core::chat::discover_providers(env.home());
        let models = catalog
            .providers
            .iter()
            .find(|info| info.id == provider)
            .map(|info| info.models.clone())
            .unwrap_or_default();
        let args = cissos_core::chat::build_command_args(&spec, &models)?;
        let mut cmd = std::process::Command::new(&bin);
        cmd.args(&args)
            .stdin(std::process::Stdio::null())
            .env("CISSOS_CHAT_NESTED", "1");
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        let output = cmd.output().map_err(|e| CoreError::Io {
            path: bin,
            source: e,
        })?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut saw_delta = false;
        let mut text = String::new();
        let mut conv_id = p.conversation_id.clone();
        let mut ok = output.status.success();
        let mut errors = Vec::<String>::new();
        let mut tool_calls = Vec::<String>::new();
        let mut duration_ms = None;
        let mut cost_usd = None;
        for line in stdout.lines() {
            let events = match provider {
                cissos_core::ChatProviderId::Antigravity => {
                    cissos_core::chat::parse_agy_event_line("mcp", line)
                }
                cissos_core::ChatProviderId::Claude => {
                    cissos_core::chat::parse_claude_event_line("mcp", line, &mut saw_delta)
                }
                cissos_core::ChatProviderId::Codex => {
                    cissos_core::chat::parse_codex_event_line("mcp", line)
                }
            };
            for ev in events {
                match ev {
                    cissos_core::ChatStreamEvent::Session {
                        conversation_id, ..
                    } if !conversation_id.is_empty() => {
                        conv_id = Some(conversation_id);
                    }
                    cissos_core::ChatStreamEvent::TextDelta { text: chunk }
                    | cissos_core::ChatStreamEvent::Text { text: chunk } => {
                        text.push_str(&chunk);
                    }
                    cissos_core::ChatStreamEvent::ToolCall { name, .. } => {
                        tool_calls.push(name);
                    }
                    cissos_core::ChatStreamEvent::Error { message } => {
                        errors.push(message);
                    }
                    cissos_core::ChatStreamEvent::Done {
                        conversation_id,
                        ok: done_ok,
                        duration_ms: dm,
                        cost_usd: cu,
                    } => {
                        if let Some(cid) = conversation_id.filter(|s| !s.is_empty()) {
                            conv_id = Some(cid);
                        }
                        ok = done_ok;
                        duration_ms = dm;
                        cost_usd = cu;
                    }
                    _ => {}
                }
            }
        }
        if !ok && errors.is_empty() {
            let err_out = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            if !err_out.is_empty() {
                errors.push(err_out);
            }
        }
        to_json(&serde_json::json!({
            "provider": provider,
            "conversation_id": conv_id,
            "text": text,
            "tool_calls": tool_calls,
            "ok": ok,
            "duration_ms": duration_ms,
            "cost_usd": cost_usd,
            "errors": errors,
        }))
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
        Self {
            tool_router: Self::tool_router(),
        }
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

    /// List available local agent CLIs (`antigravity`, `claude`, `codex`) with discovered models and supported effort levels.
    #[tool(
        name = "list_chat_providers",
        annotations(
            title = "List agent chat providers",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_chat_providers(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::list_chat_providers).await
    }

    /// Read persisted chat preferences (provider, model, effort, permission per provider).
    #[tool(
        name = "get_chat_prefs",
        annotations(
            title = "Get chat preferences",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_chat_prefs(&self) -> Result<CallToolResult, McpError> {
        run_blocking(tools::get_chat_prefs).await
    }

    /// Persist chat preferences (provider, model, effort, permission per provider) in Cissos config.
    #[tool(
        name = "set_chat_prefs",
        annotations(
            title = "Save chat preferences",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn set_chat_prefs(
        &self,
        Parameters(p): Parameters<SetChatPrefsParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::set_chat_prefs(&p)).await
    }

    /// List persisted GUI/MCP chat threads, newest first.
    #[tool(
        name = "list_chats",
        annotations(
            title = "List saved chats",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_chats(
        &self,
        Parameters(p): Parameters<ListChatsParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::list_chats(&p)).await
    }

    /// Read a persisted chat thread with all messages and tool calls.
    #[tool(
        name = "get_chat",
        annotations(
            title = "Get saved chat",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn get_chat(
        &self,
        Parameters(p): Parameters<ChatIdParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::get_chat(&p)).await
    }

    /// Archive or unarchive a persisted chat thread.
    #[tool(
        name = "archive_chat",
        annotations(
            title = "Archive or unarchive chat",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn archive_chat(
        &self,
        Parameters(p): Parameters<ArchiveChatParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::archive_chat(&p)).await
    }

    /// Permanently delete a persisted chat thread by ID.
    #[tool(
        name = "delete_chat",
        annotations(
            title = "Delete saved chat",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn delete_chat(
        &self,
        Parameters(p): Parameters<ChatIdParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::delete_chat(&p)).await
    }

    /// Permanently delete all persisted chat threads (optionally keeping archived chats).
    #[tool(
        name = "delete_all_chats",
        annotations(
            title = "Delete all saved chats",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn delete_all_chats(
        &self,
        Parameters(p): Parameters<DeleteAllChatsParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::delete_all_chats(&p)).await
    }

    /// Run a prompt through a local agent CLI (`antigravity`, `claude`, or `codex`) with selected model and reasoning effort.
    #[tool(
        name = "run_chat_prompt",
        annotations(
            title = "Run agent chat prompt",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn run_chat_prompt(
        &self,
        Parameters(p): Parameters<RunChatPromptParams>,
    ) -> Result<CallToolResult, McpError> {
        run_blocking(move || tools::run_chat_prompt(&p)).await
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
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(McpServeError::Runtime)?;
    runtime.block_on(async {
        let service = CissosMcp::new()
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
                "archive_chat",
                "check_context",
                "configure_sync_remote",
                "create_profile",
                "delete_all_chats",
                "delete_backups",
                "delete_chat",
                "delete_context_entries",
                "diff_entry",
                "explain_entry",
                "get_chat",
                "get_chat_prefs",
                "inspect_context",
                "list_adapters",
                "list_backups",
                "list_chat_providers",
                "list_chats",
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
                "run_chat_prompt",
                "set_chat_prefs",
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

        let bad_chat = RunChatPromptParams {
            provider: SingleAgentParam::Claude,
            prompt: "hi".into(),
            model: Some("--bad-flag".into()),
            effort: None,
            project_path: None,
            conversation_id: None,
            permission: ChatPermissionParam::Auto,
            image_paths: Vec::new(),
        };
        assert_eq!(
            tools::run_chat_prompt(&bad_chat).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
}
