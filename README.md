<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cissos-icon-dark-master.png" />
  <source media="(prefers-color-scheme: light)" srcset="assets/cissos-icon-light-master.png" />
  <img src="assets/cissos-icon-light-master.png" alt="Cissos icon" width="96" height="96" />
</picture>

# Cissos

**Local-first context manager for AI coding agents.**

Inspect, audit, edit, sync, and chat across **Claude Code**, **OpenAI Codex**, and **Gemini Antigravity** — from one hardened local web UI, CLI, or 37-tool MCP server.

<p>
  <img src="https://img.shields.io/badge/Rust-1.89%2B-18181b?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.89+" />
  <img src="https://img.shields.io/badge/Svelte-5-18181b?style=flat-square&logo=svelte&logoColor=white" alt="Svelte 5" />
  <img src="https://img.shields.io/badge/MCP-37%20tools-18181b?style=flat-square" alt="37 MCP tools" />
  <img src="https://img.shields.io/badge/i18n-EN%20%C2%B7%20NL%20%C2%B7%20JA-18181b?style=flat-square" alt="English, Dutch, Japanese" />
  <img src="https://img.shields.io/badge/License-AGPL--3.0-18181b?style=flat-square" alt="AGPL-3.0-only" />
</p>

[Quick Start](#quick-start) · [Screenshots](#screenshots) · [CLI & MCP](#cli-reference) · [Architecture](#architecture) · [Security](#security--privacy)

</div>

<br />

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/flow-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/screenshots/flow-light.png" />
    <img src="assets/screenshots/flow-light.png" alt="Cissos Session Flow view showing loaded rules, skills, and token budgets per agent" width="100%" />
  </picture>
</p>

---

## Why Cissos?

AI coding agents load rules, instructions, memories, and skills from a dozen overlapping global and project files. It is easy to lose track of what is actually loaded, drift between agents, silently truncate a rule file, or accidentally leak a local path or secret.

**Cissos gives you one source of truth** with full parity across the browser UI, terminal CLI, and stdio MCP server:

- **Zero tokens to inspect.** Discovery, hashing, and deterministic `est_tokens` sizing run locally without calling an LLM.
- **Exact 1:1 GUI ↔ MCP parity.** Every workflow in the web interface maps directly to one of 37 typed MCP tools.
- **Built-in Agent Chat.** Run tasks with Antigravity, Claude Code, or Codex directly inside the UI — with live streaming, thinking/tool accordions, image attachments, queue/steer follow-ups, background-surviving runs, and saved history.
- **Safe on cloud-synced folders.** Probes iCloud Drive and OneDrive placeholders via OS metadata before opening files so it never triggers downloads.
- **Anti-clobber & recoverable.** Atomic writes under `state.lock`, timestamped backups with in-app preview and bulk delete, and secret-gated Git sync.
- **Native localization & responsive design.** Idiomatic copy in **English (US)**, **Dutch**, and **Japanese** with browser auto-detection, installable PWA support, light/dark/auto themes, and spring-animated mobile bottom sheets.

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="assets/screenshots/graph-light.png" alt="Context Overlap Explorer UpSet plot" />
      <br />
      <sub><strong>Context Overlap Explorer</strong> — UpSet plot &amp; Venn diagram showing shared vs. unique rules, source attribution, and safe bulk delete.</sub>
    </td>
    <td width="50%" align="center">
      <img src="assets/screenshots/parity-light.png" alt="Agent Parity & Drift matrix" />
      <br />
      <sub><strong>Parity &amp; Drift Matrix</strong> — Side-by-side comparison across Claude Code, OpenAI Codex, and Gemini Antigravity with plan, apply, diff, and one-click chat actions.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="assets/screenshots/editor-light.png" alt="Central Store Markdown editor with live sanitized preview" />
      <br />
      <sub><strong>Central Store Editor</strong> — Edit agent-agnostic Markdown rules with live sanitized preview, word/token counts, adopt workflow, and secret-gated Git sync.</sub>
    </td>
    <td width="50%" align="center">
      <img src="assets/screenshots/chat-light.png" alt="Built-in Agent Chat drawer" />
      <br />
      <sub><strong>Built-in Agent Chat</strong> — Pick provider, model, effort, and permissions; stream live output, attach screenshots, queue/steer follow-ups, and manage saved threads.</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="assets/screenshots/mobile-flow.png" alt="Cissos mobile interface with bottom tab dock and concentric cards" width="280" />
  <br />
  <sub><strong>Mobile-first PWA</strong> — Floating 5-tab dock, swipeable pill strips with live edge fades, concentric corner alignment, and custom spring bottom sheets.</sub>
</p>

---

## Quick Start

### Prerequisites

- **Rust 1.89+** (edition 2024)
- **Node.js 22+** (only needed when rebuilding `web/`)

### Install from source

```sh
cargo install --path crates/cli
```

### Launch the local web UI

```sh
cissos ui
```

Cissos starts a hardened loopback server on `127.0.0.1` (random port), protects every API route with a per-session auth token, Host/CSRF checks, and live SSE filesystem updates (`GET /api/events`). Use `--no-open` to print the authenticated URL without opening a browser, or `--project <PATH>` to pick the initial workspace.

### Build the frontend (development)

```sh
cd web
npm install
npm run build      # runs svelte-check --threshold error && vite build
```

For LAN mobile testing with automatic Rust rebuilds and Vite HMR:

```sh
npm run dev:lan
```

---

## CLI Reference

```sh
# Effective context for every agent in the current project
cissos inspect

# One agent, machine-readable JSON
cissos inspect --agent codex --format json

# Explain why a file is loaded, shadowed, truncated, or missing
cissos inspect --agent claude --explain CLAUDE.md

# Loaded adapters, applied patches, and active limits
cissos inspect --list-adapters

# Parity, budget, case-collision, fence, and secret/local-path checks
cissos check            # exits 1 on any error-level finding
cissos check --strict   # warnings fail too

# Import unmanaged global rules/skills into the central store (dry-run by default)
cissos adopt
cissos adopt --apply

# Preview and apply the central store to agent targets atomically
cissos plan
cissos apply

# Secret-gated decoupled Git sync for the central store
cissos sync --status-only
cissos sync

# Launch the hardened localhost web UI
cissos ui

# Run the full-parity stdio MCP server
cissos mcp
```

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, or all checks passed |
| `1` | Check failure (parity, budget truncation, secret or local path, case collision, corrupt fence) |
| `2` | Invalid arguments, malformed config, manifest, lock, or adapter, or unsupported `schema_version` |
| `3` | Safety halt (lock contention, blocked plan, or undownloaded cloud placeholder) |

---

## MCP Server (37 Tools)

Register `cissos mcp` as a stdio MCP server in Claude Code, OpenAI Codex, or Gemini Antigravity:

```json
{
  "mcpServers": {
    "cissos": {
      "command": "cissos",
      "args": ["mcp"]
    }
  }
}
```

All 20 read-only tools are annotated with `readOnlyHint: true`, `destructiveHint: false`, and `idempotentHint: true`. Project and file tools require absolute paths and reject traversal attempts.

<details>
<summary><strong>View all 37 MCP tools</strong></summary>

| Category | Tools |
| --- | --- |
| **Discovery & Inspection** | `list_projects`, `list_adapters`, `list_profiles`, `inspect_context`, `check_context`, `explain_entry`, `diff_entry`, `preview_markdown` |
| **Store & Context Files** | `read_store_file`, `write_store_file`, `read_context_file`, `write_context_file`, `delete_context_entries`, `set_entry_source` |
| **History & Snapshots** | `list_context_history`, `read_context_snapshot`, `restore_context_snapshot` |
| **Backups** | `list_backups`, `read_backup_file`, `delete_backups` |
| **Sync & Lifecycle** | `create_profile`, `adopt_rules`, `plan_changes`, `apply_changes`, `pull_entry`, `sync_status`, `configure_sync_remote`, `sync_store` |
| **Built-in Agent Chat** | `list_chat_providers`, `get_chat_prefs`, `set_chat_prefs`, `list_chats`, `get_chat`, `archive_chat`, `delete_chat`, `delete_all_chats`, `run_chat_prompt` |

</details>

---

## What Each Agent Loads

Built-in adapters are embedded in the binary from [`adapters/`](adapters).

| Agent | Global | Project Chain | Conditional, Includes & Limits |
| --- | --- | --- | --- |
| **Claude Code** | `~/.claude/CLAUDE.md`, `~/.claude/rules/**/*.md`, managed policy file | `cwd` up to `$HOME`: `CLAUDE.md`, `.claude/CLAUDE.md`, `CLAUDE.local.md`, `.claude/rules/**/*.md` (subdirectories lazy) | `paths:` frontmatter; `@path` imports up to 5 hops; 40 KiB advisory warning |
| **OpenAI Codex** | `$CODEX_HOME/AGENTS.override.md`, else `AGENTS.md` | Git root down to `cwd`: first match per directory of `AGENTS.override.md`, `AGENTS.md`, fallbacks | `project_doc_max_bytes` (default 32 KiB) across the project chain |
| **Gemini Antigravity** | `~/.gemini/config/rules/*.md`, `GEMINI.md`, `AGENTS.md` in `~/.gemini/config` and `~/.gemini` | `cwd` up to Git root: `GEMINI.md`, `AGENTS.md`, `.agents/{GEMINI,AGENTS}.md`, `.agents/rules/*.md` | `trigger:` frontmatter; `@[label](path)` includes; 24,000-byte per-file cap; 20,000 est.-token rule budget |

Skills (`SKILL.md`) are reported as `metadata_only` so only frontmatter counts toward session-start context. Each entry also tracks its **origin** (`central_managed`, `repo_local`, `repo_committed`, `unmanaged_surprise`), **load mode**, **sync state**, and **source attribution** (`custom`, `apple`, `anthropic`, `openai`, `google`, `plugin`, or `third_party`).

### Adapter Patches

Extend built-in adapters safely without editing source files by adding `~/.config/cissos/adapters.d/<name>.patch.toml`. See [`docs/adapters.md`](docs/adapters.md) for the schema and guardrails.

```toml
schema_version = 1
target_agent = "codex"
add_project_files = ["TEAM.md"]
project_total_max_bytes = 65536
```

---

## Configuration

All configuration files are optional and live under `~/.config/cissos` (or `$XDG_CONFIG_HOME/cissos`).

| File | Purpose |
| --- | --- |
| `machine.toml` | Local machine settings: `store_path`, workspace roots, extra homes |
| `<store>/manifest.toml` | Agents, profiles, budgets, parity rules, and secret-scan settings |
| `lock.json` | Content hashes of rendered targets managed by `apply` |
| `adapters.d/*.patch.toml` | Additive adapter patches (unknown keys rejected) |
| `backups/` | Timestamped backup sets created before destructive operations |
| `chats/` & `chat-attachments/` | Local Agent Chat threads, preferences, and pasted image attachments |

---

## Architecture

| Path | Role |
| --- | --- |
| `crates/platform` | Isolated, non-hydrating OS probes; the only crate permitted audited `unsafe` (Windows FFI) |
| `crates/core` | Synchronous engine: discovery, hashing, budgets, checks, backups, history, attribution, sync, chat |
| `crates/mcp` | Full-parity 37-tool stdio MCP server built with `rmcp` |
| `crates/server` | Hardened Axum localhost API, SSE filesystem watcher, detached chat runs, embedded `web/dist` |
| `crates/cli` | The `cissos` binary (argument parsing, text/JSON rendering, command dispatch) |
| `web/` | Svelte 5 + Tailwind v4 + Motion SPA & installable PWA (`en-US`, `nl`, `ja`) |
| `adapters/` | Built-in TOML agent adapters embedded at compile time |

See [`docs/design-system.md`](docs/design-system.md) for typography, spacing, and concentric geometry tokens.

---

## Security & Privacy

- **Local-first by design.** No telemetry, no analytics, no remote accounts, and zero background daemons.
- **Strict Rust lints.** `unsafe_code = "forbid"` (outside audited Windows probes in `crates/platform`), `clippy::all = "deny"`, `clippy::pedantic = "warn"`, and `unwrap_used` / `expect_used` / `panic` denied across the workspace.
- **Hardened local HTTP server.** Loopback-only binding, constant-time session token verification, Host & Origin/CSRF guards, strict path allowlists, symlink refusal, and `ammonia`-sanitized Markdown previews.
- **Automated secret & path hygiene.** Every commit can be gated with:
  ```sh
  git config core.hooksPath .githooks
  ./scripts/privacy-check.sh --all
  ```
  The test suite also enforces repository cleanliness via `crates/cli/tests/repo_hygiene.rs`.

---

## Development

```sh
# Rust formatting, strict linting, and full test suite
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Frontend type-check and production build
npm --prefix web run build

# Repository privacy scan
./scripts/privacy-check.sh --all
```

---

## License

Copyright © 2026 Dennis Juman. Licensed under the [GNU Affero General Public License v3.0 (AGPL-3.0-only)](LICENSE).
