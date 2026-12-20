<script lang="ts">
  import { onMount } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    /** Progress value (0–1) or paused override for the editorial scrubber. */
    paused?: boolean;
    /** Optional callback receiving normalized 0..1 loop phase. */
    onPhase?: (phase: number) => void;
    /** Height CSS class. */
    heightClass?: string;
    /** Full-viewport subtle ambient background mode. */
    background?: boolean;
  }

  let { paused = false, onPhase, heightClass = 'h-full', background = false }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let width = 0;
  let height = 0;
  let dpr = 1;
  let rafId = 0;
  let startTime = 0;
  let lastPhase = 0;
  const LOOP_MS = 20_000;

  function isDarkMode(): boolean {
    const attr = document.documentElement.dataset.theme;
    if (attr === 'dark') return true;
    if (attr === 'light') return false;
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }

  /**
   * Procedural halftone print renderer — ZERO gradients.
   * Renders solid circles on a classic rotated print screen angle (~15 deg)
   * modulating radius via layered wave interference in #00A3D9 (Halftone Cyan),
   * #0B3D91 (Cobalt Deep), and #FF5CAE (Halftone Pink) over solid canvas color.
   */
  function drawFrame(phase: number) {
    if (!canvasEl || width === 0 || height === 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const dark = isDarkMode();
    const t = phase * Math.PI * 2;

    // Solid flat backdrop — zero gradients.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = dark ? '#0D0E11' : '#F8F9FB';
    ctx.fillRect(0, 0, width, height);

    const spacing = background ? (width < 640 ? 13 : 15) : width < 520 ? 9.5 : 10.5;
    const maxR = spacing * (background ? 0.42 : 0.49);
    const angle = (15 * Math.PI) / 180;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const diag = Math.hypot(width, height) * 0.7;

    const cols = Math.ceil((diag * 2) / spacing);
    const rows = Math.ceil((diag * 2) / spacing);
    const cx = width * 0.5;
    const cy = height * 0.5;

    // Color buckets so we batch fill calls (fast, crisp 60fps).
    // In dark background mode, keep base dots neutral graphite so obsidian never turns blue,
    // using Halftone Cyan / Pink strictly for sparse wave accents.
    const buckets: { color: string; dots: Array<[number, number, number]> }[] = background
      ? [
          { color: dark ? '#1B1C20' : '#DCEEFB', dots: [] },
          { color: dark ? '#25272C' : '#8FD8F0', dots: [] },
          { color: dark ? '#1B495E' : '#B0C8EE', dots: [] },
          { color: dark ? '#5A2240' : '#FBB2D6', dots: [] },
        ]
      : [
          { color: dark ? '#222429' : '#CFE9FA', dots: [] },
          { color: '#00A3D9', dots: [] },
          { color: dark ? '#2E6AD6' : '#0B3D91', dots: [] },
          { color: '#FF5CAE', dots: [] },
        ];

    for (let r = -Math.floor(rows / 2); r < Math.floor(rows / 2); r++) {
      for (let c = -Math.floor(cols / 2); c < Math.floor(cols / 2); c++) {
        const gx = c * spacing;
        const gy = r * spacing;
        const px = cx + gx * cos - gy * sin;
        const py = cy + gx * sin + gy * cos;

        if (px < -spacing || px > width + spacing || py < -spacing || py > height + spacing) {
          continue;
        }

        const nx = px / width;
        const ny = py / height;

        // Sweeping editorial print wave with an open diagonal white/obsidian rift.
        const w1 = Math.sin(nx * 4.4 - ny * 2.2 + t);
        const w2 = Math.cos(nx * 2.8 + ny * 3.9 - t * 1.0);
        const w3 = Math.sin((nx + ny) * 3.2 + Math.sin(t) * 1.4);
        const band = 0.52 + 0.34 * w1 + 0.24 * w2 + 0.14 * w3;

        // Carve a soft diagonal highlight slash reminiscent of the Halftone Cyan print.
        const riftDist = Math.abs(ny - (0.38 + (nx - 0.5) * 0.42 + Math.sin(t) * 0.08));
        const rift = Math.min(1, Math.pow(riftDist / (background ? 0.24 : 0.17), 1.8));
        const density = Math.max(0, Math.min(1, band * rift * (background ? 0.88 : 1)));

        const radius = maxR * density;
        if (radius < (background ? 0.9 : 0.75)) continue;

        // Select ink color by wave phase + subtle corner pink overprint.
        const pinkWave = Math.sin(nx * 5.2 - ny * 3.1 - t + 1.2) * (1 - nx * 0.45);
        if (pinkWave > 0.78 && density > 0.46) {
          buckets[3].dots.push([px, py, radius * 0.94]);
        } else if (density > 0.74 && ny > 0.42) {
          buckets[2].dots.push([px, py, radius]);
        } else if (density > 0.34) {
          buckets[1].dots.push([px, py, radius]);
        } else {
          buckets[0].dots.push([px, py, radius * 0.9]);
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
    startTime = performance.now();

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

    drawFrame(0.38);
    lastPhase = 0.38;
    onPhase?.(lastPhase);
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

  export function scrubTo(phase: number) {
    lastPhase = Math.max(0, Math.min(1, phase));
    startTime = performance.now() - lastPhase * LOOP_MS;
    drawFrame(lastPhase);
    onPhase?.(lastPhase);
  }
</script>

<canvas
  bind:this={canvasEl}
  class="block w-full {heightClass}"
  aria-hidden="true"
></canvas>
