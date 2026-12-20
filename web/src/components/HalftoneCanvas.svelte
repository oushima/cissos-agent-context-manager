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

  interface BerryPoint {
    x: number;
    y: number;
    r: number;
    wine: boolean;
  }

  interface SpiralGeom {
    cx: number;
    cy: number;
    scale: number;
    rot: number;
    handed: number;
    berries: BerryPoint[];
  }

  // Precomputed rotated print-screen grids (rebuilt only on resize for 60fps efficiency).
  let baseGrid: GridPoint[] = [];
  let primaryGrid: GridPoint[] = [];
  let overprintGrid: GridPoint[] = [];
  let baseSpacing = 18;
  let primarySpacing = 11.5;
  let overprintSpacing = 14.5;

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
    primarySpacing = background ? (narrow ? 10.5 : 11.5) : 9.5;
    overprintSpacing = narrow ? 13 : 14.5;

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
   * Five-lobed Hedera helix (Greek κισσός) leaf with palmate midrib + lateral venation.
   */
  function ivyLeafDensity(px: number, py: number, leaf: LeafGeom): number {
    const dx = px - leaf.cx;
    const dy = py - leaf.cy;
    if (dx * dx + dy * dy > leaf.rBound2) return 0;

    const inv = 1 / leaf.size;
    const cos = Math.cos(-leaf.angle);
    const sin = Math.sin(-leaf.angle);
    const lx = (dx * cos - dy * sin) * inv;
    const ly = (dx * sin + dy * cos) * inv;
    const r = Math.hypot(lx, ly);
    const theta = Math.atan2(ly, lx);

    const apical = 0.48 * Math.pow(Math.max(0, Math.cos(theta)), 3.0);
    const lateral =
      0.35 * Math.pow(Math.max(0, Math.cos((theta - Math.PI * 0.37) * 1.42)), 3.6) +
      0.35 * Math.pow(Math.max(0, Math.cos((theta + Math.PI * 0.37) * 1.42)), 3.6);
    const basal =
      0.19 * Math.pow(Math.max(0, Math.cos(theta - Math.PI * 0.8)), 2.7) +
      0.19 * Math.pow(Math.max(0, Math.cos(theta + Math.PI * 0.8)), 2.7);
    const boundary = 0.35 + apical + lateral + basal;

    const inside = boundary - r;
    if (inside <= 0) return 0;

    const midrib = Math.min(1, Math.abs(ly) / 0.055);
    const latVein1 = Math.min(1, Math.abs(ly - lx * 0.62) / 0.048);
    const latVein2 = Math.min(1, Math.abs(ly + lx * 0.62) / 0.048);
    const vein = Math.min(midrib, lx > -0.1 ? Math.min(latVein1, latVein2) : 1);
    const rim = Math.min(1, inside / 0.42);
    return rim * (0.62 + 0.38 * vein);
  }

  /**
   * Sculpted Cissos spiral tendril (echoes the C-shaped coiled emblem) cradling Dionysian berries.
   */
  function spiralMotifDensity(px: number, py: number, s: SpiralGeom): [number, number, boolean] {
    const dx = px - s.cx;
    const dy = py - s.cy;
    const maxR = s.scale * 1.38;
    if (dx * dx + dy * dy > maxR * maxR) return [0, 0, false];

    let berryD = 0;
    let wineHit = false;
    for (const b of s.berries) {
      const bd = Math.hypot(px - b.x, py - b.y);
      if (bd < b.r) {
        const d = Math.pow(1 - bd / b.r, 0.52);
        if (d > berryD) {
          berryD = d;
          wineHit = b.wine;
        }
      }
    }

    const cos = Math.cos(-s.rot);
    const sin = Math.sin(-s.rot);
    const lx = (dx * cos - dy * sin) / s.scale;
    const ly = ((dx * sin + dy * cos) / s.scale) * s.handed;
    const r = Math.hypot(lx, ly);
    if (r < 0.04 || r > 1.24) return [0, berryD, wineHit];

    const theta = Math.atan2(ly, lx);
    let minStroke = 99;
    for (let turn = 0; turn < 2; turn++) {
      const a = theta + turn * Math.PI * 2;
      if (a < -0.4 || a > Math.PI * 3.1) continue;
      const sr = 0.98 * Math.exp(-a * 0.215);
      const thickness = 0.16 * Math.max(0.3, 1 - a / (Math.PI * 3.3));
      const d = Math.abs(r - sr) / thickness;
      if (d < minStroke) minStroke = d;
    }

    const tendrilD = minStroke < 1 ? Math.pow(1 - minStroke, 0.65) : 0;
    return [tendrilD, berryD, wineHit];
  }

  /**
   * Frame vine equations — positioned specifically in the open left, right, top & bottom margins
   * so the Dionysian ivy wreath stays unmistakably visible around the workspace cards.
   */
  function sideVineX(side: -1 | 1, v: number, t: number, margin: number): number {
    const wave =
      Math.sin(v * Math.PI * 3.4 + side * t) * margin * 0.42 +
      Math.cos(v * Math.PI * 5.2 - side * 2 * t) * margin * 0.16;
    return side < 0 ? margin * 0.72 + wave : width - margin * 0.72 + wave;
  }

  function horizVineY(edge: -1 | 1, u: number, t: number, vMargin: number): number {
    const arch = Math.sin(u * Math.PI) * vMargin * 0.28;
    const wave =
      Math.sin(u * Math.PI * 4.2 + edge * t) * vMargin * 0.24 +
      Math.cos(u * Math.PI * 6.0 - edge * 2 * t) * vMargin * 0.1;
    return edge < 0 ? vMargin * 0.8 + arch + wave : height - vMargin * 0.8 - arch + wave;
  }

  /**
   * Classical Dionysian Kissos (Κισσός) perimeter ivy wreath halftone print.
   * ZERO gradients — draws only crisp solid circles across 45° / 15° / 75° print screens.
   */
  function drawFrame(phase: number) {
    if (!canvasEl || width === 0 || height === 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dark = isDarkMode();
    const t = phase * Math.PI * 2;
    const minDim = Math.min(width, height);
    const narrow = width < 640;

    // Frame margins hug the open gutters around the rounded UI cards.
    const margin = narrow ? Math.max(22, width * 0.065) : Math.max(38, Math.min(92, width * 0.058));
    const vMargin = narrow ? Math.max(28, height * 0.055) : Math.max(42, Math.min(78, height * 0.075));

    // Flat pure-neutral canvas backdrop (zero gradients).
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? '#0A0A0B' : '#FAFAFB';
    ctx.fillRect(0, 0, width, height);

    // ─── Layer 0: Subtle 45° architectural screen (quiet center, gentle perimeter vignette) ───
    const baseMaxR = baseSpacing * 0.19;
    ctx.fillStyle = dark ? '#131317' : '#EFEFF4';
    ctx.beginPath();
    for (let i = 0; i < baseGrid.length; i++) {
      const p = baseGrid[i];
      const nx = (p.x / width - 0.5) * 2;
      const ny = (p.y / height - 0.5) * 2;
      // Radial edge vignette in dot size — frames the cards like a classical folio sheet.
      const edgeWeight = Math.min(1, Math.pow(Math.max(Math.abs(nx), Math.abs(ny)), 1.6) * 1.15);
      const wave =
        0.5 +
        0.28 * Math.sin(p.x * 0.008 + p.y * 0.006 + t) +
        0.22 * Math.cos(p.x * 0.006 - p.y * 0.009 - 2 * t);
      const rad = baseMaxR * (0.24 + 0.76 * wave) * (0.35 + 0.65 * edgeWeight);
      if (rad < 0.65) continue;
      ctx.moveTo(p.x + rad, p.y);
      ctx.arc(p.x, p.y, rad, 0, Math.PI * 2);
    }
    ctx.fill();

    // ─── Precompute perimeter ivy wreath leaves & 4 corner Cissos spirals ───
    const leaves: LeafGeom[] = [];
    const berries: BerryPoint[] = [];
    const pushLeaf = (
      vx: number,
      vy: number,
      tang: number,
      side: number,
      scaleFactor: number,
      tilt: number,
      phaseOff: number,
      wineTint: boolean
    ) => {
      const sway =
        Math.sin(t + phaseOff) * 0.09 +
        Math.cos(2 * t - phaseOff) * 0.025;
      const size = Math.max(narrow ? 30 : 42, Math.min(82, minDim * scaleFactor));
      const normAngle = tang + side * (Math.PI * 0.44);
      const dist = size * 0.58;
      const cx = vx + Math.cos(normAngle) * dist;
      const cy = vy + Math.sin(normAngle) * dist;
      const rBound = size * 1.16;
      leaves.push({
        cx,
        cy,
        size,
        angle: tang + tilt + sway,
        vx,
        vy,
        rBound2: rBound * rBound,
        wineTint,
      });
    };

    // Left & right vertical climbing garland vines.
    const sideCount = narrow ? 5 : 7;
    for (const side of [-1, 1] as const) {
      for (let k = 0; k < sideCount; k++) {
        const v = (k + 0.5) / sideCount;
        const vx = sideVineX(side, v, t, margin);
        const vy = v * height;
        const vx2 = sideVineX(side, v + 0.02, t, margin);
        const vy2 = (v + 0.02) * height;
        const tang = Math.atan2(vy2 - vy, vx2 - vx);
        // Alternate outward and inward leaves so the silhouette reads cleanly along every gutter.
        const leafSide = k % 2 === 0 ? -side : side;
        pushLeaf(vx, vy, tang, leafSide, 0.088 + (k % 3) * 0.01, leafSide * 0.52, k * 1.1 + side, k % 2 === 1);
        // Add a berry umbel pair on alternating nodes.
        if (k % 2 === 1 && !narrow) {
          const bx = vx + (k % 4 === 1 ? -side : side) * 18;
          const by = vy + Math.sin(t + k) * 4;
          berries.push({ x: bx, y: by, r: 9.5, wine: k % 4 === 1 });
          berries.push({ x: bx + side * 9, y: by + 7, r: 7.5, wine: false });
          berries.push({ x: bx - side * 5, y: by + 10, r: 7.0, wine: k % 4 !== 1 });
        }
      }
    }

    // Top & bottom sweeping garland arches.
    const horizCount = narrow ? 4 : 8;
    for (const edge of [-1, 1] as const) {
      for (let k = 0; k < horizCount; k++) {
        const u = 0.1 + (0.8 * (k + 0.5)) / horizCount;
        const vx = u * width;
        const vy = horizVineY(edge, u, t, vMargin);
        const vx2 = (u + 0.015) * width;
        const vy2 = horizVineY(edge, u + 0.015, t, vMargin);
        const tang = Math.atan2(vy2 - vy, vx2 - vx);
        const leafSide = k % 2 === 0 ? edge : -edge;
        pushLeaf(vx, vy, tang, leafSide, 0.072 + (k % 2) * 0.014, leafSide * 0.45, k * 0.9 + edge * 2, k % 2 === 0);
      }
    }

    // Four corner sculpted Cissos spirals curving inward toward the workspace — echoing the app icon!
    const spScale = narrow
      ? Math.max(58, Math.min(88, minDim * 0.19))
      : Math.max(92, Math.min(168, minDim * 0.195));
    const cornerSpecs = [
      { bx: spScale * 0.72, by: spScale * 0.78, rot: 0.45, handed: 1, phaseOff: 0.0 },
      { bx: width - spScale * 0.72, by: spScale * 0.78, rot: 2.68, handed: -1, phaseOff: 1.5 },
      { bx: spScale * 0.72, by: height - spScale * 0.78, rot: -0.48, handed: -1, phaseOff: 3.1 },
      { bx: width - spScale * 0.72, by: height - spScale * 0.78, rot: -2.65, handed: 1, phaseOff: 4.7 },
    ];

    const spirals: SpiralGeom[] = cornerSpecs.map((sp) => {
      const cx = sp.bx + Math.cos(t + sp.phaseOff) * (narrow ? 6 : 11);
      const cy = sp.by + Math.sin(t + sp.phaseOff) * (narrow ? 6 : 10);
      const rot = sp.rot + Math.sin(t + sp.phaseOff) * 0.12;
      const bR = spScale * 0.135;
      const cosR = Math.cos(rot);
      const sinR = Math.sin(rot);
      const mkBerry = (lx: number, ly: number, wine: boolean): BerryPoint => {
        const pyLocal = ly * sp.handed;
        return {
          x: cx + (lx * cosR - pyLocal * sinR) * spScale,
          y: cy + (lx * sinR + pyLocal * cosR) * spScale,
          r: bR * (wine ? 1.12 : 0.94),
          wine,
        };
      };
      return {
        cx,
        cy,
        scale: spScale,
        rot,
        handed: sp.handed,
        berries: [
          mkBerry(-0.17, 0.09, false),
          mkBerry(0.08, -0.09, false),
          mkBerry(0.13, 0.19, true),
        ],
      };
    });

    // ─── Layer 1: Primary 15° botanical ivy-wreath screen (zero green!) ───
    const primaryMaxR = primarySpacing * (background ? 0.45 : 0.49);
    const pBuckets: { color: string; dots: Array<[number, number, number]> }[] = dark
      ? [
          { color: '#282933', dots: [] }, // neutral graphite stone edge
          { color: '#3E5570', dots: [] }, // Aegean Slate outer wash
          { color: '#614A9B', dots: [] }, // Ivy Berry Plum midtone
          { color: '#3D2C66', dots: [] }, // Deep Underworld Plum core
          { color: '#AD395C', dots: [] }, // Dionysian Wine berry/highlight
          { color: '#977FE0', dots: [] }, // Luminous berry sheen
        ]
      : [
          { color: '#D6D5DF', dots: [] }, // mist stone edge
          { color: '#B4C5D7', dots: [] }, // pale Aegean Slate wash
          { color: '#6A4EA8', dots: [] }, // Ivy Berry Plum midtone
          { color: '#422B72', dots: [] }, // Deep Plum core
          { color: '#A4284B', dots: [] }, // Dionysian Wine accent
          { color: '#876BC9', dots: [] }, // Luminous berry sheen
        ];

    const vineThickness = narrow ? 8 : 11;
    for (let i = 0; i < primaryGrid.length; i++) {
      const p = primaryGrid[i];

      // Distance to the 4 perimeter ivy garland vines.
      let vineD = 0;
      if (p.x < margin * 2.2) {
        const vx = sideVineX(-1, p.y / height, t, margin);
        const dv = Math.abs(p.x - vx);
        if (dv < vineThickness) vineD = Math.max(vineD, (1 - dv / vineThickness) * 0.85);
      } else if (p.x > width - margin * 2.2) {
        const vx = sideVineX(1, p.y / height, t, margin);
        const dv = Math.abs(p.x - vx);
        if (dv < vineThickness) vineD = Math.max(vineD, (1 - dv / vineThickness) * 0.85);
      }
      if (p.y < vMargin * 2.2) {
        const vy = horizVineY(-1, p.x / width, t, vMargin);
        const dv = Math.abs(p.y - vy);
        if (dv < vineThickness) vineD = Math.max(vineD, (1 - dv / vineThickness) * 0.82);
      } else if (p.y > height - vMargin * 2.2) {
        const vy = horizVineY(1, p.x / width, t, vMargin);
        const dv = Math.abs(p.y - vy);
        if (dv < vineThickness) vineD = Math.max(vineD, (1 - dv / vineThickness) * 0.82);
      }

      // Ivy leaves + petiole stems.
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
            if (stemDist < 4.8) {
              const sd = (1 - stemDist / 4.8) * 0.7;
              if (sd > leafD) leafD = sd;
            }
          }
        }
      }

      // Side-garland berry umbels.
      let berryD = 0;
      let wineBerry = false;
      for (const b of berries) {
        const bd = Math.hypot(p.x - b.x, p.y - b.y);
        if (bd < b.r) {
          const d = Math.pow(1 - bd / b.r, 0.52);
          if (d > berryD) {
            berryD = d;
            wineBerry = b.wine;
          }
        }
      }

      // Corner Cissos spiral tendrils & berry clusters.
      let tendrilD = 0;
      for (const s of spirals) {
        const [td, bd, wb] = spiralMotifDensity(p.x, p.y, s);
        if (td > tendrilD) tendrilD = td;
        if (bd > berryD) {
          berryD = bd;
          wineBerry = wb;
        }
      }

      const combined = Math.max(leafD, vineD, tendrilD * 0.98, berryD);
      if (combined < 0.06) continue;

      const rad = primaryMaxR * Math.min(1, combined);
      if (rad < 0.85) continue;

      if (berryD > 0.16) {
        pBuckets[wineBerry ? 4 : 5].dots.push([p.x, p.y, rad]);
      } else if (tendrilD > 0.32) {
        pBuckets[tendrilD > 0.7 ? 5 : 2].dots.push([p.x, p.y, rad]);
      } else if (wineLeaf && leafD > 0.24 && leafD < 0.65 && Math.sin(p.x * 0.036 + p.y * 0.03 + 2 * t) > 0.12) {
        pBuckets[4].dots.push([p.x, p.y, rad * 0.96]);
      } else if (combined > 0.74) {
        pBuckets[3].dots.push([p.x, p.y, rad]);
      } else if (combined > 0.42) {
        pBuckets[2].dots.push([p.x, p.y, rad]);
      } else if (vineD > 0.35 && leafD < 0.2) {
        pBuckets[1].dots.push([p.x, p.y, rad * 0.9]);
      } else {
        pBuckets[0].dots.push([p.x, p.y, rad * 0.88]);
      }
    }

    ctx.globalAlpha = dark ? 0.42 : 0.34;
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
    ctx.globalAlpha = 1;

    // ─── Layer 2: Perimeter 75° risograph overprint shimmer (wine & slate around the wreath) ───
    const overMaxR = overprintSpacing * 0.33;
    const oWine: Array<[number, number, number]> = [];
    const oSlate: Array<[number, number, number]> = [];

    for (let i = 0; i < overprintGrid.length; i++) {
      const p = overprintGrid[i];
      const nx = (p.x / width - 0.5) * 2;
      const ny = (p.y / height - 0.5) * 2;
      const borderBand = Math.max(Math.abs(nx), Math.abs(ny));
      // Keep the overprint concentrated around the ivy wreath frame rather than arbitrary center stripes.
      if (borderBand < 0.52) continue;

      const fade = Math.min(1, (borderBand - 0.52) / 0.42);
      const wave =
        Math.sin(p.x * 0.008 + p.y * 0.009 - t) *
        Math.cos(p.x * 0.007 - p.y * 0.006 + 2 * t);

      if (wave > 0.38) {
        const rad = overMaxR * fade * Math.min(1, (wave - 0.38) * 1.9);
        if (rad >= 0.9) oWine.push([p.x, p.y, rad]);
      } else if (wave < -0.44) {
        const rad = overMaxR * 0.85 * fade * Math.min(1, (-wave - 0.44) * 2.0);
        if (rad >= 0.85) oSlate.push([p.x, p.y, rad]);
      }
    }

    ctx.globalAlpha = dark ? 0.22 : 0.16;
    if (oWine.length > 0) {
      ctx.fillStyle = dark ? '#BA426A' : '#A4284B';
      ctx.beginPath();
      for (const [x, y, rad] of oWine) {
        ctx.moveTo(x + rad, y);
        ctx.arc(x, y, rad, 0, Math.PI * 2);
      }
      ctx.fill();
    }
    if (oSlate.length > 0) {
      ctx.fillStyle = dark ? '#6E96BF' : '#3A5878';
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
