//! # cissos-mcp
//!
//! Strictly read-only MCP server for Cissos over stdio. Every tool calls the
//! same `cissos-core` functions and serializes the same DTOs as
//! `cissos <command> --format json`, using the compact projection.
//!
//! Invariants:
//! - No write, apply, or sync tools; every tool is annotated
//!   `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`.
//! - Stateless: configuration is re-read on every call.
//! - Project tools require an explicit absolute `project_path`.
//! - Nothing but JSON-RPC frames is written to stdout.

use cissos_core::{
    AgentSelection, CheckRequest, CoreError, Env, ErrorKind, ExplainRequest, InspectRequest,
    ProjectPath, Session,
};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData as McpError, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Default `max_entries` for `inspect_context`.
pub const DEFAULT_MAX_ENTRIES: u32 = 50;
/// Upper bound for `max_entries` (larger values are clamped).
pub const MAX_MAX_ENTRIES: u32 = 200;

/// Agent selector accepted by project tools.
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

/// Synchronous tool bodies: thin adapters from MCP params to `cissos-core`.
/// No business logic lives here.
pub mod tools {
    use super::{
        AgentSelection, CheckContextParams, CheckRequest, CoreError, Env, ExplainEntryParams,
        ExplainRequest, InspectContextParams, InspectRequest, MAX_MAX_ENTRIES, ProjectPath,
        Session,
    };

    fn session() -> Result<Session, CoreError> {
        Session::load(Env::from_process()?)
    }

    fn to_json<T: serde::Serialize>(value: &T) -> Result<String, CoreError> {
        serde_json::to_string(value).map_err(|e| CoreError::InvalidArgument(e.to_string()))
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

/// The read-only Cissos MCP server.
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
    /// Build the server with its static tool catalog.
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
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

    /// Parity, budget, case-collision, fenced-block, and secret/local-path
    /// checks for a project.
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

    /// Explain why one file is loaded, shadowed, truncated, demoted, or not
    /// discovered for one agent (precedence, include chain, budget math).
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

    /// Loaded built-in adapters, applied `adapters.d` patches, and active
    /// byte/token limits.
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
}

// `#[tool_handler]` expands to `async fn`s without `.await` (third-party macro).
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(router = self.tool_router)]
impl ServerHandler for CissosMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("cissos", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Read-only inspector for AI coding agent context files (Claude Code, OpenAI \
                 Codex, Gemini Antigravity). Pass an absolute project_path. Sizes are exact \
                 bytes; token counts are deterministic estimates (est_tokens).",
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
    fn catalog_is_read_only_and_complete() {
        let server = CissosMcp::new();
        let tools = server.tool_router.list_all();
        let mut names: Vec<String> = tools.iter().map(|t| t.name.to_string()).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "check_context",
                "explain_entry",
                "inspect_context",
                "list_adapters",
                "list_profiles"
            ]
        );
        for t in &tools {
            let a = t.annotations.as_ref().expect("annotations");
            assert_eq!(a.read_only_hint, Some(true), "{}", t.name);
            assert_eq!(a.destructive_hint, Some(false), "{}", t.name);
            assert_eq!(a.idempotent_hint, Some(true), "{}", t.name);
        }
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
    fn params_apply_plan_defaults() {
        let p: InspectContextParams = serde_json::from_str(r#"{"project_path":"/x"}"#).unwrap();
        assert_eq!(p.agent, AgentParam::All);
        assert!(p.include_unmanaged);
        assert_eq!(p.max_entries, DEFAULT_MAX_ENTRIES);
    }
}
