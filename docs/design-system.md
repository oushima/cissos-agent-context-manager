# Cissos Design System — Halftone Cyan

## Color Tokens

Exact print swatches paired with neutral Antigravity dark obsidian and crisp off-white light backgrounds:

| Token | Hex | Role |
| --- | --- | --- |
| `--ht-white` | `#FFFFFF` | Light mode card surfaces |
| `--ht-mist` | `#EEF6FF` | Ice Mist light subtle surfaces & pill tracks |
| `--ht-pink` | `#FF5CAE` | Halftone Pink — Claude agent, drift/errors, highlight dot |
| `--ht-cyan` | `#00A3D9` | Halftone Cyan — Primary brand accent, Codex agent, active morph pill |
| `--ht-cobalt` | `#0B3D91` | Cobalt Deep — Anchor accent, Antigravity agent (light mode), deep halftone dots |
| `--bg-canvas` (dark) | `#0D0E11` | Antigravity neutral obsidian canvas |
| `--bg-surface` (dark) | `#181B21` | Elevated dark card surfaces |
| `--bg-canvas` (light) | `#F8F9FB` | Slightly off-white light canvas |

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

## Motion & Zero-Gradient Rule

- **Animated Halftone Print:** Procedural 2D `<canvas>` drawing solid rotated (`15°`) circles modulated by layered wave interference — zero CSS or SVG gradients anywhere in `web/src/`.
- **Critically Damped Springs Only:** `motion` springs use `stiffness: 380, damping: 39, mass: 1` (damping ratio ≈ 1.0, zero bounce/overshoot) for shared-element morphing pill indicators, view transitions, node drawer updates, and dialogs.
- **Accessibility:** Honors `prefers-reduced-motion: reduce`, keyboard-only accent focus rings (`#00A3D9`), and `16px` inputs on mobile to avoid iOS Safari auto-zoom.
