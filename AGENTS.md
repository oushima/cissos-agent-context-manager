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
- Primary UI accent is Apple Blue (`#007AFF`); agent data series use each agent's primary brand color (`--claude`, `--codex`, `--antigravity`).
- Never end input placeholders with `...` or `…`.
