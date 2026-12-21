# Cissos Design System — Dionysian Kissos (Κισσός)

## Historical Palette Rationale

In Ancient Greek mythology (*Dionysiaca*, Nonnus), **Kissos** (*Cissos*, Κισσός) was a satyr companion of **Dionysus** transformed into evergreen ivy — paired with **Ampelus** (the grapevine). While leaves carry endurance, the **winter berries** of *Hedera helix* are deep blue-violet plum, and the Dionysian symposium evokes antique claret wine against cool classical stone.

Zero green is used anywhere: pure neutral black/charcoal and pure white/mist carry the entire surface system, accented with **Ivy Berry Plum**, **Dionysian Wine**, and **Aegean Slate**.

| Token | Light | Dark | Role |
| --- | --- | --- | --- |
| `--bg-canvas` | `#FAFAFB` | `#0A0A0B` | Pure neutral page canvas |
| `--bg-surface` | `#FFFFFF` | `#131315` | Elevated rounded card surface |
| `--bg-card-tint` | `#F6F6F8` | `#17171A` | Subtle card header tint |
| `--bg-subtle` | `#F1F1F4` | `#1C1C20` | Track & inset surface |
| `--border` / `--border-strong` | `#E4E4E8` / `#CFCFD6` | `#26262B` / `#36363D` | Crisp neutral hairlines |
| `--accent` / `--codex` | `#5B3E96` | `#9A7FE0` | Ivy Berry Plum — primary accent & Codex |
| `--err` / `--claude` | `#A4284B` | `#E06082` | Dionysian Wine — drift/errors & Claude |
| `--antigravity` | `#3A5878` | `#7BA0C7` | Aegean Slate — Antigravity |
| `--warn` | `#9E6B24` | `#DFB160` | Amphora Ochre — warnings |

## Typography (Self-Hosted Google Variable Fonts & Strict 5-Step Scale)

- **Display / Headings / Brand:** `Bricolage Grotesque Variable`
- **UI, Controls, Numbers (`tabular-nums` via `.num`):** `Instrument Sans Variable`
- **File Names, Paths & Code (`.mono`, optically matched via `font-size-adjust: 0.52`):** `Geist Mono Variable`

Strict 16px-base UI scale (Apple HIG / Material 3 / WCAG 2.2 aligned, `13px` readable floor):

| Token | Size | Usage |
| --- | --- | --- |
| `--text-brand` | `22px` | App brand (`Cissos`) |
| `--text-title` | `20px` | Section `h2` & modal `h3` headings |
| `--text-body` | `16px` | Body copy, paragraphs, empty states, inspector hints (`1.5` line-height) |
| `--text-ui` | `15px` | Primary buttons, tabs, inputs, row titles (weight `500–600`) |
| `--text-meta` | `14px` | Table stats, compact buttons (`36px` / `40px` touch), sublabels |
| `--text-caption` | `13px` | Uppercase table headers, stamps, static status badges (`30px` / `32px` touch) |

## Concentric Curves Rule (Mandatory)

Every element nested inside a rounded shape **must** follow the outer curve:

$$R_{\text{inner}} = \max(0,\; R_{\text{outer}} - \text{padding})$$

- **Cards → inner panels:** `24px` card − `8px` pad = `16px`; `24px` card − `12px` pad = `12px`.
- **Dropdown menus:** `20px` menu − `6px` pad = `14px` item − `6px` pad = `8px` icon chip.
- **Capsules & pills:** Dots inside a pill end-cap sit at the exact semicircle center (`cx = x + r`), with matching right-edge clearance.
- **Dynamic Symmetric Fit (No Empty Voids):** Never hardcode oversized fixed widths on capsules or pills sized for the longest label. Size capsules dynamically to their rendered label + sublabel (plus mirrored left/right end-cap clearance), and clip or truncate long inner metadata so it never collides with trailing values.
- **Contrast Tokens:** Always pair filled accent/status backgrounds with `--accent-text` / `--err-text` (never hardcoded `#FFFFFF`) so contrast remains crisp in both Light and Dark themes.
- **Custom menus:** Every dropdown/select uses Cissos's custom animated menu (`motion` spring enter & exit) on desktop/tablet (`>= 768px`) and custom spring bottom sheets on mobile (`< 768px`) — never native `<select>` menus.

## Full GUI Self-Service & Cross-Device Rule (Mandatory)

- **100% doable from the GUI:** Every workflow (switching/creating profiles, connecting a Git sync remote, adopting existing agent rules, editing, planning, applying, inspecting, and exploring the 3D graph) must be completable directly inside the app — **never** instruct users to edit `manifest.toml` or run CLI commands.
- **Dedicated responsive components across all devices:**
  - **Mobile (`< 768px`):** custom slide-up bottom sheets (`ActionSheet`, `ChatMobileSheet`), floating scrubbable bottom navbar (`MobileTabBar`), safe-area insets, and `44px` touch targets.
  - **Tablet (`768px–1023px`) & Desktop (`>= 1024px`):** custom animated concentric menus (`ThemeMenu`, `ProfileMenu`, `SelectMenu`) and centered rounded dialogs (`ActionSheet`) with critically damped `motion` springs on both enter and exit.

## Motion & Zero-Gradient Rule

- **Event-Driven Updates (Zero Polling):** `GET /api/events` SSE backed by native OS filesystem watchers (`notify`) with 250ms debounce.
- **Animated Ivy Print:** Procedural 2D `<canvas>` drawing solid rotated (`15°`) halftone dots — zero CSS or SVG gradients anywhere in `web/src/`.
- **Critically Damped Springs Only:** `stiffness: 380–400, damping: 39–40, mass: 1` (`bounce: 0`).
