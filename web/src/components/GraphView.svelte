<script lang="ts">
  import { onMount } from 'svelte';
  import type { InspectReport } from '../lib/types';
  import { agentColor, fileName, prefersReducedMotion } from '../lib/api';

  interface Props {
    report: InspectReport | null;
  }

  let { report }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let filterMode = $state<'all' | 'shared'>('all');
  let selectedId = $state<string | null>(null);
  let hoveredId = $state<string | null>(null);
  let zoomDisplay = $state(100);

  interface Node3D {
    id: string;
    label: string;
    kind: 'agent' | 'entry';
    agentKey?: string;
    agents: string[];
    shared: boolean;
    x: number;
    y: number;
    z: number;
    radius: number;
    count?: number;
  }

  interface Edge3D {
    from: Node3D;
    to: Node3D;
    agentKey: string;
  }

  interface Projected {
    node: Node3D;
    sx: number;
    sy: number;
    sz: number;
    scale: number;
    r: number;
  }

  // Deterministic pseudo-random helper so node positions stay stable across theme/filter switches.
  function hashNum(str: string): number {
    let h = 2166136261;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return ((h >>> 0) % 10000) / 10000;
  }

  const graph = $derived.by(() => {
    const nodes: Node3D[] = [];
    const edges: Edge3D[] = [];
    if (!report) return { nodes, edges, sharedCount: 0, totalEntries: 0 };

    const agentMap = new Map<string, Node3D>();
    const agList = report.agents;
    const hubRadius = 115;

    agList.forEach((a, i) => {
      const angle = (Math.PI * 2 * i) / Math.max(1, agList.length) - Math.PI / 2;
      const n: Node3D = {
        id: `agent:${a.agent}`,
        label: a.display_name,
        kind: 'agent',
        agentKey: a.agent,
        agents: [a.agent],
        shared: false,
        x: Math.cos(angle) * hubRadius,
        y: Math.sin(angle) * hubRadius * 0.62,
        z: Math.sin(angle * 2) * 32,
        radius: 15,
        count: a.entry_count,
      };
      agentMap.set(a.agent, n);
      nodes.push(n);
    });

    const entryMap = new Map<string, { label: string; agents: string[] }>();
    for (const a of agList) {
      for (const e of a.entries) {
        const key = e.canonical_path ?? e.path;
        let rec = entryMap.get(key);
        if (!rec) {
          rec = { label: e.skill?.name ?? fileName(e.path), agents: [] };
          entryMap.set(key, rec);
        }
        if (!rec.agents.includes(a.agent)) rec.agents.push(a.agent);
      }
    }

    const allEntries = [...entryMap.entries()];
    const sharedCount = allEntries.filter(([, r]) => r.agents.length > 1).length;
    const filtered = filterMode === 'shared'
      ? allEntries.filter(([, r]) => r.agents.length > 1)
      : allEntries;

    filtered.forEach(([key, rec], idx) => {
      const linked = rec.agents.map((id) => agentMap.get(id)).filter((n): n is Node3D => Boolean(n));
      if (linked.length === 0) return;

      // Place each entry near the 3D centroid of its linked agents, plus deterministic Fibonacci shell jitter.
      let cx = 0;
      let cy = 0;
      let cz = 0;
      for (const ln of linked) {
        cx += ln.x;
        cy += ln.y;
        cz += ln.z;
      }
      cx /= linked.length;
      cy /= linked.length;
      cz /= linked.length;

      const shared = rec.agents.length > 1;
      const spread = shared ? 86 : 108;
      const phi = Math.acos(1 - 2 * ((idx + 0.5) / Math.max(1, filtered.length)));
      const theta = Math.PI * (1 + Math.sqrt(5)) * idx + hashNum(key) * 0.8;
      const dist = spread * (0.55 + 0.65 * hashNum(key + ':r'));

      const node: Node3D = {
        id: `entry:${key}`,
        label: rec.label,
        kind: 'entry',
        agents: rec.agents,
        shared,
        x: cx * (shared ? 0.45 : 1.05) + Math.sin(phi) * Math.cos(theta) * dist,
        y: cy * (shared ? 0.45 : 1.05) + Math.cos(phi) * dist * 0.78,
        z: cz * 0.4 + Math.sin(phi) * Math.sin(theta) * dist,
        radius: shared ? 7.2 : 4.8,
      };
      nodes.push(node);
      for (const ln of linked) {
        edges.push({ from: ln, to: node, agentKey: ln.agentKey ?? '' });
      }
    });

    return { nodes, edges, sharedCount, totalEntries: allEntries.length };
  });

  const selectedNode = $derived(
    selectedId ? graph.nodes.find((n) => n.id === selectedId) ?? null : null
  );

  // Camera state (3D yaw/pitch/zoom + damped velocities + focus offset).
  let yaw = 0.38;
  let pitch = -0.22;
  let targetYaw = 0.38;
  let targetPitch = -0.22;
  let zoom = 1.0;
  let targetZoom = 1.0;
  let panX = 0;
  let panY = 0;
  let targetPanX = 0;
  let targetPanY = 0;
  let isDragging = $state(false);
  let dragMoved = false;
  let dragStartX = 0;
  let dragStartY = 0;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let pinchStartDist = 0;
  let pinchStartZoom = 1;
  const activePointers = new Map<number, { x: number; y: number }>();

  let width = 1;
  let height = 1;
  let dpr = 1;
  let rafId = 0;
  let lastProjected: Projected[] = [];
  let cachedColors = {
    bg: '#FAFAFB',
    surface: '#FFFFFF',
    text: '#0E0E10',
    muted: '#6E6E78',
    border: '#CFCFD6',
    claude: '#A4284B',
    codex: '#5B3E96',
    antigravity: '#3A5878',
  };

  function readThemeColors() {
    const cs = getComputedStyle(document.documentElement);
    cachedColors = {
      bg: cs.getPropertyValue('--bg-subtle').trim() || '#F1F1F4',
      surface: cs.getPropertyValue('--bg-surface').trim() || '#FFFFFF',
      text: cs.getPropertyValue('--text-primary').trim() || '#0E0E10',
      muted: cs.getPropertyValue('--text-muted').trim() || '#6E6E78',
      border: cs.getPropertyValue('--border-strong').trim() || '#CFCFD6',
      claude: cs.getPropertyValue('--claude').trim() || '#A4284B',
      codex: cs.getPropertyValue('--codex').trim() || '#5B3E96',
      antigravity: cs.getPropertyValue('--antigravity').trim() || '#3A5878',
    };
  }

  function colorForAgent(key?: string): string {
    if (key === 'claude') return cachedColors.claude;
    if (key === 'codex') return cachedColors.codex;
    if (key === 'antigravity') return cachedColors.antigravity;
    return cachedColors.codex;
  }

  function resetView() {
    targetYaw = 0.38;
    targetPitch = -0.22;
    targetZoom = 1.0;
    targetPanX = 0;
    targetPanY = 0;
    selectedId = null;
  }

  function adjustZoom(factor: number) {
    targetZoom = Math.max(0.55, Math.min(3.4, targetZoom * factor));
  }

  function focusNode(node: Node3D) {
    selectedId = selectedId === node.id ? null : node.id;
    if (!selectedId) {
      targetPanX = 0;
      targetPanY = 0;
      return;
    }
    const p = projectPoint(node.x, node.y, node.z);
    targetPanX -= p.sx - width / 2;
    targetPanY -= p.sy - height / 2;
    targetZoom = Math.max(targetZoom, node.kind === 'agent' ? 1.35 : 1.85);
  }

  function projectPoint(x: number, y: number, z: number): { sx: number; sy: number; sz: number; scale: number } {
    const cosY = Math.cos(yaw);
    const sinY = Math.sin(yaw);
    const cosX = Math.cos(pitch);
    const sinX = Math.sin(pitch);

    const x1 = x * cosY - z * sinY;
    const z1 = x * sinY + z * cosY;
    const y2 = y * cosX - z1 * sinX;
    const z2 = y * sinX + z1 * cosX;

    const fov = 560;
    const camZ = 480;
    const depth = Math.max(120, camZ + z2);
    const scale = (fov / depth) * zoom;
    return {
      sx: width / 2 + panX + x1 * scale,
      sy: height / 2 + panY + y2 * scale,
      sz: z2,
      scale,
    };
  }

  function drawPillLabel(
    ctx: CanvasRenderingContext2D,
    text: string,
    cx: number,
    y: number,
    accent: string,
    prominent: boolean
  ) {
    ctx.font = prominent
      ? '600 12px "Instrument Sans Variable", "Instrument Sans", -apple-system, sans-serif'
      : '500 11.5px "Geist Mono Variable", "Geist Mono", ui-monospace, monospace';
    const tw = ctx.measureText(text).width;
    const padX = prominent ? 10 : 8;
    const h = prominent ? 24 : 21;
    const w = tw + padX * 2;
    const rx = h / 2;
    const x = cx - w / 2;

    ctx.beginPath();
    ctx.roundRect(x, y, w, h, rx);
    ctx.fillStyle = cachedColors.surface;
    ctx.fill();
    ctx.lineWidth = prominent ? 1.5 : 1;
    ctx.strokeStyle = prominent ? accent : cachedColors.border;
    ctx.stroke();

    ctx.fillStyle = cachedColors.text;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, cx, y + h / 2 + 0.5);
  }

  function draw() {
    if (!canvasEl || width <= 1 || height <= 1) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = cachedColors.bg;
    ctx.fillRect(0, 0, width, height);

    // Subtle background dot grid to reinforce spatial depth.
    ctx.fillStyle = cachedColors.border;
    ctx.globalAlpha = 0.25;
    const step = 28;
    ctx.beginPath();
    for (let gx = 14; gx < width; gx += step) {
      for (let gy = 14; gy < height; gy += step) {
        ctx.moveTo(gx + 1, gy);
        ctx.arc(gx, gy, 0.9, 0, Math.PI * 2);
      }
    }
    ctx.fill();
    ctx.globalAlpha = 1;

    const projMap = new Map<string, Projected>();
    const projected: Projected[] = graph.nodes.map((node) => {
      const p = projectPoint(node.x, node.y, node.z);
      const item: Projected = {
        node,
        sx: p.sx,
        sy: p.sy,
        sz: p.sz,
        scale: p.scale,
        r: Math.max(3.2, node.radius * p.scale),
      };
      projMap.set(node.id, item);
      return item;
    });

    const activeFocus = hoveredId ?? selectedId;

    // Draw edges back-to-front with depth opacity.
    for (const e of graph.edges) {
      const a = projMap.get(e.from.id);
      const b = projMap.get(e.to.id);
      if (!a || !b) continue;
      const connected = !activeFocus || activeFocus === e.from.id || activeFocus === e.to.id;
      const depthFade = Math.max(0.18, Math.min(1, 1 - (a.sz + b.sz) / 760));
      ctx.beginPath();
      ctx.moveTo(a.sx, a.sy);
      ctx.lineTo(b.sx, b.sy);
      ctx.strokeStyle = colorForAgent(e.agentKey);
      ctx.lineWidth = connected && activeFocus ? 1.9 : e.to.shared ? 1.15 : 0.75;
      ctx.globalAlpha = activeFocus ? (connected ? 0.85 : 0.06) : (e.to.shared ? 0.42 : 0.22) * depthFade;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;

    // Sort nodes back-to-front (painter's algorithm).
    projected.sort((a, b) => b.sz - a.sz);
    lastProjected = projected;

    // Draw spheres.
    for (const p of projected) {
      const isFocused = p.node.id === activeFocus;
      const isLinked =
        !activeFocus ||
        isFocused ||
        p.node.agents.some((ag) => `agent:${ag}` === activeFocus) ||
        (activeFocus.startsWith('entry:') &&
          graph.nodes.find((n) => n.id === activeFocus)?.agents.includes(p.node.agentKey ?? ''));

      const accent = p.node.kind === 'agent'
        ? colorForAgent(p.node.agentKey)
        : p.node.shared
          ? cachedColors.claude
          : colorForAgent(p.node.agents[0]);

      const depthAlpha = Math.max(0.32, Math.min(1, 1 - p.sz / 520));
      ctx.globalAlpha = activeFocus ? (isLinked ? 1 : 0.14) : depthAlpha;

      // Crisp soft halo when hovered or selected.
      if (isFocused) {
        ctx.beginPath();
        ctx.arc(p.sx, p.sy, p.r + 7, 0, Math.PI * 2);
        ctx.fillStyle = accent;
        ctx.globalAlpha = 0.18;
        ctx.fill();
        ctx.globalAlpha = 1;
      }

      ctx.beginPath();
      ctx.arc(p.sx, p.sy, isFocused ? p.r + 2 : p.r, 0, Math.PI * 2);
      ctx.fillStyle = p.node.kind === 'agent' ? cachedColors.surface : accent;
      ctx.fill();

      if (p.node.kind === 'agent') {
        ctx.lineWidth = isFocused ? 3 : 2.2;
        ctx.strokeStyle = accent;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(p.sx, p.sy, Math.max(3.5, p.r * 0.42), 0, Math.PI * 2);
        ctx.fillStyle = accent;
        ctx.fill();
      } else if (isFocused) {
        ctx.lineWidth = 2;
        ctx.strokeStyle = cachedColors.surface;
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;

    // Collision-free pill labels: always show Agent hubs + hovered/selected; reveal front entries when zoomed in!
    const placedBoxes: Array<{ x1: number; y1: number; x2: number; y2: number }> = [];
    const overlaps = (x1: number, y1: number, x2: number, y2: number) =>
      placedBoxes.some((b) => !(x2 < b.x1 || x1 > b.x2 || y2 < b.y1 || y1 > b.y2));

    const labelCandidates = [...projected].sort((a, b) => {
      const score = (p: Projected) =>
        p.node.id === hoveredId || p.node.id === selectedId
          ? 1000
          : p.node.kind === 'agent'
            ? 500
            : p.node.shared
              ? 100 - p.sz * 0.1
              : 10 - p.sz * 0.1;
      return score(b) - score(a);
    });

    for (const p of labelCandidates) {
      const isHero = p.node.id === hoveredId || p.node.id === selectedId;
      const isAgent = p.node.kind === 'agent';
      const showEntryLabel = zoom >= 1.38 && p.sz < 95 && (!activeFocus || p.node.agents.some((ag) => `agent:${ag}` === activeFocus));
      if (!isHero && !isAgent && !showEntryLabel) continue;

      const text = isAgent
        ? `${p.node.label} · ${p.node.count}`
        : p.node.label.length > 26
          ? `${p.node.label.slice(0, 25)}…`
          : p.node.label;
      const estW = text.length * (isAgent || isHero ? 7.2 : 6.6) + 22;
      const h = isAgent || isHero ? 24 : 21;
      const ly = p.sy + p.r + 8;
      const x1 = p.sx - estW / 2 - 4;
      const x2 = p.sx + estW / 2 + 4;
      const y1 = ly - 3;
      const y2 = ly + h + 3;

      if (!isHero && overlaps(x1, y1, x2, y2)) continue;
      placedBoxes.push({ x1, y1, x2, y2 });
      const accent = isAgent
        ? colorForAgent(p.node.agentKey)
        : p.node.shared
          ? cachedColors.claude
          : colorForAgent(p.node.agents[0]);
      drawPillLabel(ctx, text, p.sx, ly, accent, isAgent || isHero);
    }
  }

  function hitTest(clientX: number, clientY: number): Projected | null {
    if (!canvasEl) return null;
    const rect = canvasEl.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    // Test front-most nodes first.
    for (let i = lastProjected.length - 1; i >= 0; i--) {
      const p = lastProjected[i];
      const hitR = Math.max(12, p.r + 6);
      if (Math.hypot(x - p.sx, y - p.sy) <= hitR) {
        return p;
      }
    }
    return null;
  }

  function onPointerDown(e: PointerEvent) {
    canvasEl?.setPointerCapture?.(e.pointerId);
    activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (activePointers.size === 2) {
      const pts = [...activePointers.values()];
      pinchStartDist = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      pinchStartZoom = targetZoom;
      return;
    }
    isDragging = true;
    dragMoved = false;
    dragStartX = e.clientX;
    dragStartY = e.clientY;
    lastPointerX = e.clientX;
    lastPointerY = e.clientY;
  }

  function onPointerMove(e: PointerEvent) {
    if (activePointers.has(e.pointerId)) {
      activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    }
    if (activePointers.size === 2) {
      const pts = [...activePointers.values()];
      const d = Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
      if (pinchStartDist > 0) {
        targetZoom = Math.max(0.55, Math.min(3.4, (pinchStartZoom * d) / pinchStartDist));
      }
      dragMoved = true;
      return;
    }
    if (isDragging) {
      const dx = e.clientX - lastPointerX;
      const dy = e.clientY - lastPointerY;
      lastPointerX = e.clientX;
      lastPointerY = e.clientY;
      if (Math.hypot(e.clientX - dragStartX, e.clientY - dragStartY) > 4) {
        dragMoved = true;
      }
      targetYaw += dx * 0.0065;
      targetPitch = Math.max(-1.25, Math.min(1.25, targetPitch + dy * 0.0065));
      return;
    }
    const hit = hitTest(e.clientX, e.clientY);
    hoveredId = hit ? hit.node.id : null;
  }

  function onPointerUp(e: PointerEvent) {
    activePointers.delete(e.pointerId);
    canvasEl?.releasePointerCapture?.(e.pointerId);
    if (activePointers.size > 0) return;
    const wasClick = !dragMoved;
    isDragging = false;
    if (wasClick) {
      const hit = hitTest(e.clientX, e.clientY);
      if (hit) focusNode(hit.node);
      else selectedId = null;
    }
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    adjustZoom(factor);
  }

  function resize() {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    width = Math.max(1, Math.floor(rect.width));
    height = Math.max(1, Math.floor(rect.height));
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvasEl.width = Math.floor(width * dpr);
    canvasEl.height = Math.floor(height * dpr);
    readThemeColors();
    draw();
  }

  onMount(() => {
    resize();
    const ro = new ResizeObserver(resize);
    if (canvasEl) ro.observe(canvasEl);

    const mo = new MutationObserver(() => {
      readThemeColors();
      draw();
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => {
      readThemeColors();
      draw();
    };
    mq.addEventListener('change', onScheme);

    const reduced = prefersReducedMotion();
    function tick() {
      // Gentle ambient 3D rotation when idle (pauses while dragging or inspecting a node).
      if (!isDragging && !selectedId && !hoveredId && !reduced) {
        targetYaw += 0.0014;
      }
      const ease = 0.14;
      yaw += (targetYaw - yaw) * ease;
      pitch += (targetPitch - pitch) * ease;
      zoom += (targetZoom - zoom) * ease;
      panX += (targetPanX - panX) * ease;
      panY += (targetPanY - panY) * ease;
      const pct = Math.round(zoom * 100);
      if (pct !== zoomDisplay) zoomDisplay = pct;
      draw();
      rafId = requestAnimationFrame(tick);
    }
    rafId = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
      mo.disconnect();
      mq.removeEventListener('change', onScheme);
    };
  });
</script>

<section class="surface p-4 sm:p-5 space-y-3.5">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-[20px] font-bold tracking-tight m-0">Shared Relationship Graph</h2>
      <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0 mt-0.5">
        Drag to orbit in 3D, scroll or pinch to zoom into clusters, and click any node to focus.
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'all' ? 'pill-accent' : 'pill-neutral'}"
        onclick={() => {
          filterMode = 'all';
          selectedId = null;
        }}
      >All ({graph.totalEntries})</button>
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'shared' ? 'pill-err' : 'pill-neutral'}"
        onclick={() => {
          filterMode = 'shared';
          selectedId = null;
        }}
      >
        <span class="swatch-dot !w-2 !h-2" style="background: var(--ht-pink);"></span>
        Shared ({graph.sharedCount})
      </button>
    </div>
  </div>

  <!-- Compact interactive 3D constellation viewport (fits cleanly inside one screen!) -->
  <div class="relative rounded-[16px] overflow-hidden border border-[var(--border)] bg-[var(--bg-subtle)]">
    <canvas
      bind:this={canvasEl}
      class="block w-full h-[380px] sm:h-[460px] md:h-[520px] {isDragging ? 'cursor-grabbing' : hoveredId ? 'cursor-pointer' : 'cursor-grab'}"
      style="touch-action: none;"
      aria-label="Interactive 3D context relationship constellation"
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onpointerleave={() => (hoveredId = null)}
      onwheel={onWheel}
    ></canvas>

    <!-- Floating zoom controls (concentric radii, uniform height pills) -->
    <div class="absolute bottom-3 right-3 flex items-center gap-1.5">
      <button type="button" class="btn btn-sm !min-w-0 !px-3" onclick={() => adjustZoom(0.8)} aria-label="Zoom out">−</button>
      <button type="button" class="btn btn-sm !min-w-0 !px-3 num" onclick={resetView} title="Reset 3D camera">{zoomDisplay}%</button>
      <button type="button" class="btn btn-sm !min-w-0 !px-3" onclick={() => adjustZoom(1.25)} aria-label="Zoom in">+</button>
    </div>

    <!-- Floating selected-node detail badge -->
    {#if selectedNode}
      <div class="absolute bottom-3 left-3 max-w-[calc(100%-156px)] surface px-3.5 py-2.5 flex items-center gap-2.5">
        <span
          class="swatch-dot shrink-0"
          style="background: {selectedNode.kind === 'agent' ? agentColor(selectedNode.agentKey ?? '') : selectedNode.shared ? 'var(--ht-pink)' : agentColor(selectedNode.agents[0])};"
        ></span>
        <div class="min-w-0">
          <div class="mono text-[13px] font-semibold truncate">{selectedNode.label}</div>
          <div class="text-[12px] text-[var(--text-muted)] truncate">
            {selectedNode.kind === 'agent'
              ? `${selectedNode.count} connected entries`
              : `${selectedNode.shared ? 'Shared by' : 'Loaded by'} ${selectedNode.agents.join(', ')}`}
          </div>
        </div>
        <button type="button" class="btn btn-sm !min-w-0 !px-2.5 shrink-0" onclick={() => { selectedId = null; targetPanX = 0; targetPanY = 0; }}>Clear</button>
      </div>
    {/if}
  </div>
</section>
