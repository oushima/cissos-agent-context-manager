<script lang="ts">
  import { ChartBar, Check, CheckSquare, CircleDot, FilePenLine, FileStack, Lock, Search, Share2, Trash2, X } from '@lucide/svelte';
  import AgentIcon from './AgentIcon.svelte';
  import DeleteEntriesSheet, { type DeletableEntryItem } from './DeleteEntriesSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import MorphTabs from './MorphTabs.svelte';
  import PublisherBadge from './PublisherBadge.svelte';
  import type { ContextEntry, InspectReport } from '../lib/types';
  import { agentColor, fileName, formatBytes, formatTokens } from '../lib/api';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    report: InspectReport | null;
    project?: string;
    onOpenFile?: (path: string, title?: string) => void;
    onDeleted?: () => void;
  }

  interface EntryRecord {
    key: string;
    path: string;
    label: string;
    kind: ContextEntry['kind'];
    scope: ContextEntry['scope'];
    publisher?: ContextEntry['publisher'];
    publisherName?: string;
    estTokens: number;
    loadedBytes: number;
    agents: string[];
    agentPaths: Record<string, string>;
    isProtected: boolean;
    maskKey: string;
  }

  interface IntersectionBucket {
    maskKey: string;
    agents: string[];
    entries: EntryRecord[];
    totalTokens: number;
    shared: boolean;
  }

  let { report, project = '', onOpenFile, onDeleted }: Props = $props();
  let mode = $state<'upset' | 'venn'>('upset');
  let selectedMask = $state<string | null>(null);
  let search = $state('');
  let selectMode = $state(false);
  let selectedKeys = $state<string[]>([]);
  let deleteSheetOpen = $state(false);
  let deleteSheetEntries = $state<DeletableEntryItem[]>([]);

  const modeOptions = $derived([
    { id: 'upset', label: t('graph.upset'), icon: ChartBar },
    { id: 'venn', label: t('graph.venn'), icon: CircleDot },
  ]);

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
            publisher: e.publisher,
            publisherName: e.publisher_name,
            estTokens: e.est_tokens,
            loadedBytes: e.loaded_bytes,
            agents: [],
            agentPaths: {},
            isProtected: false,
            maskKey: '',
          };
          map.set(key, rec);
        }
        if (!rec.agents.includes(a.agent)) rec.agents.push(a.agent);
        rec.agentPaths[a.agent] = e.path;
        if (
          e.scope === 'managed_policy' ||
          e.sync_state === 'cloud_placeholder' ||
          e.publisher === 'anthropic' ||
          e.publisher === 'openai' ||
          e.publisher === 'google' ||
          e.publisher === 'plugin'
        ) {
          rec.isProtected = true;
        }
        if (!rec.publisher || rec.publisher === 'local') {
          rec.publisher = e.publisher;
          rec.publisherName = e.publisher_name;
        }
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

  const agentLabelsMap = $derived.by<Record<string, string>>(() => {
    const out: Record<string, string> = {};
    for (const a of data.agents) {
      out[a.id] = a.label;
    }
    return out;
  });

  const selectableVisible = $derived(visibleEntries.filter((e) => !e.isProtected));

  function toggleSelectMode() {
    selectMode = !selectMode;
    if (!selectMode) selectedKeys = [];
  }

  function toggleSelected(key: string) {
    if (selectedKeys.includes(key)) {
      selectedKeys = selectedKeys.filter((k) => k !== key);
    } else {
      selectedKeys = [...selectedKeys, key];
    }
  }

  function selectAllVisible() {
    const set = new Set(selectedKeys);
    for (const e of selectableVisible) set.add(e.key);
    selectedKeys = [...set];
  }

  function clearSelection() {
    selectedKeys = [];
  }

  function openDeleteOne(entry: EntryRecord) {
    deleteSheetEntries = [entry];
    deleteSheetOpen = true;
  }

  function openDeleteSelected() {
    const chosen = data.entries.filter((e) => selectedKeys.includes(e.key) && !e.isProtected);
    if (chosen.length === 0) return;
    deleteSheetEntries = chosen;
    deleteSheetOpen = true;
  }

  function handleDeleted() {
    selectedKeys = [];
    selectMode = false;
    onDeleted?.();
  }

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

