<script lang="ts">
  import { onMount } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import type { InspectReport } from '../lib/types';
  import { agentColor, fileName, prefersReducedMotion } from '../lib/api';

  interface Props {
    report: InspectReport | null;
  }

  let { report }: Props = $props();
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let filterMode = $state<'all' | 'shared'>('all');
  let agentIsolation = $state<string>('all');
  let navSearch = $state('');
  let selectedId = $state<string | null>(null);
  let hoveredId = $state<string | null>(null);
  let mobileDetailOpen = $state(false);
  let zoomDisplay = $state(100);
  let isDragging = $state(false);
  let autoOrbit = $state(false);

  interface Node3D {
    id: string;
    label: string;
    kind: 'agent' | 'entry';
    entryKind?: string;
    scope?: string;
    agentKey?: string;
    agents: string[];
    shared: boolean;
    x: number;
    y: number;
    z: number;
    radius: number;
    count?: number;
    /** Smoothed per-node visual opacity (eliminates flashing!). */
    alpha: number;
    labelAlpha: number;
  }

  interface Edge3D {
    from: Node3D;
    to: Node3D;
    agentKey: string;
    alpha: number;
  }

  interface Projected {
    node: Node3D;
    sx: number;
    sy: number;
    sz: number;
    scale: number;
    r: number;
  }

  function hashNum(str: string): number {
    let h = 2166136261;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return ((h >>> 0) % 10000) / 10000;
  }

  // Build well-separated 3D constellation using deterministic placement + 3D force relaxation.
  const graph = $derived.by(() => {
    const nodes: Node3D[] = [];
    const edges: Edge3D[] = [];
    if (!report) return { nodes, edges, sharedCount: 0, totalEntries: 0, agents: [] as Node3D[] };

    const agentMap = new Map<string, Node3D>();
    const agList = report.agents;
    // Spread the 3 agent hubs cleanly across a wide horizontal-tilted triangle in 3D space.
    const hubPositions = [
      { x: -245, y: -65, z: 45 },
      { x: 245, y: -45, z: -55 },
      { x: 0, y: 155, z: 95 },
    ];

    const agents: Node3D[] = [];
    agList.forEach((a, i) => {
      const pos = hubPositions[i] ?? {
        x: Math.cos((Math.PI * 2 * i) / Math.max(1, agList.length)) * 240,
        y: Math.sin((Math.PI * 2 * i) / Math.max(1, agList.length)) * 140,
        z: (i % 2 === 0 ? 1 : -1) * 50,
      };
      const n: Node3D = {
        id: `agent:${a.agent}`,
        label: a.display_name,
        kind: 'agent',
        agentKey: a.agent,
        agents: [a.agent],
        shared: false,
        x: pos.x,
        y: pos.y,
        z: pos.z,
        radius: 22,
        count: a.entry_count,
        alpha: 1,
        labelAlpha: 1,
      };
      agentMap.set(a.agent, n);
      nodes.push(n);
      agents.push(n);
    });

    const entryMap = new Map<string, { label: string; kind: string; scope: string; agents: string[] }>();
    for (const a of agList) {
      for (const e of a.entries) {
        const key = e.canonical_path ?? e.path;
        let rec = entryMap.get(key);
        if (!rec) {
          rec = { label: e.skill?.name ?? fileName(e.path), kind: e.kind, scope: e.scope, agents: [] };
          entryMap.set(key, rec);
        }
        if (!rec.agents.includes(a.agent)) rec.agents.push(a.agent);
      }
    }

    const allEntries = [...entryMap.entries()];
    const sharedCount = allEntries.filter(([, r]) => r.agents.length > 1).length;
    const filtered = allEntries.filter(([, r]) => {
      if (filterMode === 'shared' && r.agents.length <= 1) return false;
      if (agentIsolation !== 'all' && !r.agents.includes(agentIsolation)) return false;
      return true;
    });

    const entryNodes: Node3D[] = [];
    filtered.forEach(([key, rec], idx) => {
      const linked = rec.agents.map((id) => agentMap.get(id)).filter((n): n is Node3D => Boolean(n));
      if (linked.length === 0) return;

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
      const phi = Math.acos(1 - 2 * ((idx + 0.5) / Math.max(1, filtered.length)));
      const theta = Math.PI * (1 + Math.sqrt(5)) * idx + hashNum(key) * 0.6;
      const spread = shared ? 115 : 145;
      const r = spread * (0.65 + 0.55 * hashNum(key + ':r'));

      const node: Node3D = {
        id: `entry:${key}`,
        label: rec.label,
        kind: 'entry',
        entryKind: rec.kind,
        scope: rec.scope,
        agents: rec.agents,
        shared,
        x: cx * (shared ? 0.52 : 1.1) + Math.sin(phi) * Math.cos(theta) * r,
        y: cy * (shared ? 0.52 : 1.1) + Math.cos(phi) * r * 0.72,
        z: cz * 0.55 + Math.sin(phi) * Math.sin(theta) * r,
        radius: shared ? 9.5 : 6.5,
        alpha: 1,
        labelAlpha: 0,
      };
      nodes.push(node);
      entryNodes.push(node);
      for (const ln of linked) {
        edges.push({ from: ln, to: node, agentKey: ln.agentKey ?? '', alpha: shared ? 0.48 : 0.24 });
      }
    });

    // Deterministic 3D repulsion relaxation so nodes NEVER clump into a tangled ball.
    const minDist = 64;
    for (let iter = 0; iter < 32; iter++) {
      for (let i = 0; i < entryNodes.length; i++) {
        const a = entryNodes[i];
        // Repel from every other entry.
        for (let j = i + 1; j < entryNodes.length; j++) {
          const b = entryNodes[j];
          let dx = b.x - a.x;
          let dy = b.y - a.y;
          let dz = b.z - a.z;
          const dist = Math.hypot(dx, dy, dz) || 0.01;
          if (dist < minDist) {
            const push = ((minDist - dist) / dist) * 0.36;
            dx *= push;
            dy *= push;
            dz *= push;
            a.x -= dx;
            a.y -= dy;
            a.z -= dz;
            b.x += dx;
            b.y += dy;
            b.z += dz;
          }
        }
        // Keep comfortable breathing room around the 3 agent hubs.
        for (const hub of agents) {
          let dx = a.x - hub.x;
          let dy = a.y - hub.y;
          let dz = a.z - hub.z;
          const dist = Math.hypot(dx, dy, dz) || 0.01;
          const hubGap = 86;
          if (dist < hubGap) {
            const push = ((hubGap - dist) / dist) * 0.5;
            a.x += dx * push;
            a.y += dy * push;
            a.z += dz * push;
          }
        }
        // Soft pull back toward centroid of linked agents to keep clusters meaningful.
        let tx = 0;
        let ty = 0;
        let tz = 0;
        let cnt = 0;
        for (const agId of a.agents) {
          const hub = agentMap.get(agId);
          if (hub) {
            tx += hub.x;
            ty += hub.y;
            tz += hub.z;
            cnt++;
          }
        }
        if (cnt > 0) {
          tx /= cnt;
          ty /= cnt;
          tz /= cnt;
          a.x += (tx - a.x) * 0.025;
          a.y += (ty - a.y) * 0.025;
          a.z += (tz - a.z) * 0.025;
        }
      }
    }

    return { nodes, edges, sharedCount, totalEntries: allEntries.length, agents };
  });

  const navItems = $derived.by(() => {
    const q = navSearch.trim().toLowerCase();
    return graph.nodes
      .filter((n) => n.kind === 'entry')
      .filter((n) => !q || n.label.toLowerCase().includes(q) || n.agents.some((a) => a.includes(q)))
      .sort((a, b) => Number(b.shared) - Number(a.shared) || a.label.localeCompare(b.label));
  });

  const selectedNode = $derived(
    selectedId ? graph.nodes.find((n) => n.id === selectedId) ?? null : null
  );

  // Camera state with smooth damped motion & auto-fit scale.
  let yaw = 0.24;
  let pitch = -0.14;
  let targetYaw = 0.24;
  let targetPitch = -0.14;
  let zoom = 1.0;
  let targetZoom = 1.0;
  let panX = 0;
  let panY = 0;
  let targetPanX = 0;
  let targetPanY = 0;
  let baseFitScale = 1.0;

  let dragMode: 'orbit' | 'pan' | null = null;
  let dragMoved = false;
  let dragStartX = 0;
  let dragStartY = 0;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let lastClickTime = 0;
  let pinchStartDist = 0;
  let pinchStartZoom = 1;
  const activePointers = new Map<number, { x: number; y: number }>();

  let width = 1;
  let height = 1;
  let dpr = 1;
  let rafId = 0;
  let lastProjected: Projected[] = [];
  let cachedColors = {
    bg: '#F4F4F7',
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

  function agentDisplayName(key: string): string {
    return graph.agents.find((a) => a.agentKey === key)?.label ?? key;
  }

  function computeBaseFit() {
    // Fit the full 3D constellation comfortably to ~76% of the canvas viewport on every device.
    const spanX = 680;
    const spanY = 480;
    baseFitScale = Math.max(0.45, Math.min(1.55, Math.min((width * 0.8) / spanX, (height * 0.78) / spanY)));
  }

  function resetView() {
    targetYaw = 0.24;
    targetPitch = -0.14;
    targetZoom = 1.0;
    targetPanX = 0;
    targetPanY = 0;
    selectedId = null;
    mobileDetailOpen = false;
  }

  function adjustZoom(factor: number, anchorX?: number, anchorY?: number) {
    const nextZoom = Math.max(0.6, Math.min(3.8, targetZoom * factor));
    const ratio = nextZoom / targetZoom;
    if (anchorX !== undefined && anchorY !== undefined) {
      // Zoom smoothly toward the cursor position.
      const dx = anchorX - (width / 2 + targetPanX);
      const dy = anchorY - (height / 2 + targetPanY);
      targetPanX -= dx * (ratio - 1);
      targetPanY -= dy * (ratio - 1);
    }
    targetZoom = nextZoom;
  }

  function projectRaw(x: number, y: number, z: number, useYaw: number, usePitch: number, useZoom: number, usePanX: number, usePanY: number) {
    const cosY = Math.cos(useYaw);
    const sinY = Math.sin(useYaw);
    const cosX = Math.cos(usePitch);
    const sinX = Math.sin(usePitch);

    const x1 = x * cosY - z * sinY;
    const z1 = x * sinY + z * cosY;
    const y2 = y * cosX - z1 * sinX;
    const z2 = y * sinX + z1 * cosX;

    const fov = 820;
    const camZ = 820;
    const depth = Math.max(180, camZ + z2);
    const scale = (fov / depth) * baseFitScale * useZoom;
    return {
      sx: width / 2 + usePanX + x1 * scale,
      sy: height / 2 + usePanY + y2 * scale,
      sz: z2,
      scale,
    };
  }

  function focusNode(node: Node3D, zoomLevel?: number, openMobileSheet = false) {
    if (selectedId === node.id && !openMobileSheet) {
      selectedId = null;
      targetPanX = 0;
      targetPanY = 0;
      targetZoom = 1.0;
      return;
    }
    selectedId = node.id;
    const desiredZoom = zoomLevel ?? Math.max(targetZoom, node.kind === 'agent' ? 1.25 : 1.75);
    const p = projectRaw(node.x, node.y, node.z, targetYaw, targetPitch, desiredZoom, 0, 0);
    targetZoom = desiredZoom;
    targetPanX = -(p.sx - width / 2);
    targetPanY = -(p.sy - height / 2);
    if (openMobileSheet && window.innerWidth < 768) {
      mobileDetailOpen = true;
    }
  }

  function drawPillLabel(
    ctx: CanvasRenderingContext2D,
    text: string,
    cx: number,
    y: number,
    accent: string,
    prominent: boolean,
    alpha: number
  ) {
    if (alpha <= 0.04) return;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.font = prominent
      ? '600 12.5px "Instrument Sans Variable", "Instrument Sans", -apple-system, sans-serif'
      : '500 11.5px "Geist Mono Variable", "Geist Mono", ui-monospace, monospace';
    const tw = ctx.measureText(text).width;
    const padX = prominent ? 11 : 8;
    const h = prominent ? 25 : 22;
    const w = tw + padX * 2;
    const rx = h / 2;
    const x = cx - w / 2;

    ctx.beginPath();
    ctx.roundRect(x, y, w, h, rx);
    ctx.fillStyle = cachedColors.surface;
    ctx.fill();
    ctx.lineWidth = prominent ? 1.6 : 1;
    ctx.strokeStyle = prominent ? accent : cachedColors.border;
    ctx.stroke();

    ctx.fillStyle = cachedColors.text;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(text, cx, y + h / 2 + 0.5);
    ctx.restore();
  }

  function nodeMatchesFocus(node: Node3D, focusId: string | null): boolean {
    if (!focusId) return true;
    if (node.id === focusId) return true;
    if (focusId.startsWith('agent:')) {
      return node.agents.includes(focusId.slice(6));
    }
    const target = graph.nodes.find((n) => n.id === focusId);
    if (target && node.kind === 'agent' && node.agentKey) {
      return target.agents.includes(node.agentKey);
    }
    return false;
  }

  function draw() {
    if (!canvasEl || width <= 1 || height <= 1) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = cachedColors.bg;
    ctx.fillRect(0, 0, width, height);

    // Subtle spatial dot matrix.
    ctx.fillStyle = cachedColors.border;
    ctx.globalAlpha = 0.28;
    const step = 30;
    ctx.beginPath();
    for (let gx = 15; gx < width; gx += step) {
      for (let gy = 15; gy < height; gy += step) {
        ctx.moveTo(gx + 0.9, gy);
        ctx.arc(gx, gy, 0.9, 0, Math.PI * 2);
      }
    }
    ctx.fill();
    ctx.globalAlpha = 1;

    const projMap = new Map<string, Projected>();
    const projected: Projected[] = graph.nodes.map((node) => {
      const p = projectRaw(node.x, node.y, node.z, yaw, pitch, zoom, panX, panY);
      const item: Projected = {
        node,
        sx: p.sx,
        sy: p.sy,
        sz: p.sz,
        scale: p.scale,
        r: Math.max(4, node.radius * Math.min(1.5, Math.max(0.75, p.scale))),
      };
      projMap.set(node.id, item);
      return item;
    });

    // Only explicit selection OR active non-auto-rotating hover dims unrelated nodes (eliminates strobe!).
    const activeFocus = selectedId ?? (!autoOrbit ? hoveredId : null);

    // Smoothly lerp edge opacities so hovering/clicking glides effortlessly (zero flashing!).
    for (const e of graph.edges) {
      const a = projMap.get(e.from.id);
      const b = projMap.get(e.to.id);
      if (!a || !b) continue;
      const connected = !activeFocus || activeFocus === e.from.id || activeFocus === e.to.id;
      const depthFade = Math.max(0.28, Math.min(1, 1 - (a.sz + b.sz) / 1100));
      const targetAlpha = activeFocus
        ? connected
          ? 0.88
          : 0.05
        : (e.to.shared ? 0.5 : 0.24) * depthFade;
      e.alpha += (targetAlpha - e.alpha) * 0.22;

      ctx.beginPath();
      ctx.moveTo(a.sx, a.sy);
      ctx.lineTo(b.sx, b.sy);
      ctx.strokeStyle = colorForAgent(e.agentKey);
      ctx.lineWidth = activeFocus && connected ? 2.1 : e.to.shared ? 1.35 : 0.9;
      ctx.globalAlpha = e.alpha;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;

    projected.sort((a, b) => b.sz - a.sz);
    lastProjected = projected;

    // Smoothly lerp node opacities & draw spheres.
    for (const p of projected) {
      const isHero = p.node.id === selectedId || p.node.id === hoveredId;
      const matched = nodeMatchesFocus(p.node, activeFocus);
      const depthAlpha = Math.max(0.45, Math.min(1, 1 - p.sz / 820));
      const targetAlpha = activeFocus ? (matched ? 1 : 0.16) : depthAlpha;
      p.node.alpha += (targetAlpha - p.node.alpha) * 0.22;

      const accent = p.node.kind === 'agent'
        ? colorForAgent(p.node.agentKey)
        : p.node.shared
          ? cachedColors.claude
          : colorForAgent(p.node.agents[0]);

      ctx.globalAlpha = p.node.alpha;
      if (isHero) {
        ctx.beginPath();
        ctx.arc(p.sx, p.sy, p.r + 8, 0, Math.PI * 2);
        ctx.fillStyle = accent;
        ctx.globalAlpha = p.node.alpha * 0.18;
        ctx.fill();
        ctx.globalAlpha = p.node.alpha;
      }

      ctx.beginPath();
      ctx.arc(p.sx, p.sy, isHero ? p.r + 2.5 : p.r, 0, Math.PI * 2);
      ctx.fillStyle = p.node.kind === 'agent' ? cachedColors.surface : accent;
      ctx.fill();

      if (p.node.kind === 'agent') {
        ctx.lineWidth = isHero ? 3.2 : 2.5;
        ctx.strokeStyle = accent;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(p.sx, p.sy, Math.max(4, p.r * 0.42), 0, Math.PI * 2);
        ctx.fillStyle = accent;
        ctx.fill();
      } else if (p.node.shared || isHero) {
        ctx.lineWidth = 1.6;
        ctx.strokeStyle = cachedColors.surface;
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;

    // Collision-free pill labels with smooth fade-in/out.
    const placedBoxes: Array<{ x1: number; y1: number; x2: number; y2: number }> = [];
    const overlaps = (x1: number, y1: number, x2: number, y2: number) =>
      placedBoxes.some((b) => !(x2 < b.x1 || x1 > b.x2 || y2 < b.y1 || y1 > b.y2));

    const labelCandidates = [...projected].sort((a, b) => {
      const score = (p: Projected) =>
        p.node.id === selectedId
          ? 2000
          : p.node.id === hoveredId
            ? 1500
            : p.node.kind === 'agent'
              ? 800
              : p.node.shared
                ? 200 - p.sz * 0.1
                : 50 - p.sz * 0.1;
      return score(b) - score(a);
    });

    for (const p of labelCandidates) {
      const isHero = p.node.id === selectedId || p.node.id === hoveredId;
      const isAgent = p.node.kind === 'agent';
      const showEntry =
        zoom >= 1.28 ||
        (activeFocus !== null && p.node.agents.some((ag) => `agent:${ag}` === activeFocus));
      const wantLabel = isHero || isAgent || (showEntry && p.sz < 240);

      const text = isAgent
        ? `${p.node.label} · ${p.node.count}`
        : p.node.label.length > 26
          ? `${p.node.label.slice(0, 25)}…`
          : p.node.label;
      const estW = text.length * (isAgent || isHero ? 7.4 : 6.7) + 22;
      const h = isAgent || isHero ? 25 : 22;
      const ly = p.sy + p.r + 8;
      const x1 = p.sx - estW / 2 - 6;
      const x2 = p.sx + estW / 2 + 6;
      const y1 = ly - 4;
      const y2 = ly + h + 4;

      const blocked = !isHero && !isAgent && overlaps(x1, y1, x2, y2);
      const targetLabelAlpha = wantLabel && !blocked ? p.node.alpha : 0;
      p.node.labelAlpha += (targetLabelAlpha - p.node.labelAlpha) * 0.25;

      if (targetLabelAlpha > 0.1) {
        placedBoxes.push({ x1, y1, x2, y2 });
      }
      if (p.node.labelAlpha > 0.05) {
        const accent = isAgent
          ? colorForAgent(p.node.agentKey)
          : p.node.shared
            ? cachedColors.claude
            : colorForAgent(p.node.agents[0]);
        drawPillLabel(ctx, text, p.sx, ly, accent, isAgent || isHero, p.node.labelAlpha);
      }
    }
  }

  function hitTest(clientX: number, clientY: number): Projected | null {
    if (!canvasEl) return null;
    const rect = canvasEl.getBoundingClientRect();
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    for (let i = lastProjected.length - 1; i >= 0; i--) {
      const p = lastProjected[i];
      const hitR = Math.max(13, p.r + 6);
      if (Math.hypot(x - p.sx, y - p.sy) <= hitR) return p;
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
    dragMode = e.shiftKey || e.button === 2 ? 'pan' : 'orbit';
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
        targetZoom = Math.max(0.6, Math.min(3.8, (pinchStartZoom * d) / pinchStartDist));
      }
      dragMoved = true;
      return;
    }
    if (isDragging && dragMode) {
      const dx = e.clientX - lastPointerX;
      const dy = e.clientY - lastPointerY;
      lastPointerX = e.clientX;
      lastPointerY = e.clientY;
      if (Math.hypot(e.clientX - dragStartX, e.clientY - dragStartY) > 4) {
        dragMoved = true;
      }
      if (dragMode === 'pan') {
        targetPanX += dx;
        targetPanY += dy;
      } else {
        targetYaw += dx * 0.0065;
        targetPitch = Math.max(-1.25, Math.min(1.25, targetPitch + dy * 0.0065));
      }
      return;
    }
    const hit = hitTest(e.clientX, e.clientY);
    const nextHover = hit ? hit.node.id : null;
    if (nextHover !== hoveredId) {
      hoveredId = nextHover;
    }
  }

  function onPointerUp(e: PointerEvent) {
    activePointers.delete(e.pointerId);
    canvasEl?.releasePointerCapture?.(e.pointerId);
    if (activePointers.size > 0) return;
    const wasClick = !dragMoved;
    isDragging = false;
    dragMode = null;
    if (wasClick) {
      const now = performance.now();
      const isDouble = now - lastClickTime < 280;
      lastClickTime = now;
      const hit = hitTest(e.clientX, e.clientY);
      if (hit) {
        focusNode(hit.node, isDouble ? 2.2 : undefined, true);
      } else if (isDouble) {
        resetView();
      } else {
        selectedId = null;
      }
    }
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    adjustZoom(factor, e.clientX - rect.left, e.clientY - rect.top);
  }

  function resize() {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    width = Math.max(1, Math.floor(rect.width));
    height = Math.max(1, Math.floor(rect.height));
    dpr = Math.min(2, window.devicePixelRatio || 1);
    canvasEl.width = Math.floor(width * dpr);
    canvasEl.height = Math.floor(height * dpr);
    computeBaseFit();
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
      if (autoOrbit && !isDragging && !selectedId && !reduced) {
        targetYaw += 0.0022;
      }
      const ease = 0.16;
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

<section class="surface p-4 sm:p-5 space-y-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-[20px] font-bold tracking-tight m-0">Shared Relationship Graph</h2>
      <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0 mt-0.5">
        Drag to orbit, Shift-drag to pan, scroll or pinch to zoom toward your cursor, and click any node to focus.
      </p>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'all' ? 'pill-accent' : 'pill-neutral'}"
        onclick={() => { filterMode = 'all'; selectedId = null; }}
      >All ({graph.totalEntries})</button>
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'shared' ? 'pill-err' : 'pill-neutral'}"
        onclick={() => { filterMode = 'shared'; selectedId = null; }}
      >
        <span class="swatch-dot !w-2 !h-2" style="background: var(--ht-pink);"></span>
        Shared ({graph.sharedCount})
      </button>
      <button
        type="button"
        class="pill cursor-pointer transition-colors {autoOrbit ? 'pill-accent' : 'pill-neutral'}"
        onclick={() => (autoOrbit = !autoOrbit)}
        aria-pressed={autoOrbit}
      >{autoOrbit ? 'Pause Orbit' : 'Orbit'}</button>
    </div>
  </div>

  <!-- Agent quick-isolate legend strip (works cleanly across mobile, tablet, desktop) -->
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      class="pill cursor-pointer {agentIsolation === 'all' ? 'pill-accent' : 'pill-neutral'}"
      onclick={() => { agentIsolation = 'all'; selectedId = null; }}
    >All agents</button>
    {#each graph.agents as ag (ag.id)}
      {@const active = agentIsolation === ag.agentKey}
      <button
        type="button"
        class="pill cursor-pointer {active ? 'pill-accent' : 'pill-neutral'}"
        onclick={() => {
          agentIsolation = active ? 'all' : (ag.agentKey ?? 'all');
          selectedId = null;
        }}
      >
        <span class="swatch-dot !w-2 !h-2" style="background: {agentColor(ag.agentKey ?? '')};"></span>
        {ag.label}
      </button>
    {/each}
  </div>

  <div class="grid gap-4 lg:grid-cols-[1fr_268px]">
    <!-- Auto-fitted interactive 3D constellation viewport -->
    <div class="relative rounded-[16px] overflow-hidden border border-[var(--border)] bg-[var(--bg-subtle)] min-w-0">
      <canvas
        bind:this={canvasEl}
        class="block w-full h-[380px] sm:h-[460px] lg:h-[520px] {isDragging ? 'cursor-grabbing' : hoveredId ? 'cursor-pointer' : 'cursor-grab'}"
        style="touch-action: none;"
        aria-label="Interactive 3D context relationship constellation"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={onPointerUp}
        onpointerleave={() => (hoveredId = null)}
        oncontextmenu={(e) => e.preventDefault()}
        onwheel={onWheel}
      ></canvas>

      <!-- Floating zoom & reset controls -->
      <div class="absolute bottom-3 right-3 flex items-center gap-1.5">
        <button type="button" class="btn btn-sm !min-w-0 !px-3" onclick={() => adjustZoom(0.8)} aria-label="Zoom out">−</button>
        <button type="button" class="btn btn-sm !min-w-0 !px-3 num" onclick={resetView} title="Reset camera view">{zoomDisplay}%</button>
        <button type="button" class="btn btn-sm !min-w-0 !px-3" onclick={() => adjustZoom(1.25)} aria-label="Zoom in">+</button>
      </div>

      <!-- Desktop/tablet floating selected-node card -->
      {#if selectedNode}
        <div class="hidden md:flex absolute bottom-3 left-3 max-w-[calc(100%-172px)] surface px-3.5 py-2.5 items-center gap-2.5">
          <span
            class="swatch-dot shrink-0"
            style="background: {selectedNode.kind === 'agent' ? agentColor(selectedNode.agentKey ?? '') : selectedNode.shared ? 'var(--ht-pink)' : agentColor(selectedNode.agents[0])};"
          ></span>
          <div class="min-w-0">
            <div class="mono text-[14px] font-semibold truncate">{selectedNode.label}</div>
            <div class="text-[12px] text-[var(--text-muted)] truncate">
              {selectedNode.kind === 'agent'
                ? `${selectedNode.count} connected entries`
                : `${selectedNode.shared ? 'Shared by' : 'Loaded by'} ${selectedNode.agents.map(agentDisplayName).join(', ')}`}
            </div>
          </div>
          <button type="button" class="btn btn-sm !min-w-0 !px-2.5 shrink-0" onclick={resetView}>Clear</button>
        </div>
      {/if}
    </div>

    <!-- Desktop searchable navigator rail — click any entry to fly straight to it in 3D -->
    <aside class="hidden lg:flex flex-col surface-soft p-3 h-[520px] gap-2.5">
      <div class="flex items-center justify-between px-1">
        <span class="print-label">Jump to entry</span>
        <span class="text-[12px] num text-[var(--text-muted)]">{navItems.length}</span>
      </div>
      <input
        type="search"
        class="h-[var(--h-control-sm)] px-3.5 w-full shrink-0"
        placeholder="Search nodes"
        bind:value={navSearch}
        aria-label="Search graph nodes"
      />
      <div class="flex-1 overflow-y-auto space-y-1 pr-0.5">
        {#each navItems as item (item.id)}
          {@const active = selectedId === item.id}
          <button
            type="button"
            class="w-full text-left px-3 py-2 rounded-[12px] border transition-colors flex items-center justify-between gap-2 cursor-pointer {active
              ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--text-primary)]'
              : 'bg-transparent border-transparent hover:bg-[var(--bg-surface)] text-[var(--text-secondary)]'}"
            onclick={() => focusNode(item, 1.85)}
          >
            <span class="mono text-[13px] truncate">{item.label}</span>
            <span class="flex items-center gap-1 shrink-0">
              {#each item.agents as agId (agId)}
                <span class="swatch-dot !w-2 !h-2" style="background: {agentColor(agId)};"></span>
              {/each}
            </span>
          </button>
        {/each}
      </div>
    </aside>
  </div>

  <!-- Mobile & tablet tappable node strip -->
  <div class="lg:hidden space-y-2">
    <input
      type="search"
      class="h-[var(--h-control)] px-4 w-full"
      placeholder="Jump to entry"
      bind:value={navSearch}
      aria-label="Search graph nodes"
    />
    <div class="-mx-4 px-4 scroll-px-4 overflow-x-auto flex items-center gap-2 snap-strip pb-1">
      {#each navItems.slice(0, 24) as item (item.id)}
        {@const active = selectedId === item.id}
        <button
          type="button"
          class="btn btn-sm snap-start shrink-0 !min-w-0 !px-3 {active ? 'btn-primary' : ''}"
          onclick={() => focusNode(item, 1.85, true)}
        >
          <span class="mono">{item.label}</span>
        </button>
      {/each}
      <div class="shrink-0 w-1" aria-hidden="true"></div>
    </div>
  </div>
</section>

<!-- Mobile native slide-up node inspector sheet -->
<ActionSheet
  open={mobileDetailOpen && Boolean(selectedNode)}
  title={selectedNode?.label ?? ''}
  subtitle={selectedNode?.kind === 'agent' ? 'Agent Hub' : selectedNode?.shared ? 'Shared across agents' : 'Single-agent entry'}
  onClose={() => (mobileDetailOpen = false)}
>
  {#if selectedNode}
    <div class="flex flex-wrap gap-2">
      {#each selectedNode.agents as agId (agId)}
        <span class="pill pill-neutral">
          <span class="swatch-dot !w-2 !h-2" style="background: {agentColor(agId)};"></span>
          {agentDisplayName(agId)}
        </span>
      {/each}
      {#if selectedNode.scope}
        <span class="pill pill-accent">{selectedNode.scope}</span>
      {/if}
    </div>
  {/if}
  {#snippet footer()}
    <button type="button" class="btn w-full" onclick={resetView}>Reset 3D View</button>
  {/snippet}
</ActionSheet>
