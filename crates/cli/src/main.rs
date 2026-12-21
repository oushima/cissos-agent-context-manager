//! `cissos` — the Cissos — Agent Context Manager command-line interface.
//!
//! This binary only parses arguments, calls `cissos-core`, and renders the
//! returned DTOs. All discovery, hashing, budget, and check logic lives in
//! `cissos-core`.

mod render;

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use cissos_core::{
    AgentSelection, ApplyOptions, CheckRequest, CoreError, Env, ExplainRequest, InspectRequest,
    ProfileId, ProjectPath, Session, exit,
};
use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "cissos",
    version,
    about = "Cissos — Agent Context Manager: inspect and check the context files AI coding agents load.",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the effective context each agent loads for a project.
    Inspect(InspectArgs),
    /// Run parity, budget, case-collision, and secret/local-path checks.
    Check(CheckArgs),
    /// Serve the Cissos MCP server over stdio (no logs on stdout).
    Mcp(McpArgs),
    /// Import unmanaged global rules/skills into the central store (dry-run by default).
    Adopt(AdoptArgs),
    /// Compute the deterministic render/prune plan without touching disk.
    Plan(PlanArgs),
    /// Apply the central store to agent targets atomically under state.lock.
    Apply(ApplyArgs),
    /// Secret-gated decoupled Git sync for the central store.
    Sync(SyncArgs),
    /// Launch the hardened localhost web UI on 127.0.0.1:0.
    Ui(UiArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Debug, Args)]
struct InspectArgs {
    /// Project directory to inspect.
    #[arg(long, default_value = ".", value_name = "PATH")]
    project: PathBuf,
    /// Agent to inspect: claude, codex, antigravity, or all.
    #[arg(long, default_value = "all", value_name = "AGENT")]
    agent: String,
    /// Explain why one file is (or is not) part of the context.
    #[arg(long, value_name = "FILE")]
    explain: Option<PathBuf>,
    /// List loaded adapters, applied patches, and active limits.
    #[arg(long)]
    list_adapters: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Include entries not managed by Cissos.
    #[arg(long, default_value_t = true, action = ArgAction::Set, value_name = "BOOL")]
    include_unmanaged: bool,
    /// Compact output (same projection as the MCP server).
    #[arg(long)]
    compact: bool,
}

#[derive(Debug, Args)]
struct CheckArgs {
    /// Project directory to check.
    #[arg(long, default_value = ".", value_name = "PATH")]
    project: PathBuf,
    /// Agent to check: claude, codex, antigravity, or all.
    #[arg(long, default_value = "all", value_name = "AGENT")]
    agent: String,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Treat warnings as failures.
    #[arg(long)]
    strict: bool,
}

#[derive(Debug, Args)]
struct AdoptArgs {
    /// Write backup archive, central store files, and lock.json (default is dry-run).
    #[arg(long)]
    apply: bool,
    /// Agent to adopt from: claude, codex, antigravity, or all.
    #[arg(long, default_value = "all", value_name = "AGENT")]
    agent: String,
    /// Custom backup directory (defaults to ~/.config/cissos/backups/<timestamp>).
    #[arg(long, value_name = "PATH")]
    backup_dir: Option<PathBuf>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Debug, Args)]
struct PlanArgs {
    /// Profile override.
    #[arg(long, value_name = "ID")]
    profile: Option<String>,
    /// Agent: claude, codex, antigravity, or all.
    #[arg(long, default_value = "all", value_name = "AGENT")]
    agent: String,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Debug, Args)]
struct ApplyArgs {
    /// Profile override.
    #[arg(long, value_name = "ID")]
    profile: Option<String>,
    /// Agent: claude, codex, antigravity, or all.
    #[arg(long, default_value = "all", value_name = "AGENT")]
    agent: String,
    /// Overwrite drifted targets.
    #[arg(long)]
    force: bool,
    /// Allow writing through existing symlinks (never default).
    #[arg(long)]
    allow_symlink: bool,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Debug, Args)]
