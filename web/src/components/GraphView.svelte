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
    const cy = 220;
    const agentRadius = 78;
    const entryRadius = 172;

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
        r: 22,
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
        color: shared ? 'var(--accent)' : 'var(--border-strong)',
        x: cx + Math.cos(angle) * entryRadius,
        y: cy + Math.sin(angle) * entryRadius,
        r: shared ? 11 : 8,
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

<section class="surface p-4 space-y-3">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-[15px] font-semibold m-0">Shared Relationship Graph</h2>
      <p class="text-[12px] text-[var(--text-muted)] m-0">
        Flat geometric radial map showing shared rules and skills across agents (no gradients or blur halos).
      </p>
    </div>
    <div class="flex flex-wrap items-center gap-2 text-[11px] mono text-[var(--text-secondary)]">
      <span class="pill pill-accent">Shared entry</span>
      <span class="pill pill-neutral">Single agent</span>
    </div>
  </div>

  {#if graph.nodes.length === 0}
    <p class="text-[13px] text-[var(--text-muted)] m-0">No graph data yet.</p>
  {:else}
    <div class="overflow-x-auto">
      <svg class="block w-full max-w-[760px] mx-auto" viewBox="0 0 760 440" role="img" aria-label="Shared relationship graph">
        <!-- Concentric hairline rings -->
        <circle cx="380" cy="220" r="78" fill="none" stroke="var(--border)" stroke-width="1" stroke-dasharray="3 3" />
        <circle cx="380" cy="220" r="172" fill="none" stroke="var(--border)" stroke-width="1" />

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
              stroke-width={active && focusedId ? '2' : '1.2'}
              opacity={active ? '0.9' : '0.25'}
              style="transition: opacity 180ms ease, stroke 180ms ease;"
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
              r={active ? node.r + 3 : node.r}
              fill="var(--bg-surface)"
              stroke={node.color}
              stroke-width={node.kind === 'agent' || active ? '2' : '1.5'}
              style="transition: r 180ms cubic-bezier(0.22, 1, 0.36, 1);"
            />
            <text
              x={node.x}
              y={node.y + node.r + 14}
              text-anchor="middle"
              fill={active ? 'var(--text-primary)' : 'var(--text-secondary)'}
              font-size={node.kind === 'agent' ? '11' : '10'}
              font-weight={node.kind === 'agent' || active ? '600' : '400'}
              font-family={node.kind === 'entry' ? 'var(--mono)' : 'var(--sans)'}
            >{node.label}</text>
          </g>
        {/each}
      </svg>
    </div>
  {/if}
</section>
