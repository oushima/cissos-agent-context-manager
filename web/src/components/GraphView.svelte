<script lang="ts">
  import type { InspectReport } from '../lib/types';
  import { agentColor, fileName } from '../lib/api';

  interface Props {
    report: InspectReport | null;
  }

  let { report }: Props = $props();
  let focusedId = $state<string | null>(null);

  interface GraphNode {
    id: string;
    label: string;
    kind: 'agent' | 'entry';
    color: string;
    x: number;
    y: number;
    r: number;
  }

  interface GraphLink {
    from: string;
    to: string;
    color: string;
  }

  const graph = $derived.by(() => {
    const nodes: GraphNode[] = [];
    const links: GraphLink[] = [];
    if (!report) return { nodes, links };

    const cx = 380;
    const cy = 230;
    const agentRadius = 82;
    const entryRadius = 178;

    const agents = report.agents;
    agents.forEach((a, i) => {
      const angle = (Math.PI * 2 * i) / Math.max(1, agents.length) - Math.PI / 2;
      nodes.push({
        id: `agent:${a.agent}`,
        label: a.display_name,
        kind: 'agent',
        color: agentColor(a.agent),
        x: cx + Math.cos(angle) * agentRadius,
        y: cy + Math.sin(angle) * agentRadius,
        r: 24,
      });
    });

    const entryMap = new Map<string, { label: string; agents: string[] }>();
    for (const a of agents) {
      for (const e of a.entries.slice(0, 14)) {
        const key = e.canonical_path ?? e.path;
        let rec = entryMap.get(key);
        if (!rec) {
          rec = { label: e.skill?.name ?? fileName(e.path), agents: [] };
          entryMap.set(key, rec);
        }
        if (!rec.agents.includes(a.agent)) rec.agents.push(a.agent);
      }
    }

    const entries = [...entryMap.entries()].slice(0, 20);
    entries.forEach(([key, rec], i) => {
      const angle = (Math.PI * 2 * i) / Math.max(1, entries.length) - Math.PI / 2;
      const nodeId = `entry:${key}`;
      const shared = rec.agents.length > 1;
      nodes.push({
        id: nodeId,
        label: rec.label,
        kind: 'entry',
        color: shared ? 'var(--ht-pink)' : 'var(--ht-cyan)',
        x: cx + Math.cos(angle) * entryRadius,
        y: cy + Math.sin(angle) * entryRadius,
        r: shared ? 12 : 8.5,
      });
      for (const ag of rec.agents) {
        links.push({
          from: nodeId,
          to: `agent:${ag}`,
          color: agentColor(ag),
        });
      }
    });

    return { nodes, links };
  });

  function nodeById(id: string): GraphNode | undefined {
    return graph.nodes.find((n) => n.id === id);
  }
</script>

<section class="surface p-5 space-y-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-[17px] font-bold tracking-tight m-0">Shared Relationship Graph</h2>
      <p class="text-[14px] text-[var(--text-secondary)] m-0 mt-0.5">
        Tap any node to isolate shared rules and skills linking across agents.
      </p>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <span class="pill pill-err">
        <span class="swatch-dot" style="background: var(--ht-pink);"></span>
        Shared entry
      </span>
      <span class="pill pill-ok">
        <span class="swatch-dot" style="background: var(--ht-cyan);"></span>
        Single agent
      </span>
      {#if focusedId}
        <button class="btn btn-sm" onclick={() => (focusedId = null)}>Clear Focus</button>
      {/if}
    </div>
  </div>

  {#if graph.nodes.length === 0}
    <div class="surface-soft p-8 text-center text-[13px] text-[var(--text-muted)]">
      No graph data yet.
    </div>
  {:else}
    <div class="surface-soft p-2 sm:p-5">
      <svg class="block w-full h-auto max-w-[760px] mx-auto" viewBox="0 0 760 460" role="img" aria-label="Shared relationship graph">
        <defs>
          <pattern id="ht-graph-dots" width="14" height="14" patternUnits="userSpaceOnUse">
            <circle cx="7" cy="7" r="1.1" fill="var(--border-strong)" opacity="0.55" />
          </pattern>
        </defs>
        <rect x="0" y="0" width="760" height="460" rx="20" fill="url(#ht-graph-dots)" />

        <!-- Concentric hairline rings -->
        <circle cx="380" cy="230" r="82" fill="none" stroke="var(--border-strong)" stroke-width="1" stroke-dasharray="4 4" />
        <circle cx="380" cy="230" r="178" fill="none" stroke="var(--border-strong)" stroke-width="1" />

        {#each graph.links as link (`${link.from}->${link.to}`)}
          {@const a = nodeById(link.from)}
          {@const b = nodeById(link.to)}
          {#if a && b}
            {@const active = !focusedId || focusedId === a.id || focusedId === b.id}
            <line
              x1={a.x}
              y1={a.y}
              x2={b.x}
              y2={b.y}
              stroke={active ? link.color : 'var(--border)'}
              stroke-width={active && focusedId ? '2.4' : '1.4'}
              stroke-linecap="round"
              opacity={active ? '0.92' : '0.2'}
              style="transition: opacity 200ms ease, stroke 200ms ease, stroke-width 200ms ease;"
            />
          {/if}
        {/each}

        {#each graph.nodes as node (node.id)}
          {@const active = focusedId === node.id}
          <g
            class="cursor-pointer"
            role="button"
            tabindex="0"
            onclick={() => (focusedId = active ? null : node.id)}
            onkeydown={(ev) => {
              if (ev.key === 'Enter' || ev.key === ' ') {
                ev.preventDefault();
                focusedId = active ? null : node.id;
              }
            }}
          >
            <circle
              cx={node.x}
              cy={node.y}
              r={active ? node.r + 4 : node.r}
              fill="var(--bg-surface)"
              stroke={node.color}
              stroke-width={node.kind === 'agent' || active ? '2.6' : '1.8'}
              style="transition: r 220ms cubic-bezier(0.22, 1, 0.36, 1), stroke-width 180ms ease;"
            />
            {#if node.kind === 'agent'}
              <circle cx={node.x} cy={node.y} r="7" fill={node.color} />
            {/if}
            <text
              x={node.x}
              y={node.y + node.r + 16}
              text-anchor="middle"
              fill={active ? 'var(--text-primary)' : 'var(--text-secondary)'}
              font-size={node.kind === 'agent' ? '12' : '10.5'}
              font-weight={node.kind === 'agent' || active ? '700' : '500'}
              font-family={node.kind === 'entry' ? 'var(--mono)' : 'var(--sans)'}
            >{node.label}</text>
          </g>
        {/each}
      </svg>
    </div>

    <!-- Mobile-only tappable node chips so small labels are effortless to tap on iPhone SE -->
    <div class="md:hidden -mx-5 px-5 scroll-px-5 overflow-x-auto flex items-center gap-2 snap-strip pt-1">
      {#each graph.nodes as node (node.id)}
        {@const active = focusedId === node.id}
        <button
          type="button"
          class="btn btn-sm snap-start shrink-0 !min-w-0 {active ? 'btn-primary' : ''}"
          onclick={() => (focusedId = active ? null : node.id)}
        >
          <span class="swatch-dot !w-2 !h-2" style="background: {active ? 'var(--accent-text)' : node.color};"></span>
          <span class="mono">{node.label}</span>
        </button>
      {/each}
      <div class="shrink-0 w-1" aria-hidden="true"></div>
    </div>
  {/if}
</section>
