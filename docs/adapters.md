# Authoring Adapters & Patches

Cissos ships built-in adapters in [`adapters/`](../adapters) for:

- `claude` — Claude Code
- `codex` — OpenAI Codex
- `antigravity` — Gemini Antigravity

Adapters are embedded into the `cissos` binary at compile time via `include_str!`.

## Extending a Built-In Adapter (Recommended)

Do not edit built-in adapter files directly. Instead, create an additive patch in `~/.config/cissos/adapters.d/<name>.patch.toml`:

```toml
schema_version = 1
target_agent = "codex"

# Append extra filenames or skill directories:
add_global_files = []
add_project_files = ["TEAM.md"]
add_global_skill_dirs = []
add_project_skill_dirs = [".team/skills"]

# Optionally override numeric limits:
per_file_max_bytes = 0
project_total_max_bytes = 65536
```

### Guardrails

- Patches **must** declare `schema_version = 1` and a known `target_agent`.
- Unknown keys and full-file replacements are rejected (exit code `2`) so upgrades to built-in adapters never break user setups.
- Patches apply in lexicographic filename order (`10-team.patch.toml` before `20-local.patch.toml`).

## Adding a New Built-In Adapter

1. Add `adapters/<id>.toml` following schema version `1` (see `adapters/codex.toml` as a clean template).
2. Register the file in the `BUILTIN` array in `crates/core/src/adapter.rs`.
3. Add a resolver integration test in `crates/core/tests/` verifying precedence, budgets, includes, and skill discovery.
4. Run:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Path Conventions

- `"~/foo"` expands relative to the user's home directory.
- `"foo"` expands relative to the agent home (`$<home_env>` when set, else `~/<default_home_subdir>`).
- `system_files` and `system_dirs` hold OS-specific absolute read-only paths and can be re-rooted via `CISSOS_SYSTEM_ROOT` for sandboxed tests.