struct SyncArgs {
    /// Report status without committing, fetching, or pushing.
    #[arg(long)]
    status_only: bool,
    /// Commit and rebase without pushing.
    #[arg(long)]
    no_push: bool,
    /// Commit message.
    #[arg(long, value_name = "MSG")]
    message: Option<String>,
    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum McpModeArg {
    /// Full 1:1 GUI ↔ MCP parity (all 28 tools).
    Full,
    /// Strictly read-only inspection, diff, history, and backup tools (16 tools).
    ReadOnly,
    /// Minimal low-token core inspection set (5 tools).
    Core,
}

#[derive(Debug, Args)]
struct McpArgs {
    /// Tool subset to expose (`full`, `read-only`, or `core`).
    #[arg(long, value_enum, default_value_t = McpModeArg::Full)]
    mode: McpModeArg,
}

#[derive(Debug, Args)]
struct UiArgs {
    /// Print the authenticated URL without opening a browser.
    #[arg(long)]
    no_open: bool,
    /// Initial project directory to display.
    #[arg(long, default_value = ".", value_name = "PATH")]
    project: PathBuf,
}

fn emit(text: &str) -> anyhow::Result<()> {
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .context("failed to write to stdout")
}

fn emit_json<T: serde::Serialize>(value: &T, compact: bool) -> anyhow::Result<()> {
    let mut text = if compact {
        serde_json::to_string(value)?
    } else {
        serde_json::to_string_pretty(value)?
    };
    text.push('\n');
    emit(&text)
}

fn run_inspect(args: &InspectArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    if args.list_adapters {
        let report = session.list_adapters();
        match args.format {
            Format::Json => emit_json(&report, args.compact)?,
            Format::Text => emit(&render::adapters(&report))?,
        }
        return Ok(exit::OK);
    }
    let project = ProjectPath::from_cli(&args.project)?;
    let agents: AgentSelection = args.agent.parse()?;
    if let Some(target) = &args.explain {
        let target = if target.is_absolute() {
            target.clone()
        } else {
            std::env::current_dir()?.join(target)
        };
        let mut reports = Vec::new();
        for agent in session.selected_agents(&agents)? {
            reports.push(session.explain(&ExplainRequest::new(project.clone(), agent, &target))?);
        }
        match (args.format, reports.as_slice()) {
            (Format::Json, [single]) => emit_json(single, args.compact)?,
            (Format::Json, many) => emit_json(&many, args.compact)?,
            (Format::Text, many) => emit(&render::explain(many, session.env()))?,
        }
        return Ok(exit::OK);
    }
    let req = InspectRequest::new(project)
        .agents(agents)
        .include_unmanaged(args.include_unmanaged)
        .compact(args.compact);
    let report = session.inspect(&req)?;
    match args.format {
        Format::Json => emit_json(&report, args.compact)?,
        Format::Text => emit(&render::inspect(&report, session.env()))?,
    }
    Ok(exit::OK)
}

fn run_check(args: &CheckArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    let project = ProjectPath::from_cli(&args.project)?;
    let req = CheckRequest::new(project)
        .agents(args.agent.parse()?)
        .strict(args.strict);
    let report = session.check(&req)?;
    match args.format {
        Format::Json => emit_json(&report, false)?,
        Format::Text => emit(&render::check(&report, session.env()))?,
    }
    Ok(if report.ok {
        exit::OK
    } else {
        exit::CHECK_FAILED
    })
}

fn run_adopt(args: &AdoptArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    let report = session.adopt(&args.agent.parse()?, args.backup_dir.as_deref(), args.apply)?;
    match args.format {
        Format::Json => emit_json(&report, false)?,
        Format::Text => emit(&render::adopt(&report))?,
    }
    Ok(exit::OK)
}

fn parse_profile(raw: Option<&str>) -> Result<Option<ProfileId>, CoreError> {
    raw.filter(|s| !s.is_empty()).map(str::parse).transpose()
}

fn run_plan(args: &PlanArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    let profile = parse_profile(args.profile.as_deref())?;
    let report = session.plan(
        profile.as_ref(),
        &args.agent.parse()?,
        ApplyOptions::default(),
    )?;
    match args.format {
        Format::Json => emit_json(&report, false)?,
        Format::Text => emit(&render::plan(&report))?,
    }
    Ok(if report.has_blocked {
        exit::SAFETY
    } else {
        exit::OK
    })
}

fn run_apply(args: &ApplyArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    let profile = parse_profile(args.profile.as_deref())?;
    let report = session.apply(
        profile.as_ref(),
        &args.agent.parse()?,
        ApplyOptions {
            force: args.force,
            allow_symlink: args.allow_symlink,
        },
    )?;
    match args.format {
        Format::Json => emit_json(&report, false)?,
        Format::Text => emit(&render::apply(&report))?,
    }
    Ok(exit::OK)
}

fn run_sync(args: &SyncArgs) -> anyhow::Result<u8> {
    let session = Session::load(Env::from_process()?)?;
    if args.status_only {
        let status = session.sync_status();
        match args.format {
            Format::Json => emit_json(&status, false)?,
            Format::Text => emit(&render::sync_status(&status))?,
        }
        return Ok(exit::OK);
    }
    let result = session.sync(args.no_push, args.message.as_deref())?;
    match args.format {
        Format::Json => emit_json(&result, false)?,
        Format::Text => emit(&render::sync_result(&result))?,
    }
    Ok(exit::OK)
}

fn run_ui(args: &UiArgs) -> anyhow::Result<u8> {
    let env = Env::from_process()?;
    let fallback = if args.project.as_os_str().is_empty() {
        None
    } else {
        std::fs::canonicalize(&args.project).ok()
    };
    cissos_server::run_ui(env, fallback, args.no_open)?;
    Ok(exit::OK)
}

fn run(cli: &Cli) -> anyhow::Result<u8> {
    match &cli.command {
        Command::Inspect(args) => run_inspect(args),
        Command::Check(args) => run_check(args),
        Command::Mcp(args) => {
            let mode = match args.mode {
                McpModeArg::Full => cissos_mcp::McpMode::Full,
                McpModeArg::ReadOnly => cissos_mcp::McpMode::ReadOnly,
                McpModeArg::Core => cissos_mcp::McpMode::Core,
            };
            cissos_mcp::run_stdio_with_mode(mode)?;
            Ok(exit::OK)
        }
        Command::Adopt(args) => run_adopt(args),
        Command::Plan(args) => run_plan(args),
        Command::Apply(args) => run_apply(args),
        Command::Sync(args) => run_sync(args),
        Command::Ui(args) => run_ui(args),
    }
}

fn main() -> ExitCode {
    // clap exits with code 2 on usage errors and 0 for --help / --version.
    let cli = Cli::parse();
    match run(&cli) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("cissos: error: {err:#}");
            let code = err
                .downcast_ref::<CoreError>()
                .map_or(exit::INVALID, CoreError::exit_code);
            ExitCode::from(code)
        }
    }
}
