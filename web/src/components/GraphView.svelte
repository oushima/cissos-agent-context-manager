<script lang="ts">
  import { ChartBar, CircleDot, FilePenLine, Search, X } from '@lucide/svelte';
  import AgentIcon from './AgentIcon.svelte';
  import MorphTabs from './MorphTabs.svelte';
  import type { ContextEntry, InspectReport } from '../lib/types';
  import { agentColor, fileName, formatBytes, formatTokens } from '../lib/api';

  interface Props {
    report: InspectReport | null;
    onOpenFile?: (path: string, title?: string) => void;
  }

  interface EntryRecord {
    key: string;
    path: string;
    label: string;
    kind: ContextEntry['kind'];
    scope: ContextEntry['scope'];
    estTokens: number;
    loadedBytes: number;
    agents: string[];
    maskKey: string;
  }

  interface IntersectionBucket {
    maskKey: string;
    agents: string[];
    entries: EntryRecord[];
    totalTokens: number;
    shared: boolean;
  }

  let { report, onOpenFile }: Props = $props();
  let mode = $state<'upset' | 'venn'>('upset');
  let selectedMask = $state<string | null>(null);
  let search = $state('');

  const modeOptions = [
    { id: 'upset', label: 'UpSet Plot', icon: ChartBar },
    { id: 'venn', label: 'Venn Diagram', icon: CircleDot },
  ];

  const data = $derived.by(() => {
    if (!report) {
      return {
        agents: [] as Array<{ id: string; label: string; count: number; color: string }>,
        entries: [] as EntryRecord[],
        buckets: [] as IntersectionBucket[],
        maxBucketCount: 1,
        maxAgentCount: 1,
        sharedCount: 0,
      };
    }

    const agents = report.agents.map((a) => ({
      id: a.agent,
      label: a.display_name,
      count: a.entry_count,
      color: agentColor(a.agent),
    }));
    const order = agents.map((a) => a.id);

    const map = new Map<string, EntryRecord>();
    for (const a of report.agents) {
      for (const e of a.entries) {
        const key = e.canonical_path ?? e.path;
        let rec = map.get(key);
        if (!rec) {
          rec = {
            key,
            path: e.path,
            label: e.skill?.name ?? fileName(e.path),
            kind: e.kind,
            scope: e.scope,
            estTokens: e.est_tokens,
            loadedBytes: e.loaded_bytes,
            agents: [],
            maskKey: '',
          };
          map.set(key, rec);
        }
        if (!rec.agents.includes(a.agent)) rec.agents.push(a.agent);
        rec.estTokens = Math.max(rec.estTokens, e.est_tokens);
        rec.loadedBytes = Math.max(rec.loadedBytes, e.loaded_bytes);
      }
    }

    const bucketMap = new Map<string, IntersectionBucket>();
    const entries: EntryRecord[] = [];
    for (const rec of map.values()) {
      rec.agents.sort((a, b) => order.indexOf(a) - order.indexOf(b));
      rec.maskKey = rec.agents.join('+');
      entries.push(rec);

      let b = bucketMap.get(rec.maskKey);
      if (!b) {
        b = {
          maskKey: rec.maskKey,
          agents: [...rec.agents],
          entries: [],
          totalTokens: 0,
          shared: rec.agents.length > 1,
        };
        bucketMap.set(rec.maskKey, b);
      }
      b.entries.push(rec);
      b.totalTokens += rec.estTokens;
    }

    for (const b of bucketMap.values()) {
      b.entries.sort((a, b) => a.label.localeCompare(b.label));
    }

    // Sort intersections by cardinality descending (classic Lex et al. UpSet convention).
    const buckets = [...bucketMap.values()].sort(
      (a, b) => b.entries.length - a.entries.length || b.agents.length - a.agents.length
    );

    const maxBucketCount = Math.max(1, ...buckets.map((b) => b.entries.length));
    const maxAgentCount = Math.max(1, ...agents.map((a) => a.count));
    const sharedCount = entries.filter((e) => e.agents.length > 1).length;

    return { agents, entries, buckets, maxBucketCount, maxAgentCount, sharedCount };
  });

  const activeBucket = $derived(
    selectedMask ? data.buckets.find((b) => b.maskKey === selectedMask) ?? null : null
  );

  const visibleEntries = $derived.by(() => {
    const q = search.trim().toLowerCase();
    const base = activeBucket ? activeBucket.entries : data.entries;
    return base
      .filter((e) => !q || e.label.toLowerCase().includes(q) || e.kind.includes(q) || e.scope.includes(q))
      .sort((a, b) => b.agents.length - a.agents.length || a.label.localeCompare(b.label));
  });

  function agentName(id: string): string {
    return data.agents.find((a) => a.id === id)?.label ?? id;
  }

  function bucketLabel(agents: string[]): string {
    if (agents.length === data.agents.length && agents.length > 1) return 'All agents';
    if (agents.length === 1) return `${agentName(agents[0])} only`;
    return agents.map((id) => agentName(id).split(' ').pop() ?? id).join(' + ');
  }

  function countForMask(ids: string[]): number {
    const order = data.agents.map((a) => a.id);
    const key = [...ids].sort((a, b) => order.indexOf(a) - order.indexOf(b)).join('+');
    return data.buckets.find((b) => b.maskKey === key)?.entries.length ?? 0;
  }

  function maskForIds(ids: string[]): string {
    const order = data.agents.map((a) => a.id);
    return [...ids].sort((a, b) => order.indexOf(a) - order.indexOf(b)).join('+');
  }

  function toggleMask(mask: string) {
    selectedMask = selectedMask === mask ? null : mask;
  }

  // Classic 3-circle Venn geometry when 3 agents exist.
  const vennRegions = $derived.by(() => {
    if (data.agents.length !== 3) return [];
    const [a, b, c] = data.agents;
    return [
      { mask: maskForIds([a.id]), x: 250, y: 122, count: countForMask([a.id]), label: `${a.label} only` },
      { mask: maskForIds([b.id]), x: 162, y: 266, count: countForMask([b.id]), label: `${b.label} only` },
      { mask: maskForIds([c.id]), x: 338, y: 266, count: countForMask([c.id]), label: `${c.label} only` },
      { mask: maskForIds([a.id, b.id]), x: 196, y: 186, count: countForMask([a.id, b.id]), label: `${a.label} + ${b.label}` },
      { mask: maskForIds([a.id, c.id]), x: 304, y: 186, count: countForMask([a.id, c.id]), label: `${a.label} + ${c.label}` },
      { mask: maskForIds([b.id, c.id]), x: 250, y: 278, count: countForMask([b.id, c.id]), label: `${b.label} + ${c.label}` },
      { mask: maskForIds([a.id, b.id, c.id]), x: 250, y: 214, count: countForMask([a.id, b.id, c.id]), label: 'All 3 agents' },
    ];
  });
