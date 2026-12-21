# Cissos — Agent Context Manager

Cissos is a local, open-source tool that shows exactly which context files your AI coding agents load (rules, memories, instructions, and skills) and checks them. It covers **Claude Code**, **OpenAI Codex**, and **Gemini Antigravity**, and community agents can be added later.

- **Zero tokens.** Cissos never calls an LLM. Sizes are exact bytes, and token counts are deterministic estimates, always labelled `est_tokens` (`~est.` in text output).
- **Low footprint.** It's a single static binary with no background daemon, and it uses no memory when it isn't running.
- **Safe on cloud-synced folders.** Cissos checks iCloud Drive and OneDrive placeholders through file metadata before opening anything, so it never triggers a download.
- **Read-only in milestone 1.** `inspect`, `check`, and `mcp` never create or modify files.

> Status: **Milestone 1** (core engine, CLI inspector, read-only MCP server). Rendering, `adopt`, `apply`, and `sync` arrive in milestone 2, and the local web UI in milestone 3.

## Install (from source)

```sh
cargo install --path crates/cli
```

You need Rust 1.89 or newer (edition 2024).

## Usage

```sh
# Effective context for every agent in the current project
cissos inspect

# One agent, machine-readable
cissos inspect --agent codex --format json

# Why is this file loaded, shadowed, truncated, or missing?
cissos inspect --agent claude --explain CLAUDE.md

# Loaded adapters, applied patches, and active limits
cissos inspect --list-adapters

# Parity, budget, case-collision, fence, and secret/local-path checks
cissos check            # exits 1 on any error-level finding
cissos check --strict   # warnings fail too

# Read-only MCP server over stdio
cissos mcp
```

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, or all checks passed |
| `1` | Check failure (parity, budget truncation, secret or local path, case collision, corrupt fence) |
| `2` | Invalid arguments, malformed config, manifest, lock, or adapter, or an unsupported `schema_version` |
| `3` | Safety halt (reserved for the write commands in milestone 2; also returned when a required config file is an undownloaded cloud placeholder) |

### MCP server

Register `cissos mcp` as a stdio MCP server in your agent. It exposes four strictly read-only tools: `inspect_context`, `check_context`, `explain_entry`, and `list_adapters`. Each one is annotated `readOnlyHint: true`, `destructiveHint: false`, and `idempotentHint: true`. Every tool returns the same JSON as the matching CLI command (`--format json`, compact projection), and project tools require an absolute `project_path`.

## What each agent loads

Adapters are TOML files embedded in the binary ([`adapters/`](adapters)).

| Agent | Global | Project chain | Conditional, includes, and limits |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/CLAUDE.md`, `~/.claude/rules/**/*.md`, managed policy file | `cwd` up to `$HOME`: `CLAUDE.md`, `.claude/CLAUDE.md`, `CLAUDE.local.md`, plus `.claude/rules/**/*.md`; subdirectory `CLAUDE.md` loads lazily | `paths:` frontmatter makes a rule conditional; `@path` imports up to 5 hops (backslash-escaped spaces work); 40 KiB advisory per-file warning |
| OpenAI Codex | `$CODEX_HOME/AGENTS.override.md`, otherwise `AGENTS.md` (first match only) | Git root down to `cwd`: first match per directory of `AGENTS.override.md`, `AGENTS.md`, then `project_doc_fallback_filenames` | `project_doc_max_bytes` (default 32 KiB) applies across the project chain; global files are exempt |
| Gemini Antigravity | `~/.gemini/config/rules/*.md`, `GEMINI.md` and `AGENTS.md` in `~/.gemini/config` and `~/.gemini` | `cwd` up to the Git root: `GEMINI.md`, `AGENTS.md`, `.agents/{GEMINI,AGENTS}.md`, `.agents/rules/*.md` (plus the legacy `.agent/` and `_agents/` folders) | `trigger:` frontmatter; `@[label](path)` includes; 24,000-byte per-file cap; 20,000 est.-token aggregate rule budget |

Skills (`SKILL.md`) are discovered in each agent's skill directories and reported as `metadata_only`: only their frontmatter counts toward session-start context.

Each entry also reports:

- **Origin:** `central_managed`, `repo_local`, `repo_committed`, or `unmanaged_surprise`
- **Load mode:** `always_on`, `conditional_glob`, `conditional_lazy`, `metadata_only`, `truncated`, `shadowed`, or `demoted_to_pointer`
- **Sync state:** `verified`, `drifted`, `missing`, `unmanaged`, or `cloud_placeholder`

## Configuration (all optional)

If a config file is missing, Cissos uses built-in defaults and never creates the file in milestone 1.

| File | Purpose |
| --- | --- |
| `~/.config/cissos/machine.toml` | Local machine settings: `store_path`, workspace roots, extra homes |
| `<store>/manifest.toml` | Default agents, profiles, budgets, parity, and secret-scan settings |
| `~/.config/cissos/lock.json` | Hashes of rendered targets (written by milestone 2) |
| `~/.config/cissos/adapters.d/*.patch.toml` | Additive adapter patches |

`$XDG_CONFIG_HOME/cissos` replaces `~/.config/cissos` when `XDG_CONFIG_HOME` is set.

### Adapter patches

A patch can only append paths or override numeric limits. If a patch uses any other key, Cissos rejects it, so built-in adapter upgrades never break your setup.

```toml
schema_version = 1
target_agent = "codex"
add_project_files = ["TEAM.md"]
project_total_max_bytes = 65536
```

## Development

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

To enable the privacy pre-commit hook, run `git config core.hooksPath .githooks`. The test suite also scans the repository for secrets and personal paths (`crates/cli/tests/repo_hygiene.rs`).

The workspace has four crates:

| Crate | Role |
| --- | --- |
| `crates/platform` | Isolated, non-hydrating OS probes; the only crate allowed audited `unsafe` (Windows FFI) |
| `crates/core` | All business logic; synchronous, with no async runtime |
| `crates/mcp` | Full-parity stdio MCP server (`rmcp`) that mirrors every GUI capability |
| `crates/cli` | The `cissos` binary |

## License

Copyright © 2026 Dennis Juman. Licensed under the [GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE).
