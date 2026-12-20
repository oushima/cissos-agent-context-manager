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
  let lastPhase = 0.25;
  const LOOP_MS = 22_000;

  interface LeafSpec {
    /** Center normalized coordinates along the vine */
    u: number;
    /** Side offset from vine centerline */
    side: number;
    /** Base leaf scale (fraction of viewport min dimension) */
    scale: number;
    /** Rotation offset in radians */
    tilt: number;
    /** Sway phase offset */
    phase: number;
  }

  // Alternating classic ivy leaves along primary & secondary climbing vines.
  const PRIMARY_LEAVES: LeafSpec[] = [
    { u: 0.1, side: -1, scale: 0.135, tilt: -0.65, phase: 0.0 },
    { u: 0.24, side: 1, scale: 0.155, tilt: 0.55, phase: 1.1 },
    { u: 0.39, side: -1, scale: 0.175, tilt: -0.45, phase: 2.2 },
    { u: 0.54, side: 1, scale: 0.16, tilt: 0.62, phase: 3.1 },
    { u: 0.69, side: -1, scale: 0.145, tilt: -0.58, phase: 4.0 },
    { u: 0.84, side: 1, scale: 0.135, tilt: 0.42, phase: 5.1 },
  ];

  const SECONDARY_LEAVES: LeafSpec[] = [
    { u: 0.18, side: 1, scale: 0.115, tilt: 0.8, phase: 0.6 },
    { u: 0.42, side: -1, scale: 0.125, tilt: -0.75, phase: 2.0 },
    { u: 0.66, side: 1, scale: 0.12, tilt: 0.5, phase: 3.8 },
    { u: 0.88, side: -1, scale: 0.105, tilt: -0.6, phase: 4.9 },
  ];

  function isDarkMode(): boolean {
    const attr = document.documentElement.dataset.theme;
    if (attr === 'dark') return true;
    if (attr === 'light') return false;
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  /**
   * Three-to-five-lobed ivy leaf (Hedera helix / Greek κισσός — "cissos").
   * Returns 0..1 soft density where 1 is the leaf heart/center and 0 is outside.
   */
  function ivyLeafDensity(
    px: number,
    py: number,
    cx: number,
    cy: number,
    size: number,
    angle: number
  ): number {
    const dx = px - cx;
    const dy = py - cy;
    const cos = Math.cos(-angle);
    const sin = Math.sin(-angle);
    const lx = (dx * cos - dy * sin) / size;
    const ly = (dx * sin + dy * cos) / size;
    const r2 = lx * lx + ly * ly;
    if (r2 > 2.25) return 0;

    const r = Math.sqrt(r2);
    // Orientation: theta = 0 points toward the sharp apical tip.
    const theta = Math.atan2(ly, lx);

    // Classic Hedera helix polar silhouette:
    // - Strong forward apical lobe (cos theta)
    // - Two pointed lateral lobes (~±62 deg)
    // - Two soft basal auricle lobes framing the stem notch
    const apical = 0.44 * Math.pow(Math.max(0, Math.cos(theta)), 3.2);
    const lateral = 0.34 * Math.pow(Math.max(0, Math.cos((theta - Math.PI * 0.38) * 1.4)), 4.0)
      + 0.34 * Math.pow(Math.max(0, Math.cos((theta + Math.PI * 0.38) * 1.4)), 4.0);
    const basal = 0.16 * Math.pow(Math.max(0, Math.cos(theta - Math.PI * 0.82)), 3.0)
      + 0.16 * Math.pow(Math.max(0, Math.cos(theta + Math.PI * 0.82)), 3.0);
    const boundary = 0.38 + apical + lateral + basal;

    const inside = boundary - r;
    if (inside <= 0) return 0;

    // Slight central vein sculpting so halftone dots trace real leaf venation.
    const vein = Math.min(1, Math.abs(ly) / 0.055);
    const baseShade = Math.min(1, inside / 0.48);
    return baseShade * (0.72 + 0.28 * vein);
  }

  /**
   * Procedural halftone print of κισσός (cissos = ivy).
   * ZERO gradients — draws only crisp solid circles on a 15° print screen angle.
   */
  function drawFrame(phase: number) {
    if (!canvasEl || width === 0 || height === 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dark = isDarkMode();
    const t = phase * Math.PI * 2;
    const minDim = Math.min(width, height);

    // Solid flat canvas backdrop matching Antigravity dark obsidian / off-white light.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? '#0D0E11' : '#F8F9FB';
    ctx.fillRect(0, 0, width, height);

    // Precompute primary & secondary climbing vine geometry for this frame.
    const primaryVine = (u: number): [number, number] => {
      const x = u * (width + 80) - 40;
      const y =
        height * (0.86 - u * 0.7) +
        Math.sin(u * Math.PI * 2.4 + t * 0.5) * (height * 0.085);
      return [x, y];
    };

    const secondaryVine = (u: number): [number, number] => {
      const x = u * (width + 80) - 40;
      const y =
        height * (0.18 + u * 0.56) +
        Math.cos(u * Math.PI * 2.2 - t * 0.5) * (height * 0.075);
      return [x, y];
    };

    const leafGeom = [
      ...PRIMARY_LEAVES.map((l) => {
        const [vx, vy] = primaryVine(l.u);
        const [vx2, vy2] = primaryVine(l.u + 0.02);
        const tang = Math.atan2(vy2 - vy, vx2 - vx);
        const sway = Math.sin(t + l.phase) * 0.075;
        const size = Math.max(58, minDim * l.scale);
        const normAngle = tang + l.side * (Math.PI * 0.44);
        const dist = size * 0.62;
        return {
          cx: vx + Math.cos(normAngle) * dist,
          cy: vy + Math.sin(normAngle) * dist,
          size,
          angle: tang + l.tilt + sway,
          vx,
          vy,
          pinkAccent: l.side > 0 && l.u > 0.35,
        };
      }),
      ...SECONDARY_LEAVES.map((l) => {
        const [vx, vy] = secondaryVine(l.u);
        const [vx2, vy2] = secondaryVine(l.u + 0.02);
        const tang = Math.atan2(vy2 - vy, vx2 - vx);
        const sway = Math.cos(t + l.phase) * 0.07;
        const size = Math.max(48, minDim * l.scale);
        const normAngle = tang + l.side * (Math.PI * 0.42);
        const dist = size * 0.58;
        return {
          cx: vx + Math.cos(normAngle) * dist,
          cy: vy + Math.sin(normAngle) * dist,
          size,
          angle: tang + l.tilt + sway,
          vx,
          vy,
          pinkAccent: l.side < 0,
        };
      }),
    ];

    // Dense 15° print screen grid.
    const spacing = background ? (width < 640 ? 11.5 : 13) : 9.5;
    const maxR = spacing * (background ? 0.44 : 0.48);
    const angle = (15 * Math.PI) / 180;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const diag = Math.hypot(width, height) * 0.68;
    const cols = Math.ceil((diag * 2) / spacing);
    const rows = Math.ceil((diag * 2) / spacing);
    const cx0 = width * 0.5;
    const cy0 = height * 0.5;

    // Color buckets: pure neutral graphite backing in dark mode so obsidian NEVER turns blue,
    // with Halftone Cyan / Cobalt / Pink strictly forming the ivy leaves & berries!
    const buckets: { color: string; dots: Array<[number, number, number]> }[] = dark
      ? [
          { color: '#1A1B1E', dots: [] }, // sparse ambient micro-dots (neutral obsidian)
          { color: '#2B2E33', dots: [] }, // subtle vine & outer leaf edge (neutral graphite)
          { color: '#007AA3', dots: [] }, // Halftone Cyan ivy body (balanced for dark legibility)
          { color: '#0B3D91', dots: [] }, // Cobalt Deep ivy core shadow
          { color: '#CC498B', dots: [] }, // Halftone Pink ivy berries / tip highlights
        ]
      : [
          { color: '#E3EEF8', dots: [] }, // Ice Mist ambient field
          { color: '#B8DCF2', dots: [] }, // soft outer leaf halftone
          { color: '#00A3D9', dots: [] }, // Halftone Cyan ivy body
          { color: '#0B3D91', dots: [] }, // Cobalt Deep ivy core & vine
          { color: '#FF5CAE', dots: [] }, // Halftone Pink ivy tip / berry overprint
        ];

    for (let r = -Math.floor(rows / 2); r < Math.floor(rows / 2); r++) {
      for (let c = -Math.floor(cols / 2); c < Math.floor(cols / 2); c++) {
        const gx = c * spacing;
        const gy = r * spacing;
        const px = cx0 + gx * cos - gy * sin;
        const py = cy0 + gx * sin + gy * cos;
        if (px < -spacing || px > width + spacing || py < -spacing || py > height + spacing) {
          continue;
        }

        const u = (px + 40) / (width + 80);
        // Distance to climbing ivy vines (organic tendrils).
        const [, pvy] = primaryVine(u);
        const [, svy] = secondaryVine(u);
        const dVine1 = Math.abs(py - pvy);
        const dVine2 = Math.abs(py - svy);
        const vineDensity = Math.max(
          0,
          1 - Math.min(dVine1 / 9, dVine2 / 7.5)
        );

        // Max leaf density across all swaying ivy leaves.
        let leafD = 0;
        let inPinkZone = false;
        for (const leaf of leafGeom) {
          const d = ivyLeafDensity(px, py, leaf.cx, leaf.cy, leaf.size, leaf.angle);
          if (d > leafD) {
            leafD = d;
            inPinkZone = leaf.pinkAccent && d > 0.25 && d < 0.62;
          }
          // Subtle petiole stem connecting leaf heart back to its vine.
          const sdx = leaf.cx - leaf.vx;
          const sdy = leaf.cy - leaf.vy;
          const len2 = sdx * sdx + sdy * sdy;
          if (len2 > 1) {
            const proj = Math.max(0, Math.min(1, ((px - leaf.vx) * sdx + (py - leaf.vy) * sdy) / len2));
            const stemDist = Math.hypot(px - (leaf.vx + sdx * proj), py - (leaf.vy + sdy * proj));
            if (stemDist < 5.5) {
              leafD = Math.max(leafD, (1 - stemDist / 5.5) * 0.68);
            }
          }
        }

        const combined = Math.max(leafD, vineDensity * 0.72);
        const ambientPulse =
          0.11 + 0.08 * Math.sin(px * 0.011 + py * 0.008 + t);

        const density = combined > 0.04 ? Math.min(1, combined) : ambientPulse;
        const radius = maxR * density;
        if (radius < 0.85) continue;

        if (combined <= 0.04) {
          buckets[0].dots.push([px, py, radius]);
        } else if (inPinkZone && Math.sin(px * 0.04 + py * 0.04 + t) > 0.55) {
          buckets[4].dots.push([px, py, radius * 0.96]);
        } else if (combined > 0.76) {
          buckets[3].dots.push([px, py, radius]);
        } else if (combined > 0.34) {
          buckets[2].dots.push([px, py, radius]);
        } else {
          buckets[1].dots.push([px, py, radius * 0.92]);
        }
      }
    }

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
  }

  function resize() {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    width = Math.max(1, Math.floor(rect.width));
    height = Math.max(1, Math.floor(rect.height));
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvasEl.width = Math.floor(width * dpr);
    canvasEl.height = Math.floor(height * dpr);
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
        lastPhase = ((now - startTime) % LOOP_MS) / LOOP_MS;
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
