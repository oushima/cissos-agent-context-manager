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
    AgentSelection, CheckRequest, CoreError, Env, ExplainRequest, InspectRequest, ProjectPath,
    Session, exit,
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
    /// Serve the read-only MCP server over stdio (no logs on stdout).
    Mcp,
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

fn run(cli: &Cli) -> anyhow::Result<u8> {
    match &cli.command {
        Command::Inspect(args) => run_inspect(args),
        Command::Check(args) => run_check(args),
        Command::Mcp => {
            cissos_mcp::run_stdio()?;
            Ok(exit::OK)
        }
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
