# Cissos Design System — Botanical Ivy (κισσός)

## Color Tokens

Anchored directly to *Hedera helix* (Greek **κισσός** / cissos = ivy), paired with pure neutral obsidian dark mode (`#0D0E11` — zero color cast) and crisp off-white light mode (`#F8F9FB`).

| Token | Light | Dark | Role |
| --- | --- | --- | --- |
| `--accent` / `--codex` | `#2E7D55` | `#4BA87A` | Ivy Leaf — primary brand accent, Codex agent, active morph pill |
| `--accent-strong` / `--ht-cobalt` | `#1E4D36` | `#6CC598` | Deep Ivy — anchors, headers, deep halftone leaf shadow |
| `--ht-mist` / `--accent-soft` | `#EAF4EE` | `#17241D` | Fresh Tendril — subtle active surface wash |
| `--claude` / `--err` | `#C2415C` | `#E56B85` | Ivy Berry — Claude agent, drift/errors, destructive actions |
| `--antigravity` | `#3B6E8C` | `#6BA3C4` | Slate Stone — Antigravity agent (the stone wall ivy climbs) |
| `--warn` | `#A16207` | `#E2B44F` | Amber Moss — warnings |
| `--bg-canvas` | `#F8F9FB` | `#0D0E11` | Neutral page canvas |
| `--bg-surface` | `#FFFFFF` | `#141517` | Elevated rounded card surface |
| `--border` / `--border-strong` | `#DFE5E1` / `#C6D0C9` | `#26272B` / `#35373D` | Crisp hairline borders |

## Uniform Sizing & Responsiveness

| Token | Desktop | Touch (`pointer: coarse`) | Used By |
| --- | --- | --- | --- |
| `--h-control` | `40px` | `44px` | Primary/secondary pill buttons, `<select>`, `<input>`, morph tab tracks |
| `--h-control-sm` | `32px` | `36px` | Compact row actions (`Diff`, `Pull`, `Close`) |
| `--h-pill` | `26px` | `26px` | Status badges, stamps, origin chips |
| `--min-btn-w` | `76px` (`64px` sm) | `76px` (`64px` sm) | Prevents sibling button jitter |
| `--r-card` | `24px` | `24px` | Main cards, modals, inspector drawer |
| `--r-inner` | `16px` | `16px` | Nested metadata panels & SVG print frames |
| `--r-pill` | `9999px` | `9999px` | Buttons, inputs, selects, tabs, badges, SVG capsules |

## Mobile-Only Native UI (`< 768px`)

- Floating bottom **Morph Tab Bar** clearing `env(safe-area-inset-bottom, 0px)`
- **Session Flow:** grouped inset cards + slide-up spring bottom sheet inspector
- **Parity Matrix:** stacked entry cards with 44px `Diff` / `Pull` actions (zero horizontal table scroll on iPhone SE)
- **Store Editor:** segmented `Files | Write | Preview` morph control for full-width typing & reading
- **Graph:** edge-to-edge scalable SVG + horizontal tappable node chip strip

## Concentric Curves Rule (Mandatory)

Every element nested inside a rounded shape **must** follow the outer curve:

\[
R_{\text{inner}} = \max(0,\; R_{\text{outer}} - \text{padding})
\]

- **Cards → inner panels:** `24px` card − `8px` pad = `16px` (`--r-inner`); `24px` card − `12px` pad = `12px`.
- **Dropdown menus:** `20px` menu − `6px` pad = `14px` item − `6px` pad = `8px` icon chip.
- **Capsules & pills:** Circular icons/dots inside a pill end-cap sit at the **exact semicircle center** (`cx = x + r`), and trailing text clears the opposite arc by at least `r`.
- **Morph tracks & tab bars:** Full-pill outer track (`9999px`) with uniform padding wraps full-pill indicators and buttons (`9999px`).

## Motion & Zero-Gradient Rule

- **Animated Ivy Print:** Procedural 2D `<canvas>` drawing solid rotated (`15°`) halftone circles in the shape of climbing ivy vines and swaying 3-to-5-lobed leaves — zero CSS or SVG gradients anywhere in `web/src/`.
- **Critically Damped Springs Only:** `motion` springs use `stiffness: 380, damping: 39, mass: 1` (damping ratio ≈ 1.0, zero bounce/overshoot).
- **Accessibility:** Honors `prefers-reduced-motion: reduce`, keyboard-only accent focus rings, and `16px` mobile inputs to avoid iOS Safari auto-zoom.
