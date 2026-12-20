<script lang="ts">
  import { onMount } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    /** Pause the continuous loop. */
    paused?: boolean;
    /** Optional callback receiving normalized 0..1 loop phase. */
    onPhase?: (phase: number) => void;
    /** Height CSS class. */
    heightClass?: string;
    /** Full-viewport subtle ambient background mode. */
    background?: boolean;
  }

  let { paused = false, onPhase, heightClass = 'h-full', background = true }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let width = 0;
  let height = 0;
  let dpr = 1;
  let rafId = 0;
  let startTime = 0;
  let lastPhase = 0;
  // Seamless 28-second C∞ periodic loop: every harmonic uses an integer multiple of t = phase * 2π.
  const LOOP_MS = 28_000;

  interface GridPoint {
    x: number;
    y: number;
  }

  interface LeafGeom {
    cx: number;
    cy: number;
    size: number;
    angle: number;
    vx: number;
    vy: number;
    rBound2: number;
    wineTint: boolean;
  }

  interface SpiralGeom {
    cx: number;
    cy: number;
    scale: number;
    rot: number;
    handed: number;
    berries: Array<{ x: number; y: number; r: number; wine: boolean }>;
  }

  interface LeafSpec {
    u: number;
    side: number;
    scale: number;
    tilt: number;
    /** Integer phase multiplier is kept constant; offset shifts position only. */
    phaseOffset: number;
    wineTint: boolean;
  }

  // Three-layer botanical composition: primary rising vine, crossing tendril vine, lower corner garland.
  const VINE_SPECS: Array<{
    baseY: (u: number, h: number) => number;
    amp: number;
    freq: number;
    dir: number;
    leaves: LeafSpec[];
  }> = [
    {
      baseY: (u, h) => h * (0.94 - u * 0.84),
      amp: 0.085,
      freq: 2.1,
      dir: 1,
      leaves: [
        { u: 0.08, side: -1, scale: 0.14, tilt: -0.62, phaseOffset: 0.2, wineTint: false },
        { u: 0.2, side: 1, scale: 0.165, tilt: 0.56, phaseOffset: 1.4, wineTint: true },
        { u: 0.34, side: -1, scale: 0.185, tilt: -0.44, phaseOffset: 2.5, wineTint: false },
        { u: 0.49, side: 1, scale: 0.17, tilt: 0.64, phaseOffset: 3.7, wineTint: true },
        { u: 0.64, side: -1, scale: 0.155, tilt: -0.52, phaseOffset: 4.8, wineTint: false },
        { u: 0.79, side: 1, scale: 0.14, tilt: 0.48, phaseOffset: 5.5, wineTint: true },
        { u: 0.92, side: -1, scale: 0.115, tilt: -0.4, phaseOffset: 0.9, wineTint: false },
      ],
    },
    {
      baseY: (u, h) => h * (0.1 + u * 0.74),
      amp: 0.072,
      freq: 2.4,
      dir: -1,
      leaves: [
        { u: 0.14, side: 1, scale: 0.13, tilt: 0.72, phaseOffset: 0.7, wineTint: true },
        { u: 0.31, side: -1, scale: 0.15, tilt: -0.68, phaseOffset: 2.1, wineTint: false },
        { u: 0.46, side: 1, scale: 0.135, tilt: 0.55, phaseOffset: 3.2, wineTint: false },
        { u: 0.62, side: -1, scale: 0.145, tilt: -0.58, phaseOffset: 4.4, wineTint: true },
        { u: 0.77, side: 1, scale: 0.13, tilt: 0.52, phaseOffset: 5.2, wineTint: false },
        { u: 0.9, side: -1, scale: 0.115, tilt: -0.6, phaseOffset: 1.8, wineTint: true },
      ],
    },
    {
      baseY: (u, h) => h * (0.52 + Math.sin(u * Math.PI * 1.4) * 0.24),
      amp: 0.055,
      freq: 3.0,
      dir: 1,
      leaves: [
        { u: 0.22, side: -1, scale: 0.11, tilt: -0.5, phaseOffset: 1.1, wineTint: true },
        { u: 0.52, side: 1, scale: 0.125, tilt: 0.46, phaseOffset: 2.9, wineTint: false },
        { u: 0.83, side: -1, scale: 0.115, tilt: -0.54, phaseOffset: 4.6, wineTint: true },
      ],
    },
  ];

  // Precomputed rotated print-screen grids (rebuilt only on resize for 60fps efficiency).
  let baseGrid: GridPoint[] = [];
  let primaryGrid: GridPoint[] = [];
  let overprintGrid: GridPoint[] = [];
  let baseSpacing = 18;
  let primarySpacing = 12;
  let overprintSpacing = 15;

  function buildRotatedGrid(angleDeg: number, spacing: number, pad: number): GridPoint[] {
    const rad = (angleDeg * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    const cx0 = width * 0.5;
    const cy0 = height * 0.5;
    const diag = Math.hypot(width, height) * 0.56 + pad;
    const cols = Math.ceil(diag / spacing);
    const rows = Math.ceil(diag / spacing);
    const pts: GridPoint[] = [];
    for (let r = -rows; r <= rows; r++) {
      const gy = r * spacing;
      for (let c = -cols; c <= cols; c++) {
        const gx = c * spacing;
        const x = cx0 + gx * cos - gy * sin;
        const y = cy0 + gx * sin + gy * cos;
        if (x >= -pad && x <= width + pad && y >= -pad && y <= height + pad) {
          pts.push({ x, y });
        }
      }
    }
    return pts;
  }

  function rebuildGrids() {
    const narrow = width < 640;
    baseSpacing = narrow ? 17 : 20;
    primarySpacing = background ? (narrow ? 11.5 : 12.5) : 9.5;
    overprintSpacing = narrow ? 14 : 15.5;

    // Classic multi-angle risograph screen separation: 45° / 15° / 75°.
    baseGrid = buildRotatedGrid(45, baseSpacing, baseSpacing);
    primaryGrid = buildRotatedGrid(15, primarySpacing, primarySpacing);
    overprintGrid = buildRotatedGrid(75, overprintSpacing, overprintSpacing);
  }

  function isDarkMode(): boolean {
    const attr = document.documentElement.dataset.theme;
    if (attr === 'dark') return true;
    if (attr === 'light') return false;
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  /**
   * Five-lobed Hedera helix (Greek κισσός) silhouette with central & lateral veins.
   * Returns 0..1 sculpted ink density.
   */
  function ivyLeafDensity(px: number, py: number, leaf: LeafGeom): number {
    const dx = px - leaf.cx;
    const dy = py - leaf.cy;
    const d2 = dx * dx + dy * dy;
    if (d2 > leaf.rBound2) return 0;

    const inv = 1 / leaf.size;
    const cos = Math.cos(-leaf.angle);
    const sin = Math.sin(-leaf.angle);
    const lx = (dx * cos - dy * sin) * inv;
    const ly = (dx * sin + dy * cos) * inv;
    const r = Math.hypot(lx, ly);
    const theta = Math.atan2(ly, lx);

    const apical = 0.46 * Math.pow(Math.max(0, Math.cos(theta)), 3.1);
    const lateral =
      0.34 * Math.pow(Math.max(0, Math.cos((theta - Math.PI * 0.37) * 1.42)), 3.8) +
      0.34 * Math.pow(Math.max(0, Math.cos((theta + Math.PI * 0.37) * 1.42)), 3.8);
    const basal =
      0.18 * Math.pow(Math.max(0, Math.cos(theta - Math.PI * 0.8)), 2.8) +
      0.18 * Math.pow(Math.max(0, Math.cos(theta + Math.PI * 0.8)), 2.8);
    const boundary = 0.36 + apical + lateral + basal;

    const inside = boundary - r;
    if (inside <= 0) return 0;

    // Fine palmate venation (midrib + two lateral veins) carved into the halftone dots.
    const midrib = Math.min(1, Math.abs(ly) / 0.055);
    const latVein1 = Math.min(1, Math.abs(ly - lx * 0.62) / 0.048);
    const latVein2 = Math.min(1, Math.abs(ly + lx * 0.62) / 0.048);
    const vein = Math.min(midrib, lx > -0.1 ? Math.min(latVein1, latVein2) : 1);
    const rim = Math.min(1, inside / 0.44);
    return rim * (0.64 + 0.36 * vein);
  }

  /**
   * Sculpted Cissos spiral tendril (echoes the C-shaped coiled app emblem) cradling 3 berries.
   * Returns [tendrilDensity, berryDensity, isWineBerry].
   */
  function spiralMotifDensity(px: number, py: number, s: SpiralGeom): [number, number, boolean] {
    const dx = px - s.cx;
    const dy = py - s.cy;
    const maxR = s.scale * 1.38;
    if (dx * dx + dy * dy > maxR * maxR) return [0, 0, false];

    // Berry cluster (3 Dionysian ivy berries nestled inside the coil).
    let berryD = 0;
    let wineHit = false;
    for (const b of s.berries) {
      const bd = Math.hypot(px - b.x, py - b.y);
      if (bd < b.r) {
        const d = Math.pow(1 - bd / b.r, 0.55);
        if (d > berryD) {
          berryD = d;
          wineHit = b.wine;
        }
      }
    }

    // Rotate into local tendril coordinates.
    const cos = Math.cos(-s.rot);
    const sin = Math.sin(-s.rot);
    const lx = (dx * cos - dy * sin) / s.scale;
    const ly = ((dx * sin + dy * cos) / s.scale) * s.handed;
    const r = Math.hypot(lx, ly);
    if (r < 0.04 || r > 1.24) return [0, berryD, wineHit];

    const theta = Math.atan2(ly, lx);
    // Evaluate logarithmic coil distance across two turns (1.85π..0.08π).
    let minStroke = 99;
    for (let turn = 0; turn < 2; turn++) {
      const a = theta + turn * Math.PI * 2;
      if (a < -0.4 || a > Math.PI * 3.1) continue;
      // Tight inward spiral curve tapering gracefully like an engraving stroke.
      const sr = 0.98 * Math.exp(-a * 0.215);
      const thickness = 0.145 * Math.max(0.28, 1 - a / (Math.PI * 3.4));
      const d = Math.abs(r - sr) / thickness;
      if (d < minStroke) minStroke = d;
    }

    const tendrilD = minStroke < 1 ? Math.pow(1 - minStroke, 0.7) : 0;
    return [tendrilD, berryD, wineHit];
  }

  function vineYAt(spec: (typeof VINE_SPECS)[number], u: number, t: number): number {
    // Strictly integer harmonics of t (1*t and -2*t) so frame(0) === frame(1) seamlessly.
    const wave1 = Math.sin(u * Math.PI * spec.freq + spec.dir * t);
    const wave2 = Math.cos(u * Math.PI * (spec.freq * 1.7) - spec.dir * 2 * t) * 0.34;
    return spec.baseY(u, height) + (wave1 + wave2) * (height * spec.amp);
  }

  /**
   * Multi-screen procedural halftone print of Dionysian κισσός (Cissos / ivy).
   * ZERO gradients — draws only crisp solid circles across 45° / 15° / 75° print screens.
   */
  function drawFrame(phase: number) {
    if (!canvasEl || width === 0 || height === 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dark = isDarkMode();
    const t = phase * Math.PI * 2;
    const minDim = Math.min(width, height);
    const invW = 1 / (width + 120);

    // Flat pure-neutral canvas backdrop (zero gradients).
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? '#0A0A0B' : '#FAFAFB';
    ctx.fillRect(0, 0, width, height);

    // ─── Layer 0: Architectural 45° ambient wave screen (seamless drifting moiré) ───
    const baseMaxR = baseSpacing * 0.23;
    const driftX = Math.cos(t) * 0.9;
    const driftY = Math.sin(t) * 0.9;
    ctx.fillStyle = dark ? '#18181D' : '#ECECF1';
    ctx.beginPath();
    for (let i = 0; i < baseGrid.length; i++) {
      const p = baseGrid[i];
      const nx = (p.x / width) * Math.PI * 2;
      const ny = (p.y / height) * Math.PI * 2;
      const w =
        0.5 +
        0.26 * Math.sin(nx * 1.5 + ny + t + driftX) +
        0.24 * Math.cos(nx - ny * 1.5 - 2 * t + driftY);
      const rad = baseMaxR * (0.3 + 0.7 * w);
      if (rad < 0.7) continue;
      ctx.moveTo(p.x + rad, p.y);
      ctx.arc(p.x, p.y, rad, 0, Math.PI * 2);
    }
    ctx.fill();

    // ─── Precompute vine leaves & Cissos emblem spirals for this frame ───
    const leaves: LeafGeom[] = [];
    for (const spec of VINE_SPECS) {
      for (const l of spec.leaves) {
        const vx = l.u * (width + 120) - 60;
        const vy = vineYAt(spec, l.u, t);
        const vx2 = (l.u + 0.015) * (width + 120) - 60;
        const vy2 = vineYAt(spec, l.u + 0.015, t);
        const tang = Math.atan2(vy2 - vy, vx2 - vx);
        // Integer harmonics only (1*t, 2*t) for seamless continuous motion.
        const sway =
          Math.sin(t + l.phaseOffset) * 0.085 +
          Math.cos(2 * t - l.phaseOffset) * 0.025;
        const size = Math.max(52, minDim * l.scale);
        const normAngle = tang + l.side * (Math.PI * 0.44);
        const dist = size * 0.62;
        const cx = vx + Math.cos(normAngle) * dist;
        const cy = vy + Math.sin(normAngle) * dist;
        const rBound = size * 1.15;
        leaves.push({
          cx,
          cy,
          size,
          angle: tang + l.tilt + sway,
          vx,
          vy,
          rBound2: rBound * rBound,
          wineTint: l.wineTint,
        });
      }
    }

    // Two grand sculpted Cissos spirals echoing the app icon (top-right & bottom-left corners)
    // drifting smoothly along tiny closed circles (cos t, sin t) so the loop is seamless.
    const spiralScale = Math.max(105, Math.min(255, minDim * 0.27));
    const spiralSpecs: Array<{
      bx: number;
      by: number;
      scale: number;
      rot: number;
      handed: number;
      dir: number;
    }> = [
      {
        bx: width * 0.82 + Math.cos(t) * 18,
        by: height * 0.28 + Math.sin(t) * 14,
        scale: spiralScale,
        rot: -0.35 + Math.sin(t) * 0.14,
        handed: 1,
        dir: 1,
      },
      {
        bx: width * 0.17 + Math.cos(-t + 1.2) * 16,
        by: height * 0.72 + Math.sin(-t + 1.2) * 14,
        scale: spiralScale * 0.88,
        rot: 2.55 + Math.cos(t) * 0.16,
        handed: -1,
        dir: -1,
      },
    ];

    const spirals: SpiralGeom[] = spiralSpecs.map((sp) => {
      const bR = sp.scale * 0.125;
      const cosR = Math.cos(sp.rot);
      const sinR = Math.sin(sp.rot);
      const mkBerry = (lx: number, ly: number, wine: boolean) => {
        const pyLocal = ly * sp.handed;
        const bx = sp.bx + (lx * cosR - pyLocal * sinR) * sp.scale;
        const by = sp.by + (lx * sinR + pyLocal * cosR) * sp.scale;
        return { x: bx, y: by, r: bR * (wine ? 1.12 : 0.96), wine };
      };
      return {
        cx: sp.bx,
        cy: sp.by,
        scale: sp.scale,
        rot: sp.rot,
        handed: sp.handed,
        berries: [
          mkBerry(-0.18, 0.08, false),
          mkBerry(0.08, -0.1, false),
          mkBerry(0.14, 0.18, true),
        ],
      };
    });

    // ─── Layer 1: Primary 15° botanical halftone screen (zero green!) ───
    const primaryMaxR = primarySpacing * (background ? 0.45 : 0.49);
    const pBuckets: { color: string; dots: Array<[number, number, number]> }[] = dark
      ? [
          { color: '#262830', dots: [] }, // neutral charcoal stone edge
          { color: '#394B63', dots: [] }, // Aegean Slate outer wash
          { color: '#56418A', dots: [] }, // Ivy Berry Plum midtone
          { color: '#3A2A61', dots: [] }, // Deep Underworld Plum core
          { color: '#993454', dots: [] }, // Dionysian Wine highlight
          { color: '#8A73CC', dots: [] }, // Luminous lavender berry sheen
        ]
      : [
          { color: '#DCDBE3', dots: [] }, // soft mist stone edge
          { color: '#B7C6D6', dots: [] }, // pale Aegean Slate wash
          { color: '#6F55AA', dots: [] }, // Ivy Berry Plum midtone
          { color: '#452D75', dots: [] }, // Deep Plum core
          { color: '#A4284B', dots: [] }, // Dionysian Wine accent
          { color: '#886DC9', dots: [] }, // Luminous berry sheen
        ];

    for (let i = 0; i < primaryGrid.length; i++) {
      const p = primaryGrid[i];
      const u = (p.x + 60) * invW;

      // Distance to each undulating climbing vine.
      let vineD = 0;
      for (const spec of VINE_SPECS) {
        const vy = vineYAt(spec, u, t);
        const dv = Math.abs(p.y - vy);
        if (dv < 12) {
          const d = (1 - dv / 12) * 0.78;
          if (d > vineD) vineD = d;
        }
      }

      // Sculpted ivy leaves + petiole stems.
      let leafD = 0;
      let wineLeaf = false;
      for (const leaf of leaves) {
        const d = ivyLeafDensity(p.x, p.y, leaf);
        if (d > leafD) {
          leafD = d;
          wineLeaf = leaf.wineTint;
        }
        const sdx = leaf.cx - leaf.vx;
        const sdy = leaf.cy - leaf.vy;
        const len2 = sdx * sdx + sdy * sdy;
        if (len2 > 1) {
          const proj = ((p.x - leaf.vx) * sdx + (p.y - leaf.vy) * sdy) / len2;
          if (proj >= 0 && proj <= 1) {
            const stemDist = Math.hypot(p.x - (leaf.vx + sdx * proj), p.y - (leaf.vy + sdy * proj));
            if (stemDist < 5.2) {
              const sd = (1 - stemDist / 5.2) * 0.68;
              if (sd > leafD) leafD = sd;
            }
          }
        }
      }

      // Sculpted Cissos spiral tendrils & Dionysian berry clusters.
      let tendrilD = 0;
      let berryD = 0;
      let wineBerry = false;
      for (const s of spirals) {
        const [td, bd, wb] = spiralMotifDensity(p.x, p.y, s);
        if (td > tendrilD) tendrilD = td;
        if (bd > berryD) {
          berryD = bd;
          wineBerry = wb;
        }
      }

      // Gentle silk-wave ink ribbon across open canvas so no corner feels flat.
      const ribbonPhase = Math.sin(p.x * 0.0055 - p.y * 0.004 + t) * Math.cos(p.y * 0.006 + t);
      const ribbonD = ribbonPhase > 0.42 ? (ribbonPhase - 0.42) * 0.65 : 0;

      const combined = Math.max(leafD, vineD, tendrilD * 0.96, berryD, ribbonD);
      if (combined < 0.06) continue;

      const rad = primaryMaxR * Math.min(1, combined);
      if (rad < 0.9) continue;

      if (berryD > 0.18) {
        pBuckets[wineBerry ? 4 : 5].dots.push([p.x, p.y, rad]);
      } else if (tendrilD > 0.35) {
        pBuckets[tendrilD > 0.72 ? 5 : 2].dots.push([p.x, p.y, rad]);
      } else if (wineLeaf && leafD > 0.24 && leafD < 0.62 && Math.sin(p.x * 0.032 + p.y * 0.028 + 2 * t) > 0.18) {
        pBuckets[4].dots.push([p.x, p.y, rad * 0.96]);
      } else if (combined > 0.76) {
        pBuckets[3].dots.push([p.x, p.y, rad]);
      } else if (combined > 0.42) {
        pBuckets[2].dots.push([p.x, p.y, rad]);
      } else if (ribbonD > 0.08 && leafD < 0.2 && vineD < 0.2) {
        pBuckets[1].dots.push([p.x, p.y, rad * 0.9]);
      } else {
        pBuckets[0].dots.push([p.x, p.y, rad * 0.88]);
      }
    }

    for (const bucket of pBuckets) {
      if (bucket.dots.length === 0) continue;
      ctx.fillStyle = bucket.color;
      ctx.beginPath();
      for (const [x, y, rad] of bucket.dots) {
        ctx.moveTo(x + rad, y);
        ctx.arc(x, y, rad, 0, Math.PI * 2);
      }
      ctx.fill();
    }

    // ─── Layer 2: Counter-rotated 75° risograph overprint screen (wine & slate shimmer) ───
    const overMaxR = overprintSpacing * 0.34;
    const oWine: Array<[number, number, number]> = [];
    const oSlate: Array<[number, number, number]> = [];

    for (let i = 0; i < overprintGrid.length; i++) {
      const p = overprintGrid[i];
      // Seamless traveling diagonal overprint bands (strict integer harmonics).
      const band1 = Math.sin(p.x * 0.0042 + p.y * 0.0068 - t);
      const band2 = Math.cos(p.x * 0.0071 - p.y * 0.0038 + 2 * t);
      const interfere = band1 * band2;

      if (interfere > 0.46) {
        const rad = overMaxR * Math.min(1, (interfere - 0.46) * 2.1);
        if (rad >= 0.95) oWine.push([p.x, p.y, rad]);
      } else if (interfere < -0.52) {
        const rad = overMaxR * 0.82 * Math.min(1, (-interfere - 0.52) * 2.2);
        if (rad >= 0.9) oSlate.push([p.x, p.y, rad]);
      }
    }

    ctx.globalAlpha = dark ? 0.52 : 0.34;
    if (oWine.length > 0) {
      ctx.fillStyle = dark ? '#B83F66' : '#A4284B';
      ctx.beginPath();
      for (const [x, y, rad] of oWine) {
        ctx.moveTo(x + rad, y);
        ctx.arc(x, y, rad, 0, Math.PI * 2);
      }
      ctx.fill();
    }
    if (oSlate.length > 0) {
      ctx.fillStyle = dark ? '#6E95BE' : '#3A5878';
      ctx.beginPath();
      for (const [x, y, rad] of oSlate) {
        ctx.moveTo(x + rad, y);
        ctx.arc(x, y, rad, 0, Math.PI * 2);
      }
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  function resize() {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    width = Math.max(1, Math.floor(rect.width));
    height = Math.max(1, Math.floor(rect.height));
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvasEl.width = Math.floor(width * dpr);
    canvasEl.height = Math.floor(height * dpr);
    rebuildGrids();
    drawFrame(lastPhase);
  }

  onMount(() => {
    resize();
    const ro = new ResizeObserver(resize);
    if (canvasEl) ro.observe(canvasEl);

    const mo = new MutationObserver(() => drawFrame(lastPhase));
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => drawFrame(lastPhase);
    mq.addEventListener('change', onScheme);

    const reduced = prefersReducedMotion();
    startTime = performance.now() - lastPhase * LOOP_MS;

    function tick(now: number) {
      if (!paused && !reduced && !document.hidden) {
        const elapsed = Math.max(0, now - startTime);
        lastPhase = (elapsed % LOOP_MS) / LOOP_MS;
        onPhase?.(lastPhase);
        drawFrame(lastPhase);
      } else if (!paused) {
        startTime = now - lastPhase * LOOP_MS;
      }
      rafId = requestAnimationFrame(tick);
    }

    drawFrame(lastPhase);
    if (!reduced) {
      rafId = requestAnimationFrame(tick);
    }

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      mo.disconnect();
      mq.removeEventListener('change', onScheme);
    };
  });
</script>

<canvas
  bind:this={canvasEl}
  class="block w-full {heightClass}"
  aria-hidden="true"
></canvas>
