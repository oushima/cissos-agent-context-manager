<script lang="ts">
  import { onMount } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    /** Pause the continuous motion. */
    paused?: boolean;
    /** Height CSS class. */
    heightClass?: string;
    /** Full-viewport subtle ambient background mode. */
    background?: boolean;
  }

  let { paused = false, heightClass = 'h-full', background = true }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let width = 0;
  let height = 0;
  let dpr = 1;
  let rafId = 0;
  let lastNow = 0;
  let simTime = 0;

  interface GridPoint {
    x: number;
    y: number;
  }

  type SpecimenKind = 'leaf' | 'spiral' | 'berries';

  interface Specimen {
    kind: SpecimenKind;
    /** Normalized anchor (0..1) */
    x: number;
    y: number;
    /** Gentle drift velocity (normalized units per second) */
    vx: number;
    vy: number;
    /** Base pixel size factor relative to min(width, height) */
    scale: number;
    /** Rotation angle & angular drift */
    angle: number;
    spin: number;
    handed: number;
    /** Smooth fade lifecycle in seconds (never snaps; re-seeds at alpha = 0) */
    age: number;
    life: number;
    /** Soft ink bucket index: 'plum' | 'wine' | 'slate' */
    tint: 0 | 1 | 2;
    /** Incommensurate wobble phase */
    seed: number;
  }

  // Fresh non-repeating random seed each visit so the print is never the same twice.
  let rngState = (Date.now() ^ Math.floor(Math.random() * 0xffffffff)) >>> 0;
  function rand(): number {
    rngState = (rngState + 0x6d2b79f5) | 0;
    let t = Math.imul(rngState ^ (rngState >>> 15), 1 | rngState);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  let grid: GridPoint[] = [];
  let spacing = 14;
  let specimens: Specimen[] = [];

  function spawnSpecimen(initialAgeFrac = 0): Specimen {
    const r = rand();
    const kind: SpecimenKind = r < 0.52 ? 'leaf' : r < 0.78 ? 'spiral' : 'berries';
    const angle = rand() * Math.PI * 2;
    const speed = 0.004 + rand() * 0.007;
    const dir = rand() * Math.PI * 2;
    const life = 26 + rand() * 34;
    const tintRoll = rand();
    const tint: 0 | 1 | 2 = tintRoll < 0.52 ? 0 : tintRoll < 0.8 ? 1 : 2;
    return {
      kind,
      x: 0.04 + rand() * 0.92,
      y: 0.04 + rand() * 0.92,
      vx: Math.cos(dir) * speed,
      vy: Math.sin(dir) * speed,
      scale: kind === 'spiral' ? 0.1 + rand() * 0.11 : kind === 'leaf' ? 0.07 + rand() * 0.09 : 0.04 + rand() * 0.04,
      angle,
      spin: (rand() - 0.5) * 0.055,
      handed: rand() < 0.5 ? 1 : -1,
      age: initialAgeFrac * life,
      life,
      tint,
      seed: rand() * 100,
    };
  }

  function initSpecimens() {
    const narrow = width < 640;
    const count = narrow ? 8 : 13;
    specimens = Array.from({ length: count }, (_, i) => spawnSpecimen((i + rand() * 0.5) / count));
  }

  function rebuildGrid() {
    const narrow = width < 640;
    spacing = background ? (narrow ? 12.5 : 14) : 10;
    const rad = (15 * Math.PI) / 180;
    const cos = Math.cos(rad);
    const sin = Math.sin(rad);
    const cx0 = width * 0.5;
    const cy0 = height * 0.5;
    const diag = Math.hypot(width, height) * 0.56 + spacing;
    const cols = Math.ceil(diag / spacing);
    const rows = Math.ceil(diag / spacing);
    const pts: GridPoint[] = [];
    for (let r = -rows; r <= rows; r++) {
      const gy = r * spacing;
      for (let c = -cols; c <= cols; c++) {
        const gx = c * spacing;
        const x = cx0 + gx * cos - gy * sin;
        const y = cy0 + gx * sin + gy * cos;
        if (x >= -spacing && x <= width + spacing && y >= -spacing && y <= height + spacing) {
          pts.push({ x, y });
        }
      }
    }
    grid = pts;
  }

  function isDarkMode(): boolean {
    const attr = document.documentElement.dataset.theme;
    if (attr === 'dark') return true;
    if (attr === 'light') return false;
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  function leafDensity(lx: number, ly: number): number {
    const r = Math.hypot(lx, ly);
    if (r > 1.25) return 0;
    const theta = Math.atan2(ly, lx);
    const apical = 0.46 * Math.pow(Math.max(0, Math.cos(theta)), 3.0);
    const lateral =
      0.34 * Math.pow(Math.max(0, Math.cos((theta - Math.PI * 0.37) * 1.42)), 3.6) +
      0.34 * Math.pow(Math.max(0, Math.cos((theta + Math.PI * 0.37) * 1.42)), 3.6);
    const basal =
      0.18 * Math.pow(Math.max(0, Math.cos(theta - Math.PI * 0.8)), 2.8) +
      0.18 * Math.pow(Math.max(0, Math.cos(theta + Math.PI * 0.8)), 2.8);
    const inside = 0.35 + apical + lateral + basal - r;
    if (inside <= 0) return 0;
    const midrib = Math.min(1, Math.abs(ly) / 0.06);
    return Math.min(1, inside / 0.45) * (0.68 + 0.32 * midrib);
  }

  function spiralDensity(lx: number, ly: number): number {
    const r = Math.hypot(lx, ly);
    if (r < 0.05 || r > 1.22) return 0;
    const theta = Math.atan2(ly, lx);
    let minStroke = 99;
    for (let turn = 0; turn < 2; turn++) {
      const a = theta + turn * Math.PI * 2;
      if (a < -0.35 || a > Math.PI * 2.95) continue;
      const sr = 0.96 * Math.exp(-a * 0.22);
      const thick = 0.14 * Math.max(0.32, 1 - a / (Math.PI * 3.2));
      const d = Math.abs(r - sr) / thick;
      if (d < minStroke) minStroke = d;
    }
    return minStroke < 1 ? Math.pow(1 - minStroke, 0.72) : 0;
  }

  function berriesDensity(lx: number, ly: number): number {
    const b1 = Math.hypot(lx + 0.32, ly - 0.18);
    const b2 = Math.hypot(lx - 0.28, ly + 0.12);
    const b3 = Math.hypot(lx - 0.02, ly - 0.36);
    const m = Math.min(b1, b2, b3);
    return m < 0.38 ? Math.pow(1 - m / 0.38, 0.55) : 0;
  }

  /** Smooth fade-in and fade-out envelope: strictly 0 at birth and death so respawns never pop. */
  function lifeAlpha(s: Specimen): number {
    const p = s.age / s.life;
    return Math.sin(Math.min(1, Math.max(0, p)) * Math.PI);
  }

  function advance(dt: number) {
    simTime += dt;
    for (let i = 0; i < specimens.length; i++) {
      const s = specimens[i];
      s.age += dt;
      // Continuous organic drift with irrational wobble frequencies so paths never repeat.
      s.x += s.vx * dt + Math.sin(simTime * 0.11 + s.seed) * 0.00018;
      s.y += s.vy * dt + Math.cos(simTime * 0.083 + s.seed * 1.618) * 0.00018;
      s.angle += s.spin * dt;
      if (s.age >= s.life || s.x < -0.25 || s.x > 1.25 || s.y < -0.25 || s.y > 1.25) {
        specimens[i] = spawnSpecimen(0);
      }
    }
  }

  /**
   * Whisper-subtle, non-repeating random halftone print of drifting Cissos (Κισσός) specimens.
   * ZERO gradients, ZERO green, ZERO frame symmetry — never the same twice.
   */
  function drawFrame() {
    if (!canvasEl || width === 0 || height === 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dark = isDarkMode();
    const minDim = Math.min(width, height);
    const maxR = spacing * 0.36;

    // Flat pure-neutral canvas backdrop.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? '#0A0A0B' : '#FAFAFB';
    ctx.fillRect(0, 0, width, height);

    // Precompute active specimen transforms in pixel space.
    const active = specimens.map((s) => {
      const pxSize = Math.max(38, minDim * s.scale);
      const rBound = pxSize * 1.32;
      return {
        s,
        cx: s.x * width,
        cy: s.y * height,
        inv: 1 / pxSize,
        cos: Math.cos(-s.angle),
        sin: Math.sin(-s.angle),
        rBound2: rBound * rBound,
        alpha: lifeAlpha(s),
      };
    });

    // Subtle color buckets (close to canvas tone for genuine whisper-quiet editorial depth).
    const buckets: { color: string; dots: Array<[number, number, number]> }[] = dark
      ? [
          { color: '#17171C', dots: [] }, // ultra-faint ambient dust
          { color: '#2E2547', dots: [] }, // muted Ivy Berry Plum
          { color: '#3E1E2B', dots: [] }, // faint Dionysian Wine
          { color: '#212D3B', dots: [] }, // soft Aegean Slate
        ]
      : [
          { color: '#ECECF1', dots: [] }, // ultra-faint mist dust
          { color: '#CBC2DE', dots: [] }, // whisper Ivy Berry Plum
          { color: '#DFC0CA', dots: [] }, // whisper Dionysian Wine
          { color: '#C2CEDB', dots: [] }, // whisper Aegean Slate
        ];

    // Non-repeating incommensurate drift phases (√2, φ, 0.71) for ambient field.
    const f1 = simTime * 0.17;
    const f2 = simTime * 0.105;

    for (let i = 0; i < grid.length; i++) {
      const p = grid[i];
      let specD = 0;
      let specTint: 0 | 1 | 2 = 0;

      for (let j = 0; j < active.length; j++) {
        const a = active[j];
        if (a.alpha <= 0.02) continue;
        const dx = p.x - a.cx;
        const dy = p.y - a.cy;
        if (dx * dx + dy * dy > a.rBound2) continue;

        const lx = (dx * a.cos - dy * a.sin) * a.inv;
        const ly = (dx * a.sin + dy * a.cos) * a.inv * a.s.handed;
        let d = 0;
        if (a.s.kind === 'leaf') d = leafDensity(lx, ly);
        else if (a.s.kind === 'spiral') d = spiralDensity(lx, ly);
        else d = berriesDensity(lx, ly);

        const weighted = d * a.alpha;
        if (weighted > specD) {
          specD = weighted;
          specTint = a.s.tint;
        }
      }

      if (specD > 0.08) {
        const rad = maxR * Math.min(1, specD * 1.15);
        if (rad >= 0.8) {
          buckets[specTint + 1].dots.push([p.x, p.y, rad]);
        }
        continue;
      }

      // Extremely subtle drifting open-space grain so blank areas still breathe organically.
      const grain =
        0.5 +
        0.28 * Math.sin(p.x * 0.0062 + p.y * 0.0041 + f1) +
        0.22 * Math.cos(p.x * 0.0038 - p.y * 0.0073 - f2);
      if (grain > 0.62) {
        const rad = spacing * 0.14 * ((grain - 0.62) / 0.38);
        if (rad >= 0.7) {
          buckets[0].dots.push([p.x, p.y, rad]);
        }
      }
    }

    ctx.globalAlpha = dark ? 0.78 : 0.72;
    for (const bucket of buckets) {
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
  }

  function resize() {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    width = Math.max(1, Math.floor(rect.width));
    height = Math.max(1, Math.floor(rect.height));
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvasEl.width = Math.floor(width * dpr);
    canvasEl.height = Math.floor(height * dpr);
    rebuildGrid();
    if (specimens.length === 0) initSpecimens();
    drawFrame();
  }

  onMount(() => {
    resize();
    const ro = new ResizeObserver(resize);
    if (canvasEl) ro.observe(canvasEl);

    const mo = new MutationObserver(drawFrame);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    mq.addEventListener('change', drawFrame);

    const reduced = prefersReducedMotion();
    lastNow = performance.now();

    function tick(now: number) {
      const dt = Math.min(0.1, Math.max(0, (now - lastNow) / 1000));
      lastNow = now;
      if (!paused && !reduced && !document.hidden) {
        advance(dt);
        drawFrame();
      }
      rafId = requestAnimationFrame(tick);
    }

    drawFrame();
    if (!reduced) {
      rafId = requestAnimationFrame(tick);
    }

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      mo.disconnect();
      mq.removeEventListener('change', drawFrame);
    };
  });
</script>

<canvas
  bind:this={canvasEl}
  class="block w-full {heightClass}"
  aria-hidden="true"
></canvas>