</script>

<div class="space-y-5">
  <section class="surface-pill-card p-[var(--card-pad)] space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-[20px] font-bold tracking-tight m-0">Context Overlap Explorer</h2>
        <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0 mt-0.5">
          Exact set-intersection breakdown (UpSet &amp; Venn) — click any intersection to inspect its exact rules and skills.
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2.5">
        <span class="pill pill-neutral num">{data.entries.length} unique entries</span>
        <span class="pill pill-err num">{data.sharedCount} shared</span>
        {#if data.agents.length === 3}
          <MorphTabs
            options={modeOptions}
            value={mode}
            onchange={(id) => (mode = id as 'upset' | 'venn')}
            variant="surface"
            ariaLabel="Overlap chart mode"
          />
        {/if}
      </div>
    </div>

    {#if data.buckets.length === 0}
      <div class="surface-soft p-8 text-center text-[15px] text-[var(--text-muted)]">
        No context entries discovered yet.
      </div>
    {:else if mode === 'upset' || data.agents.length !== 3}
      <!-- Scientific UpSet Plot (Lex et al., IEEE TVCG): exact cardinality bars + dot intersection matrix -->
      <div class="surface-soft p-5 sm:p-6 overflow-x-auto">
        <div class="min-w-[600px] max-w-[920px] mx-auto grid grid-cols-[248px_1fr] gap-x-6 gap-y-4 items-end">
          <!-- Top-left legend header -->
          <div class="pb-1">
            <div class="print-label">Intersection size</div>
            <div class="text-[13px] text-[var(--text-muted)] mt-0.5">Click any column to filter</div>
          </div>

          <!-- Top-right: Vertical intersection cardinality bars -->
          <div
            class="grid items-end gap-2.5 h-[172px] pt-6"
            style="grid-template-columns: repeat({data.buckets.length}, minmax(68px, 96px));"
          >
            {#each data.buckets as bucket (bucket.maskKey)}
              {@const active = selectedMask === bucket.maskKey}
              {@const dimmed = selectedMask !== null && !active}
              {@const hPct = Math.max(10, Math.round((bucket.entries.length / data.maxBucketCount) * 100))}
              <button
                type="button"
                class="group h-full flex flex-col items-center justify-end gap-1.5 bg-transparent border-0 p-0 cursor-pointer transition-opacity"
                style="opacity: {dimmed ? 0.35 : 1};"
                onclick={() => toggleMask(bucket.maskKey)}
                aria-pressed={active}
                title="{bucketLabel(bucket.agents)}: {bucket.entries.length} entries ({formatTokens(bucket.totalTokens)})"
              >
                <span class="text-[13px] font-semibold num text-[var(--text-primary)]">{bucket.entries.length}</span>
                <div class="w-full max-w-[36px] flex-1 flex items-end justify-center">
                  {#if !active && !bucket.shared && (bucket.agents[0] === 'antigravity' || bucket.agents[0] === 'codex')}
                    <svg class="w-full rounded-t-[10px] rounded-b-[4px] block overflow-hidden transition-all duration-200" style="height: {hPct}%;" viewBox="0 0 36 100" preserveAspectRatio="none" aria-hidden="true">
                      <defs>
                        {#if bucket.agents[0] === 'antigravity'}
                          <linearGradient id="upset-bar-ag" x1="0" y1="1" x2="1" y2="0">
                            <stop offset="0%" stop-color="#3186FF" />
                            <stop offset="28%" stop-color="#00B95C" />
                            <stop offset="52%" stop-color="#FFE432" />
                            <stop offset="76%" stop-color="#FC413D" />
                            <stop offset="100%" stop-color="#3186FF" />
                          </linearGradient>
                        {:else}
                          <linearGradient id="upset-bar-cx" x1="0" y1="0" x2="0" y2="1">
                            <stop offset="0%" stop-color="#B1A7FF" />
                            <stop offset="50%" stop-color="#7A9DFF" />
                            <stop offset="100%" stop-color="#3941FF" />
                          </linearGradient>
                        {/if}
                      </defs>
                      <rect x="0" y="0" width="36" height="100" fill={bucket.agents[0] === 'antigravity' ? 'url(#upset-bar-ag)' : 'url(#upset-bar-cx)'} />
                    </svg>
                  {:else}
                    <div
                      class="w-full rounded-t-[10px] rounded-b-[4px] transition-all duration-200"
                      style="height: {hPct}%; background: {active ? 'var(--accent)' : bucket.shared ? 'var(--ht-pink)' : agentColor(bucket.agents[0])};"
                    ></div>
                  {/if}
                </div>
              </button>
            {/each}
          </div>

          <!-- Bottom-left: Horizontal Set Size bars (one row per agent, full names never clipped) -->
          <div class="space-y-3 py-1">
            {#each data.agents as ag (ag.id)}
              {@const wPct = Math.max(8, Math.round((ag.count / data.maxAgentCount) * 100))}
              <div class="h-8 flex items-center justify-between gap-3">
                <div class="flex items-center gap-2 min-w-0">
                  <AgentIcon agent={ag.id} size={18} />
                  <span class="text-[14px] font-semibold whitespace-nowrap">{ag.label}</span>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <div class="w-12 h-2 rounded-full bg-[var(--border)] overflow-hidden">
                    {#if ag.id === 'antigravity' || ag.id === 'codex'}
                      <svg class="w-full h-full block" viewBox="0 0 48 8" preserveAspectRatio="none" aria-hidden="true">
                        <defs>
                          {#if ag.id === 'antigravity'}
                            <linearGradient id="set-bar-ag" x1="0" y1="0" x2="1" y2="0">
                              <stop offset="0%" stop-color="#3186FF" />
                              <stop offset="28%" stop-color="#00B95C" />
                              <stop offset="52%" stop-color="#FFE432" />
                              <stop offset="76%" stop-color="#FC413D" />
                              <stop offset="100%" stop-color="#3186FF" />
                            </linearGradient>
                          {:else}
                            <linearGradient id="set-bar-cx" x1="0" y1="0" x2="1" y2="0">
                              <stop offset="0%" stop-color="#B1A7FF" />
                              <stop offset="50%" stop-color="#7A9DFF" />
                              <stop offset="100%" stop-color="#3941FF" />
                            </linearGradient>
                          {/if}
                        </defs>
                        <rect x="0" y="0" width={(wPct / 100) * 48} height="8" rx="4" fill={ag.id === 'antigravity' ? 'url(#set-bar-ag)' : 'url(#set-bar-cx)'} />
                      </svg>
                    {:else}
                      <div class="h-full rounded-full" style="width: {wPct}%; background: {ag.color};"></div>
                    {/if}
                  </div>
                  <span class="text-[14px] num text-[var(--text-secondary)] w-6 text-right">{ag.count}</span>
                </div>
              </div>
            {/each}
          </div>

          <!-- Bottom-right: Connected Dot Membership Matrix -->
          <div
            class="grid gap-2.5 py-1"
            style="grid-template-columns: repeat({data.buckets.length}, minmax(68px, 96px));"
          >
            {#each data.buckets as bucket (bucket.maskKey)}
              {@const active = selectedMask === bucket.maskKey}
              {@const dimmed = selectedMask !== null && !active}
              {@const idxs = data.agents.map((a, i) => (bucket.agents.includes(a.id) ? i : -1)).filter((i) => i >= 0)}
              {@const firstIdx = idxs[0] ?? 0}
              {@const lastIdx = idxs[idxs.length - 1] ?? firstIdx}
              <button
                type="button"
                class="relative rounded-[14px] py-0 border transition-colors cursor-pointer flex flex-col items-center gap-3 {active
                  ? 'bg-[var(--bg-surface)] border-[var(--accent)]'
                  : 'bg-transparent border-transparent hover:bg-[var(--bg-surface)]'}"
                style="opacity: {dimmed ? 0.35 : 1};"
                onclick={() => toggleMask(bucket.maskKey)}
                aria-label="Filter {bucketLabel(bucket.agents)}"
              >
                <!-- Connecting vertical line spanning active member dots -->
                {#if idxs.length > 1}
                  <span
                    class="absolute left-1/2 -translate-x-1/2 w-[2.5px] rounded-full pointer-events-none"
                    style="top: {firstIdx * 44 + 16}px; height: {(lastIdx - firstIdx) * 44}px; background: {active ? 'var(--accent)' : 'var(--text-primary)'};"
                    aria-hidden="true"
                  ></span>
                {/if}
                {#each data.agents as ag (ag.id)}
                  {@const member = bucket.agents.includes(ag.id)}
                  <span class="relative z-10 h-8 flex items-center justify-center">
                    <span
                      class="w-3.5 h-3.5 rounded-full transition-transform {member ? 'scale-100' : 'scale-75'}"
                      style="background: {member ? ag.color : 'var(--border-strong)'}; opacity: {member ? 1 : 0.38};"
                    ></span>
                  </span>
                {/each}
              </button>
            {/each}
          </div>
        </div>
      </div>

      <!-- Compact mobile summary pills for effortless 1-tap intersection switching -->
      <div class="md:hidden -mx-4 px-4 scroll-px-4 overflow-x-auto flex items-center gap-2 snap-strip">
        <button
          type="button"
          class="btn btn-sm snap-start shrink-0 !min-w-0 !px-3 {selectedMask === null ? 'btn-primary' : ''}"
          onclick={() => (selectedMask = null)}
        >All ({data.entries.length})</button>
        {#each data.buckets as bucket (bucket.maskKey)}
          <button
            type="button"
            class="btn btn-sm snap-start shrink-0 !min-w-0 !px-3 {selectedMask === bucket.maskKey ? 'btn-primary' : ''}"
            onclick={() => toggleMask(bucket.maskKey)}
          >{bucketLabel(bucket.agents)} ({bucket.entries.length})</button>
        {/each}
        <div class="shrink-0 w-1" aria-hidden="true"></div>
      </div>
    {:else}
      <!-- Interactive 3-Set Geometric Venn Diagram -->
      <div class="surface-soft p-4 sm:p-6 flex flex-col items-center">
        <svg class="block w-full max-w-[500px] h-auto" viewBox="0 0 500 380" role="img" aria-label="Three-agent overlap Venn diagram">
          <defs>
            <linearGradient id="venn-ag" x1="0" y1="1" x2="1" y2="0">
              <stop offset="0%" stop-color="#3186FF" />
              <stop offset="28%" stop-color="#00B95C" />
              <stop offset="52%" stop-color="#FFE432" />
              <stop offset="76%" stop-color="#FC413D" />
              <stop offset="100%" stop-color="#3186FF" />
            </linearGradient>
            <linearGradient id="venn-cx" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#B1A7FF" />
              <stop offset="50%" stop-color="#7A9DFF" />
              <stop offset="100%" stop-color="#3941FF" />
            </linearGradient>
          </defs>
          <!-- Three overlapping translucent agent circles -->
          <circle cx="250" cy="155" r="106" fill={data.agents[0].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[0].id === 'codex' ? 'url(#venn-cx)' : data.agents[0].color} fill-opacity="0.14" stroke={data.agents[0].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[0].id === 'codex' ? 'url(#venn-cx)' : data.agents[0].color} stroke-width="2" />
          <circle cx="192" cy="242" r="106" fill={data.agents[1].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[1].id === 'codex' ? 'url(#venn-cx)' : data.agents[1].color} fill-opacity="0.14" stroke={data.agents[1].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[1].id === 'codex' ? 'url(#venn-cx)' : data.agents[1].color} stroke-width="2" />
          <circle cx="308" cy="242" r="106" fill={data.agents[2].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[2].id === 'codex' ? 'url(#venn-cx)' : data.agents[2].color} fill-opacity="0.14" stroke={data.agents[2].id === 'antigravity' ? 'url(#venn-ag)' : data.agents[2].id === 'codex' ? 'url(#venn-cx)' : data.agents[2].color} stroke-width="2" />

          <!-- Outer agent titles (never overlap counts) -->
          <text x="250" y="34" text-anchor="middle" fill="var(--text-primary)" font-size="14" font-weight="700" font-family="var(--font-display)">
            {data.agents[0].label} ({data.agents[0].count})
          </text>
          <text x="112" y="366" text-anchor="middle" fill="var(--text-primary)" font-size="14" font-weight="700" font-family="var(--font-display)">
            {data.agents[1].label} ({data.agents[1].count})
          </text>
          <text x="388" y="366" text-anchor="middle" fill="var(--text-primary)" font-size="14" font-weight="700" font-family="var(--font-display)">
            {data.agents[2].label} ({data.agents[2].count})
          </text>

          <!-- Clickable count pills inside each of the 7 regions -->
          {#each vennRegions as reg (reg.mask)}
            {@const active = selectedMask === reg.mask}
            <g
              class="cursor-pointer"
              role="button"
              tabindex="0"
              opacity={reg.count === 0 ? 0.35 : 1}
              onclick={() => reg.count > 0 && toggleMask(reg.mask)}
              onkeydown={(e) => {
                if ((e.key === 'Enter' || e.key === ' ') && reg.count > 0) {
                  e.preventDefault();
                  toggleMask(reg.mask);
                }
              }}
            >
              <title>{reg.label}: {reg.count} entries</title>
              <rect
                x={reg.x - 22}
                y={reg.y - 14}
                width="44"
                height="28"
                rx="14"
                fill={active ? 'var(--accent)' : 'var(--bg-surface)'}
                stroke={active ? 'var(--accent)' : 'var(--border-strong)'}
                stroke-width={active ? '2' : '1.2'}
              />
              <text
                x={reg.x}
                y={reg.y + 4.5}
                text-anchor="middle"
                fill={active ? 'var(--accent-text)' : 'var(--text-primary)'}
                font-size="13"
                font-weight="700"
                font-family="var(--sans)"
              >{reg.count}</text>
            </g>
          {/each}
        </svg>
      </div>
    {/if}
  </section>

  <!-- Synchronized Entry Explorer for the Selected Intersection -->
  <section class="surface-pill-card p-[var(--card-pad)] space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2.5">
        <h3 class="text-[18px] font-bold tracking-tight m-0">
          {activeBucket ? bucketLabel(activeBucket.agents) : 'All Context Entries'}
        </h3>
        <span class="pill pill-neutral num">{visibleEntries.length} shown</span>
        {#if activeBucket}
          <button type="button" class="btn btn-sm !min-w-0 !px-3" onclick={() => (selectedMask = null)}>Show All</button>
        {/if}
      </div>
      <div class="relative w-full sm:w-64">
        <Search size={18} strokeWidth={1.9} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] pointer-events-none" />
        <input
          type="search"
          class="h-[var(--h-control)] !pl-10 {search ? '!pr-10' : '!pr-4'} w-full"
          placeholder="Filter entries"
          bind:value={search}
          aria-label="Filter intersection entries"
        />
        {#if search}
          <button
            type="button"
            class="absolute right-2 top-1/2 -translate-y-1/2 w-[26px] h-[26px] rounded-full flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer border-0 bg-transparent transition-colors"
            aria-label="Clear search"
            onclick={() => (search = '')}
          >
            <X size={15} strokeWidth={2.1} />
          </button>
        {/if}
      </div>
    </div>

    {#if visibleEntries.length === 0}
      <div class="surface-soft p-6 text-center text-[15px] text-[var(--text-muted)]">
        No matching entries in this intersection.
      </div>
    {:else}
      <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {#each visibleEntries as entry (entry.key)}
          <button
            type="button"
            class="group surface-soft p-4 text-left flex flex-col justify-between gap-3 transition-[border-color,background-color] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-card-tint)] cursor-pointer"
            onclick={() => onOpenFile?.(entry.path, entry.label)}
          >
            <div class="min-w-0 w-full">
              <div class="mono text-[14.5px] font-semibold truncate">{entry.label}</div>
              <div class="text-[13px] text-[var(--text-muted)] mt-0.5 num">
                {entry.kind} · {entry.scope} · {formatBytes(entry.loadedBytes)} · {formatTokens(entry.estTokens)}
              </div>
            </div>
            <div class="w-full flex flex-wrap items-center justify-between gap-2">
              <div class="flex flex-wrap items-center gap-1.5 min-w-0">
                {#each entry.agents as agId (agId)}
                  <span class="pill pill-neutral !px-2.5 !text-[12.5px]">
                    <AgentIcon agent={agId} size={15} />
                    {agentName(agId)}
                  </span>
                {/each}
              </div>
              <span class="pill shrink-0 bg-[var(--bg-surface)] border-[var(--border-strong)] text-[var(--text-primary)] group-hover:border-[var(--accent)] group-hover:text-[var(--accent)] transition-colors !px-3 !font-semibold">
                <FilePenLine size={15} strokeWidth={1.9} />
                Open
              </span>
            </div>
          </button>
        {/each}
      </div>
    {/if}
  </section>
</div>
