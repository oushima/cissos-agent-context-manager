<script lang="ts">
  import type { InspectReport } from '../lib/types';
  import { agentColor, fileName } from '../lib/api';

  interface Props {
    report: InspectReport | null;
  }

  let { report }: Props = $props();
  let focusedId = $state<string | null>(null);
  let filterMode = $state<'all' | 'shared'>('all');

  interface AgentNode {
    id: string;
    agent: string;
    label: string;
    color: string;
    count: number;
    y: number;
  }

  interface EntryNode {
    id: string;
    label: string;
    agents: string[];
    shared: boolean;
    y: number;
  }

  const ROW_H = 42;
  const TOP_PAD = 24;
  const BOTTOM_PAD = 24;
  const AGENT_X = 24;
  const AGENT_W = 196;
  const AGENT_H = 54;
  const ENTRY_X = 412;
  const ENTRY_W = 344;
  const ENTRY_H = 34;
  const VIEW_W = 780;

  const model = $derived.by(() => {
    if (!report) return { agents: [] as AgentNode[], entries: [] as EntryNode[], viewH: 260, sharedTotal: 0 };

    const entryMap = new Map<string, { label: string; agents: string[] }>();
    for (const a of report.agents) {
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

    const allSorted = [...entryMap.entries()]
      .map(([key, rec]) => ({ key, label: rec.label, agents: rec.agents, shared: rec.agents.length > 1 }))
      .sort((a, b) => Number(b.shared) - Number(a.shared) || b.agents.length - a.agents.length || a.label.localeCompare(b.label));

    const sharedTotal = allSorted.filter((e) => e.shared).length;
    const visible = (filterMode === 'shared' ? allSorted.filter((e) => e.shared) : allSorted).slice(0, 32);

    const viewH = Math.max(260, TOP_PAD + BOTTOM_PAD + visible.length * ROW_H);
    const entries: EntryNode[] = visible.map((e, i) => ({
      id: `entry:${e.key}`,
      label: e.label,
      agents: e.agents,
      shared: e.shared,
      y: TOP_PAD + i * ROW_H + ROW_H / 2,
    }));

    const agentCount = Math.max(1, report.agents.length);
    const agents: AgentNode[] = report.agents.map((a, i) => {
      const span = Math.max(1, viewH - TOP_PAD * 2 - AGENT_H);
      const y = agentCount === 1
        ? viewH / 2
        : TOP_PAD + AGENT_H / 2 + (span * i) / (agentCount - 1);
      return {
        id: `agent:${a.agent}`,
        agent: a.agent,
        label: a.display_name,
        color: agentColor(a.agent),
        count: a.entry_count,
        y,
      };
    });

    return { agents, entries, viewH, sharedTotal };
  });

  function truncate(label: string, max: number): string {
    return label.length > max ? `${label.slice(0, max - 1)}…` : label;
  }

  function isLinkActive(agentId: string, entry: EntryNode): boolean {
    if (!focusedId) return true;
    return focusedId === agentId || focusedId === entry.id;
  }

  function isAgentActive(agent: AgentNode): boolean {
    if (!focusedId) return true;
    if (focusedId === agent.id) return true;
    const entry = model.entries.find((e) => e.id === focusedId);
    return entry ? entry.agents.includes(agent.agent) : false;
  }

  function isEntryActive(entry: EntryNode): boolean {
    if (!focusedId) return true;
    if (focusedId === entry.id) return true;
    const ag = model.agents.find((a) => a.id === focusedId);
    return ag ? entry.agents.includes(ag.agent) : false;
  }

  function agentLabel(agentId: string): string {
    return model.agents.find((a) => a.agent === agentId)?.label ?? agentId;
  }
</script>

<section class="surface p-4 sm:p-5 space-y-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-[18px] font-bold tracking-tight m-0">Shared Relationship Graph</h2>
      <p class="text-[14px] text-[var(--text-secondary)] m-0 mt-0.5">
        Click any agent or entry to isolate its connections — zero overlapping labels.
      </p>
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'all' ? 'pill-accent' : 'pill-neutral'}"
        onclick={() => {
          filterMode = 'all';
          focusedId = null;
        }}
      >All ({model.entries.length})</button>
      <button
        type="button"
        class="pill cursor-pointer transition-colors {filterMode === 'shared' ? 'pill-err' : 'pill-neutral'}"
        onclick={() => {
          filterMode = 'shared';
          focusedId = null;
        }}
      >
        <span class="swatch-dot !w-2 !h-2" style="background: var(--ht-pink);"></span>
        Shared ({model.sharedTotal})
      </button>
      {#if focusedId}
        <button class="btn btn-sm" onclick={() => (focusedId = null)}>Clear Focus</button>
      {/if}
    </div>
  </div>

  {#if model.entries.length === 0}
    <div class="surface-soft p-8 text-center text-[14px] text-[var(--text-muted)]">
      {filterMode === 'shared' ? 'No entries are shared across multiple agents yet.' : 'No graph data yet.'}
    </div>
  {:else}
    <!-- Mobile-only stacked relationship cards (zero clipping, instant tap) -->
    <div class="md:hidden space-y-2">
      {#each model.entries as entry (entry.id)}
        {@const active = focusedId === entry.id}
        <button
          type="button"
          class="w-full text-left p-3.5 rounded-[12px] border transition-colors flex items-center justify-between gap-3 {active
            ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
            : 'bg-[var(--bg-subtle)] border-[var(--border)]'}"
          onclick={() => (focusedId = active ? null : entry.id)}
        >
          <div class="min-w-0 flex-1">
            <div class="mono text-[14px] font-semibold truncate">{entry.label}</div>
            <div class="flex flex-wrap items-center gap-1.5 mt-1.5">
              {#each entry.agents as ag (ag)}
                <span class="pill pill-neutral !px-2.5 !text-[12px]">
                  <span class="swatch-dot !w-1.5 !h-1.5" style="background: {agentColor(ag)};"></span>
                  {agentLabel(ag)}
                </span>
              {/each}
            </div>
          </div>
          {#if entry.shared}
            <span class="pill pill-err shrink-0">Shared</span>
          {/if}
        </button>
      {/each}
    </div>

    <!-- Desktop/tablet spacious left-to-right bipartite ribbon map -->
    <div class="hidden md:block surface-soft p-3 sm:p-4 overflow-x-auto">
      <svg
        class="block w-full min-w-[680px] h-auto"
        viewBox="0 0 {VIEW_W} {model.viewH}"
        role="img"
        aria-label="Shared relationship bipartite graph"
      >
        <defs>
          <pattern id="ht-graph-dots" width="14" height="14" patternUnits="userSpaceOnUse">
            <circle cx="7" cy="7" r="1" fill="var(--border-strong)" opacity="0.48" />
          </pattern>
        </defs>
        <rect x="0" y="0" width={VIEW_W} height={model.viewH} rx="14" fill="url(#ht-graph-dots)" />

        <!-- Flowing Bézier connection ribbons -->
        {#each model.entries as entry (entry.id)}
          {#each entry.agents as agId (agId)}
            {@const ag = model.agents.find((a) => a.agent === agId)}
            {#if ag}
              {@const active = isLinkActive(ag.id, entry)}
              {@const x1 = AGENT_X + AGENT_W}
              {@const y1 = ag.y}
              {@const x2 = ENTRY_X}
              {@const y2 = entry.y}
              {@const mx = x1 + (x2 - x1) * 0.5}
              <path
                d="M {x1} {y1} C {mx} {y1}, {mx} {y2}, {x2} {y2}"
                fill="none"
                stroke={entry.shared && active && focusedId ? ag.color : active ? ag.color : 'var(--border-strong)'}
                stroke-width={active && focusedId ? '2.2' : entry.shared ? '1.6' : '1.15'}
                stroke-linecap="round"
                opacity={active ? (focusedId ? '0.92' : entry.shared ? '0.68' : '0.38') : '0.1'}
                style="transition: opacity 180ms ease, stroke-width 180ms ease;"
              />
            {/if}
          {/each}
        {/each}

        <!-- Left column: Agent capsules -->
        {#each model.agents as ag (ag.id)}
          {@const selected = focusedId === ag.id}
          {@const active = isAgentActive(ag)}
          <g
            class="cursor-pointer"
            role="button"
            tabindex="0"
            opacity={active ? '1' : '0.35'}
            style="transition: opacity 180ms ease;"
            onclick={() => (focusedId = selected ? null : ag.id)}
            onkeydown={(ev) => {
              if (ev.key === 'Enter' || ev.key === ' ') {
                ev.preventDefault();
                focusedId = selected ? null : ag.id;
              }
            }}
          >
            <rect
              x={AGENT_X}
              y={ag.y - AGENT_H / 2}
              width={AGENT_W}
              height={AGENT_H}
              rx={AGENT_H / 2}
              fill="var(--bg-surface)"
              stroke={ag.color}
              stroke-width={selected ? '2.5' : '1.6'}
            />
            <circle cx={AGENT_X + AGENT_H / 2} cy={ag.y} r="6.5" fill={ag.color} />
            <text
              x={AGENT_X + AGENT_H / 2 + 16}
              y={ag.y - 3}
              fill="var(--text-primary)"
              font-size="13.5"
              font-weight="700"
              font-family="var(--font-display)"
            >{ag.label}</text>
            <text
              x={AGENT_X + AGENT_H / 2 + 16}
              y={ag.y + 14}
              fill="var(--text-muted)"
              font-size="12"
              font-family="var(--sans)"
            >{ag.count} entries</text>
          </g>
        {/each}

        <!-- Right column: Spacious entry pills (zero overlap!) -->
        {#each model.entries as entry (entry.id)}
          {@const selected = focusedId === entry.id}
          {@const active = isEntryActive(entry)}
          {@const r = ENTRY_H / 2}
          <g
            class="cursor-pointer"
            role="button"
            tabindex="0"
            opacity={active ? '1' : '0.28'}
            style="transition: opacity 180ms ease;"
            onclick={() => (focusedId = selected ? null : entry.id)}
            onkeydown={(ev) => {
              if (ev.key === 'Enter' || ev.key === ' ') {
                ev.preventDefault();
                focusedId = selected ? null : entry.id;
              }
            }}
          >
            <rect
              x={ENTRY_X}
              y={entry.y - r}
              width={ENTRY_W}
              height={ENTRY_H}
              rx={r}
              fill={selected ? 'var(--accent-soft)' : 'var(--bg-surface)'}
              stroke={selected ? 'var(--accent)' : entry.shared ? 'var(--ht-pink)' : 'var(--border-strong)'}
              stroke-width={selected ? '1.8' : '1.1'}
            />
            <circle
              cx={ENTRY_X + r}
              cy={entry.y}
              r="4.5"
              fill={entry.shared ? 'var(--ht-pink)' : agentColor(entry.agents[0])}
            />
            <text
              x={ENTRY_X + r + 14}
              y={entry.y + 4.5}
              fill="var(--text-primary)"
              font-size="12.5"
              font-weight="500"
              font-family="var(--mono)"
            >{truncate(entry.label, 30)}</text>

            <!-- Colored mini agent dots on the right matching the outer semicircle curve -->
            {#each entry.agents as agId, di (agId)}
              <circle
                cx={ENTRY_X + ENTRY_W - r - (entry.agents.length - 1 - di) * 12}
                cy={entry.y}
                r="4"
                fill={agentColor(agId)}
              />
            {/each}
          </g>
        {/each}
      </svg>
    </div>
  {/if}
</section>
