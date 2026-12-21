# Cissos Project Rules

## Localization & Native Copy (Standing Rule)
- **Supported locales:** `auto` (browser detection via `navigator.languages` / `navigator.language`, fallback `en-US`), **English (US)** (`en-US`), **Dutch** (`nl`), and **Japanese** (`ja`).
- **Native copy only — NEVER translate literally:** Every string in `web/src/lib/i18n.svelte.ts` must be written idiomatically as a native speaker authoring a polished desktop/mobile app from scratch. Avoid stiff word-for-word phrasing, machine-translation artifacts, and unnecessary jargon.
- **Keep technical accuracy accessible:** Show plain-English (or native-language) labels in the UI and preserve exact internal identifiers (`always_on`, `drifted`, `unmanaged`, etc.) inside hover tooltips when helpful.
- **Flags:** Always render crisp vector SVG flags (`web/src/components/FlagIcon.svelte`) — never emoji flags.
- **Parity on every UI change:** Whenever adding or editing user-facing UI text in `web/src/`, add keys for all three locales (`en-US`, `nl`, `ja`) in the same commit.
- **Persistence:** Store the selected language preference in IndexedDB (`WorkspacePrefs.language`).

## Visual & Engineering Guardrails
- Keep repo 100% open-source clean (no personal paths, tokens, or secrets). Run `./scripts/privacy-check.sh` before finishing.
- Enforce concentric corner radii (`R_outer = R_inner + padding + 1px border`) across sheets, cards, and dropdown menus.
- Maintain uniform icon proportions (`15px` minimum floor, `16–18px` in buttons/tabs/inputs, optical scaling for heterogeneous brand marks).
- Primary UI accent is monochrome: tint of black (`#18181b`, `#ffffff` text) in light mode and inverted tint of white (`#f4f4f5`, `#0a0a0b` text) in dark mode. Semantic states stay standard Apple HIG colors (`--info` blue, `--ok` green, `--warn` yellow/amber, `--err` red); agent data series use each agent's primary brand color (`--claude`, `--codex`, `--antigravity`).
- Never end input placeholders with `...` or `…`.

## GUI ↔ MCP Parity & Microsoft Rust Guidelines (Standing Rule)
- **Strict 1:1 GUI ↔ MCP Parity:** The GUI/HTTP server (`web/` + `crates/server`) and the MCP server (`crates/mcp`) MUST always support the exact same capabilities, actions, parameters, and data. Whenever you add, edit, or remove any feature in one, update the other in the same change and verify both with automated tests before finishing.
- **Microsoft Rust Guidelines:** All Rust code in `crates/mcp` (and the workspace) follows the Microsoft Rust Guidelines throughout (`unsafe_code = "forbid"`, `clippy::all = "deny"`, `clippy::pedantic = "warn"`, `unwrap_used`/`expect_used`/`panic` denied, typed errors, doc comments with `# Errors`).
- **Use Cissos MCP First:** Whenever the user asks you to perform Cissos operations on their machine or projects, always use the installed `cissos` MCP server.

## Copyright & License
- **Copyright:** `Copyright © 2026 Dennis Juman`
- **License:** GNU Affero General Public License v3.0 (`AGPL-3.0-only`).