<div class="space-y-5 min-w-0 w-full max-w-full">
  <section class="surface-pill-card p-[var(--card-pad)] space-y-5 min-w-0 w-full max-w-full overflow-x-clip">
    <div class="flex flex-wrap items-center justify-between gap-3 min-w-0">
      <div class="min-w-0 pl-3 flex-1">
        <div class="flex items-center gap-2">
          <h2 class="text-[20px] font-bold tracking-tight m-0">{t('graph.title')}</h2>
          <InfoButton topic="overlap" variant="subtle" />
        </div>
        <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0 mt-0.5">
          {t('graph.subtitle')}
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2 min-w-0 shrink-0 max-w-full">
        <span class="pill pill-neutral num !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold">
          <FileStack size={16} strokeWidth={1.9} class="shrink-0 opacity-75" />
          {t('graph.unique', { n: data.entries.length })}
        </span>
        <span class="pill pill-accent num !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold">
          <Share2 size={16} strokeWidth={1.9} class="shrink-0" />
          {t('graph.shared', { n: data.sharedCount })}
        </span>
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
      <div
        class="surface-soft p-4 sm:p-6 overflow-x-auto min-w-0 w-full max-w-full"
        style="-webkit-overflow-scrolling: touch; overscroll-behavior-x: contain; touch-action: pan-x pan-y;"
      >
        <div class="min-w-[600px] max-w-[920px] mx-auto grid grid-cols-[248px_1fr] gap-x-6 gap-y-4 items-end">
          <!-- Top-left legend header -->
          <div class="pb-1">
            <div class="print-label">{t('graph.intersectionSize')}</div>
            <div class="text-[13px] text-[var(--text-muted)] mt-0.5">{t('graph.clickFilter')}</div>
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
                class="group h-full flex flex-col items-center justify-end gap-1.5 bg-transparent border-0 p-0 cursor-pointer transition-opacity duration-150 ease-out"
                style="opacity: {dimmed ? 0.35 : 1};"
                onclick={() => toggleMask(bucket.maskKey)}
                aria-pressed={active}
                title="{bucketLabel(bucket.agents)}: {bucket.entries.length} entries ({formatTokens(bucket.totalTokens)})"
              >
                <span class="text-[13px] font-semibold num text-[var(--text-primary)]">{bucket.entries.length}</span>
                <div class="w-full max-w-[36px] flex-1 flex items-end justify-center">
                  <div
                    class="w-full rounded-t-[10px] rounded-b-[4px] transition-[height,background-color] duration-200 ease-out"
                    style="height: {hPct}%; background: {active ? 'var(--accent)' : bucket.shared ? 'var(--text-secondary)' : agentColor(bucket.agents[0])};"
                  ></div>
                </div>
              </button>
            {/each}
          </div>

          <!-- Bottom-left: Horizontal Set Size bars (py-[13px] matches matrix py-1 + py-2 + 1px border exactly) -->
          <div class="space-y-3 py-[13px]">
            {#each data.agents as ag (ag.id)}
              {@const wPct = Math.max(8, Math.round((ag.count / data.maxAgentCount) * 100))}
              <div class="h-8 flex items-center justify-between gap-3">
                <div class="flex items-center gap-2 min-w-0">
                  <AgentIcon agent={ag.id} size={18} />
                  <span class="text-[14px] font-semibold whitespace-nowrap">{ag.label}</span>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  <div class="w-12 h-2 rounded-full bg-[var(--border)] overflow-hidden">
                    <div class="h-full rounded-full" style="width: {wPct}%; background: {ag.color};"></div>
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
                class="group relative isolate rounded-[24px] py-2 border border-transparent bg-transparent cursor-pointer flex flex-col items-center gap-3 transition-opacity duration-150 ease-out"
                style="opacity: {dimmed ? 0.35 : 1};"
                onclick={() => toggleMask(bucket.maskKey)}
                aria-label="Filter {bucketLabel(bucket.agents)}"
                title="{bucketLabel(bucket.agents)}: {bucket.entries.length} entries ({formatTokens(bucket.totalTokens)})"
              >
                <!-- Compositor-only hover/active capsule (avoids bg-transparent repaint flicker over SVG icons) -->
                <span
                  class="pointer-events-none absolute -inset-px z-0 rounded-[24px] border bg-[var(--bg-surface)] transition-opacity duration-150 ease-out {active
                    ? 'opacity-100 border-[var(--accent)]'
                    : 'opacity-0 border-transparent group-hover:opacity-100'}"
                  aria-hidden="true"
                ></span>
                <!-- Connecting vertical line spanning active member dots -->
                {#if idxs.length > 1}
                  <span
                    class="absolute inset-x-0 mx-auto z-[1] w-[2px] rounded-full pointer-events-none"
                    style="top: {firstIdx * 44 + 24}px; height: {(lastIdx - firstIdx) * 44}px; background: {active ? 'var(--accent)' : 'var(--text-primary)'};"
                    aria-hidden="true"
                  ></span>
                {/if}
                {#each data.agents as ag (ag.id)}
                  {@const member = bucket.agents.includes(ag.id)}
                  <span class="relative z-10 h-8 flex items-center justify-center pointer-events-none">
                    {#if member}
                      <span
                        class="w-8 h-8 rounded-full bg-[var(--bg-surface)] border flex items-center justify-center transition-[border-color] duration-150 ease-out {active
                          ? 'border-[var(--accent)]'
                          : 'border-[var(--border-strong)]'}"
                      >
                        <AgentIcon agent={ag.id} size={17} />
                      </span>
                    {:else}
                      <span
                        class="w-2.5 h-2.5 rounded-full"
                        style="background: var(--border-strong); opacity: 0.36;"
                        aria-hidden="true"
                      ></span>
                    {/if}
                  </span>
                {/each}
              </button>
            {/each}
          </div>
        </div>
      </div>

      <!-- Compact mobile summary pills for effortless 1-tap intersection switching -->
      <div class="md:hidden -mx-[var(--card-pad)] px-[var(--card-pad)] scroll-px-[var(--card-pad)] items-center gap-2 snap-strip">
        <button
          type="button"
          class="btn btn-sm snap-start shrink-0 !min-w-0 !px-3.5 {selectedMask === null ? 'btn-primary' : ''}"
          onclick={() => (selectedMask = null)}
        >All ({data.entries.length})</button>
        {#each data.buckets as bucket (bucket.maskKey)}
          <button
            type="button"
            class="btn btn-sm snap-start shrink-0 !min-w-0 !px-3.5 {selectedMask === bucket.maskKey ? 'btn-primary' : ''}"
            onclick={() => toggleMask(bucket.maskKey)}
          >{bucketLabel(bucket.agents)} ({bucket.entries.length})</button>
        {/each}
        <div class="shrink-0 w-[var(--card-pad)]" aria-hidden="true"></div>
      </div>
    {:else}
      <!-- Interactive 3-Set Geometric Venn Diagram -->
      <div class="surface-soft p-4 sm:p-6 flex flex-col items-center">
        <svg class="block w-full max-w-[500px] h-auto" viewBox="0 0 500 380" role="img" aria-label="Three-agent overlap Venn diagram">
          <!-- Three overlapping translucent agent circles -->
          <circle cx="250" cy="155" r="106" fill={data.agents[0].color} fill-opacity="0.14" stroke={data.agents[0].color} stroke-width="2" />
          <circle cx="192" cy="242" r="106" fill={data.agents[1].color} fill-opacity="0.14" stroke={data.agents[1].color} stroke-width="2" />
          <circle cx="308" cy="242" r="106" fill={data.agents[2].color} fill-opacity="0.14" stroke={data.agents[2].color} stroke-width="2" />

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
  <section class="surface-pill-card p-[var(--card-pad)] space-y-4 min-w-0 w-full max-w-full overflow-x-clip">
    <div class="flex flex-wrap items-center justify-between gap-3 min-w-0">
      <div class="flex flex-wrap items-center gap-2.5 min-w-0 pl-3">
        <h3 class="text-[18px] font-bold tracking-tight m-0">
          {activeBucket ? bucketLabel(activeBucket.agents) : t('graph.allEntries')}
        </h3>
        <span class="pill pill-neutral num shrink-0">{t('graph.shown', { n: visibleEntries.length })}</span>
        {#if activeBucket}
          <button type="button" class="btn btn-sm !min-w-0 !px-3 shrink-0" onclick={() => (selectedMask = null)}>{t('graph.showAll')}</button>
        {/if}
      </div>
      <div class="flex items-center gap-2 w-full sm:w-auto min-w-0">
        <div class="relative flex-1 sm:w-64 min-w-0">
          <Search size={18} strokeWidth={1.9} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] pointer-events-none" />
          <input
            type="search"
            class="h-[var(--h-control)] !pl-10 {search ? '!pr-10' : '!pr-4'} w-full"
            placeholder={t('common.filterEntries')}
            bind:value={search}
            aria-label={t('common.filterEntries')}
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
        {#if visibleEntries.length > 0 && project}
          <button
            type="button"
            class="btn !min-w-0 !px-3.5 shrink-0 {selectMode ? 'btn-primary' : ''}"
            onclick={toggleSelectMode}
            aria-pressed={selectMode}
          >
            <CheckSquare size={16} strokeWidth={1.9} />
            <span>{selectMode ? t('graph.doneSelecting') : t('graph.select')}</span>
          </button>
        {/if}
      </div>
    </div>

    {#if selectMode && project}
      <div class="surface-soft px-3.5 py-2.5 flex flex-wrap items-center justify-between gap-2.5">
        <div class="flex flex-wrap items-center gap-2">
          <span class="pill pill-neutral num !font-semibold">{t('graph.selectedCount', { n: selectedKeys.length })}</span>
          <button
            type="button"
            class="btn btn-sm !min-w-0 !px-3"
            disabled={selectableVisible.length === 0}
            onclick={selectAllVisible}
          >{t('graph.selectAll')}</button>
          {#if selectedKeys.length > 0}
            <button
              type="button"
              class="btn btn-sm !min-w-0 !px-3"
              onclick={clearSelection}
            >{t('graph.clearSelection')}</button>
          {/if}
        </div>
        <button
          type="button"
          class="btn btn-sm !min-w-0 !px-3.5 border-0 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed"
          style="background: var(--err); color: var(--err-text);"
          disabled={selectedKeys.length === 0}
          onclick={openDeleteSelected}
        >
          <Trash2 size={15} strokeWidth={1.9} />
          {t('graph.deleteSelected')}
        </button>
      </div>
    {/if}

    {#if visibleEntries.length === 0}
      <div class="surface-soft p-6 text-center text-[15px] text-[var(--text-muted)]">
        {t('graph.empty')}
      </div>
    {:else}
      <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3 min-w-0 w-full">
        {#each visibleEntries as entry (entry.key)}
          {@const selected = selectedKeys.includes(entry.key)}
          <div
            role="button"
            tabindex="0"
            class="group surface-soft p-4 text-left flex flex-col gap-3 min-w-0 w-full max-w-full overflow-hidden transition-[border-color,background-color] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] {selectMode && entry.isProtected
              ? 'opacity-60 cursor-not-allowed'
              : selected
                ? 'border-[var(--accent)] bg-[var(--bg-card-tint)] cursor-pointer'
                : 'hover:border-[var(--border-strong)] hover:bg-[var(--bg-card-tint)] cursor-pointer'}"
            onclick={() => {
              if (selectMode) {
                if (!entry.isProtected) toggleSelected(entry.key);
              } else {
                onOpenFile?.(entry.path, entry.label);
              }
            }}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                if (selectMode) {
                  if (!entry.isProtected) toggleSelected(entry.key);
                } else {
                  onOpenFile?.(entry.path, entry.label);
                }
              }
            }}
            aria-pressed={selectMode ? selected : undefined}
          >
            <div class="flex items-start justify-between gap-2 min-w-0 w-full">
              <div class="min-w-0 flex-1">
                <div class="mono text-[14.5px] font-semibold truncate">{entry.label}</div>
                <div class="text-[13px] text-[var(--text-muted)] mt-0.5 num">
                  {entry.kind} · {entry.scope} · {formatBytes(entry.loadedBytes)} · {formatTokens(entry.estTokens)}
                </div>
              </div>
              {#if selectMode}
                {#if entry.isProtected}
                  <span class="pill pill-neutral shrink-0 !px-2 !text-[12px]" title={t('graph.protectedTip')}>
                    <Lock size={15} strokeWidth={1.9} />
                  </span>
                {:else}
                  <span
                    class="w-6 h-6 rounded-[8px] border shrink-0 flex items-center justify-center transition-colors {selected
                      ? 'bg-[var(--accent)] border-[var(--accent)] text-[var(--accent-text)]'
                      : 'bg-[var(--bg-surface)] border-[var(--border-strong)]'}"
                    aria-hidden="true"
                  >
                    {#if selected}
                      <Check size={15} strokeWidth={2.4} />
                    {/if}
                  </span>
                {/if}
              {/if}
            </div>
            <div class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2.5 gap-y-2 items-center min-w-0 w-full">
              {#if entry.publisher && entry.publisher !== 'local'}
                <span class="text-[12px] font-medium text-[var(--text-muted)] whitespace-nowrap">
                  {t('pub.source')}
                </span>
                <div class="flex flex-wrap items-center gap-1.5 min-w-0">
                  <PublisherBadge
                    publisher={entry.publisher}
                    publisherName={entry.publisherName}
                    compact={true}
                  />
                </div>
              {/if}
              <span class="text-[12px] font-medium text-[var(--text-muted)] whitespace-nowrap">
                {t('pub.loadedIn')}
              </span>
              <div class="flex flex-wrap items-center gap-1.5 min-w-0">
                {#each entry.agents as agId (agId)}
                  <span class="pill pill-neutral !px-2.5 !text-[12.5px]">
                    <AgentIcon agent={agId} size={15} />
                    {agentName(agId)}
                  </span>
                {/each}
              </div>
            </div>
            <div class="w-full flex items-center justify-end gap-2 mt-auto pt-1">
              {#if !selectMode && project && !entry.isProtected}
                <button
                  type="button"
                  class="pill shrink-0 bg-[var(--bg-surface)] border-[var(--border-strong)] text-[var(--text-muted)] hover:border-[var(--err)] hover:text-[var(--err)] transition-colors !px-2.5 cursor-pointer"
                  aria-label="{t('graph.delete')} {entry.label}"
                  title={t('graph.delete')}
                  onclick={(e) => {
                    e.stopPropagation();
                    openDeleteOne(entry);
                  }}
                >
                  <Trash2 size={15} strokeWidth={1.9} />
                </button>
              {/if}
              {#if !selectMode}
                <button
                  type="button"
                  class="pill shrink-0 bg-[var(--bg-surface)] border-[var(--border-strong)] text-[var(--text-primary)] group-hover:border-[var(--accent)] group-hover:text-[var(--accent)] transition-colors !px-3.5 !font-semibold cursor-pointer"
                  onclick={(e) => {
                    e.stopPropagation();
                    onOpenFile?.(entry.path, entry.label);
                  }}
                >
                  <FilePenLine size={15} strokeWidth={1.9} />
                  {t('common.open')}
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<DeleteEntriesSheet
  open={deleteSheetOpen}
  {project}
  entries={deleteSheetEntries}
  agentLabels={agentLabelsMap}
  onClose={() => (deleteSheetOpen = false)}
  onDeleted={handleDeleted}
/>
