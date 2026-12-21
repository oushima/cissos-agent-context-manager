<script lang="ts">
  import { animate } from 'motion';
  import { FilePenLine, MousePointerClick } from '@lucide/svelte';
  import { tick } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import type { AgentReport, ContextEntry, InspectReport } from '../lib/types';
  import { agentColor, fileName, formatBytes, formatTokens, prefersReducedMotion, shortPath } from '../lib/api';

  interface Props {
    report: InspectReport | null;
    agentFilter: string;
    search: string;
    onInspectEntry?: (entry: ContextEntry, agent: AgentReport) => void;
    onOpenFile?: (path: string, title?: string) => void;
  }

  let { report, agentFilter, search, onInspectEntry, onOpenFile }: Props = $props();
  let selectedKey = $state<string | null>(null);
  let drawerContentEl = $state<HTMLElement | null>(null);
  let sheetOpen = $state(false);

  const visibleAgents = $derived.by(() => {
    if (!report) return [];
    return agentFilter === 'all'
      ? report.agents
      : report.agents.filter((a) => a.agent === agentFilter);
  });

  const measureCanvas =
    typeof document !== 'undefined' ? document.createElement('canvas').getContext('2d') : null;

  function measureTextWidth(text: string, font: string, fallbackCharWidth: number): number {
    if (measureCanvas) {
      measureCanvas.font = font;
      return measureCanvas.measureText(text).width;
    }
    return text.length * fallbackCharWidth;
  }

  function truncateLabel(text: string, maxChars: number): string {
    return text.length > maxChars ? `${text.slice(0, maxChars - 1)}…` : text;
  }

  const lanes = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return visibleAgents.map((agent) => {
      const entries = agent.entries.filter((e) => {
        if (!q) return true;
        return (
          e.path.toLowerCase().includes(q) ||
          e.load_mode.toLowerCase().includes(q) ||
          e.origin.toLowerCase().includes(q) ||
          e.sync_state.toLowerCase().includes(q)
        );
      });
      const shown = entries.slice(0, 12);
      const midY = (shown.length * 58 + 32) / 2;
      const tokensLabel = formatTokens(agent.total_est_tokens);
      const nameW = measureTextWidth(
        agent.display_name,
        '700 14.5px "Bricolage Grotesque Variable", "Bricolage Grotesque", -apple-system, sans-serif',
        8.4
      );
      const subW = measureTextWidth(
        tokensLabel,
        '400 12.5px "Geist Mono Variable", "Geist Mono", ui-monospace, monospace',
        7.3
      );
      // Concentric capsule sizing: height=64, r=32, dot centered at x+32 (dot r=7),
      // 11px gap to text at x+50, mirrored ~30px right clearance — zero empty trailing void.
      const agentW = Math.max(148, Math.min(254, Math.ceil(50 + Math.max(nameW, subW) + 30)));
      const agentX = 796 - agentW;
      return { agent, entries, shown, midY, agentW, agentX, tokensLabel };
    });
  });

  const selected = $derived.by(() => {
    if (!selectedKey || !report) return null;
    for (const agent of report.agents) {
      for (const entry of agent.entries) {
        if (`${agent.agent}:${entry.path}` === selectedKey) {
          return { agent, entry };
        }
      }
    }
    return null;
  });

  function badgeClass(mode: ContextEntry['load_mode']): string {
    if (mode === 'always_on') return 'pill-ok';
    if (mode === 'truncated' || mode === 'demoted_to_pointer') return 'pill-err';
    if (mode === 'shadowed') return 'pill-neutral';
    if (mode === 'metadata_only') return 'pill-cobalt';
    return 'pill-warn';
  }

  function syncClass(state: ContextEntry['sync_state']): string {
    if (state === 'verified') return 'pill-ok';
    if (state === 'drifted' || state === 'missing') return 'pill-err';
    if (state === 'cloud_placeholder') return 'pill-warn';
    return 'pill-neutral';
  }

  function pct(used: number, budget?: number): number {
    if (!budget || budget <= 0) return 0;
    return Math.min(100, Math.round((used / budget) * 100));
  }

  /** Match each agent's official logo color or exact SVG gradient. */
  function agentStroke(agentId: string): string {
    if (agentId === 'codex') return 'url(#flow-grad-codex)';
    if (agentId === 'antigravity') return 'url(#flow-grad-antigravity)';
    return agentColor(agentId);
  }

  async function selectNode(agent: AgentReport, entry: ContextEntry, openSheet = false) {
    selectedKey = `${agent.agent}:${entry.path}`;
    if (openSheet) sheetOpen = true;
    onInspectEntry?.(entry, agent);
    await tick();
    if (!openSheet && drawerContentEl && !prefersReducedMotion()) {
      animate(
        drawerContentEl,
        { opacity: [0.4, 1], transform: ['translateY(8px) scale(0.98)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
      );
    }
  }
</script>

{#if !report}
  <div class="surface p-10 text-center text-[var(--text-secondary)]">
    Loading live context resolution
  </div>
{:else}
  <div class="grid gap-5 lg:grid-cols-[1fr_336px]">
    <div class="space-y-5 min-w-0">
      {#each lanes as lane (lane.agent.agent)}
        {@const a = lane.agent}
        {@const bPct = pct(a.total_bytes, a.budget_bytes)}
        {@const tPct = pct(a.total_est_tokens, a.budget_est_tokens)}
        <section class="surface-pill-card overflow-hidden">
          <div class="flex flex-wrap items-center justify-between gap-3 p-[var(--card-pad)] border-b border-[var(--border)] bg-[var(--bg-card-tint)]">
            <div class="flex items-center gap-3 min-w-0">
              <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-center shrink-0">
                <AgentIcon agent={a.agent} size={25} />
              </span>
              <h2 class="text-[20px] font-bold tracking-tight truncate m-0">{a.display_name}</h2>
              <span class="pill pill-neutral num">{a.entry_count} entries</span>
              {#if a.truncated_count > 0}
                <span class="pill pill-err">{a.truncated_count} truncated</span>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-3 text-[14px] text-[var(--text-secondary)] num">
              <span>{formatBytes(a.total_bytes)} loaded</span>
              <span>·</span>
              <span>{formatTokens(a.total_est_tokens)}</span>
              {#if a.budget_bytes}
                <div class="flex items-center gap-2">
                  <svg class="w-24 h-2 rounded-full overflow-hidden block" viewBox="0 0 96 8" preserveAspectRatio="none" aria-hidden="true">
                    <defs>
                      <linearGradient id="bar-grad-codex-{a.agent}" x1="0" y1="0" x2="96" y2="0" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="#B1A7FF" />
                        <stop offset="50%" stop-color="#7A9DFF" />
                        <stop offset="100%" stop-color="#3941FF" />
                      </linearGradient>
                      <linearGradient id="bar-grad-antigravity-{a.agent}" x1="0" y1="0" x2="96" y2="0" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="#3186FF" />
                        <stop offset="28%" stop-color="#00B95C" />
                        <stop offset="52%" stop-color="#FFE432" />
                        <stop offset="76%" stop-color="#FC413D" />
                        <stop offset="100%" stop-color="#3186FF" />
                      </linearGradient>
                    </defs>
                    <rect x="0" y="0" width="96" height="8" rx="4" fill="var(--border)" />
                    <rect
                      x="0"
                      y="0"
                      width={Math.max(4, (bPct / 100) * 96)}
                      height="8"
                      rx="4"
                      fill={bPct >= 90 ? 'var(--ht-pink)' : a.agent === 'codex' ? `url(#bar-grad-codex-${a.agent})` : a.agent === 'antigravity' ? `url(#bar-grad-antigravity-${a.agent})` : agentColor(a.agent)}
                    />
                  </svg>
                  <span>{formatBytes(a.budget_bytes)}</span>
                </div>
              {:else if a.budget_est_tokens}
                <div class="flex items-center gap-2">
                  <svg class="w-24 h-2 rounded-full overflow-hidden block" viewBox="0 0 96 8" preserveAspectRatio="none" aria-hidden="true">
                    <defs>
                      <linearGradient id="bar-grad-codex-{a.agent}" x1="0" y1="0" x2="96" y2="0" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="#B1A7FF" />
                        <stop offset="50%" stop-color="#7A9DFF" />
                        <stop offset="100%" stop-color="#3941FF" />
                      </linearGradient>
                      <linearGradient id="bar-grad-antigravity-{a.agent}" x1="0" y1="0" x2="96" y2="0" gradientUnits="userSpaceOnUse">
                        <stop offset="0%" stop-color="#3186FF" />
                        <stop offset="28%" stop-color="#00B95C" />
                        <stop offset="52%" stop-color="#FFE432" />
                        <stop offset="76%" stop-color="#FC413D" />
                        <stop offset="100%" stop-color="#3186FF" />
                      </linearGradient>
                    </defs>
                    <rect x="0" y="0" width="96" height="8" rx="4" fill="var(--border)" />
                    <rect
                      x="0"
                      y="0"
                      width={Math.max(4, (tPct / 100) * 96)}
                      height="8"
                      rx="4"
                      fill={tPct >= 90 ? 'var(--ht-pink)' : a.agent === 'codex' ? `url(#bar-grad-codex-${a.agent})` : a.agent === 'antigravity' ? `url(#bar-grad-antigravity-${a.agent})` : agentColor(a.agent)}
                    />
                  </svg>
                  <span>{formatTokens(a.budget_est_tokens)}</span>
                </div>
              {/if}
            </div>
          </div>

          {#if lane.entries.length === 0}
            <div class="px-5 py-8 text-[15px] text-[var(--text-muted)]">
              No matching context entries discovered for this agent.
            </div>
          {:else}
            <!-- Mobile-only native iOS grouped inset card list (concentric inside .surface-pill-card) -->
            <div class="md:hidden p-[var(--card-pad)] space-y-2">
              {#each lane.entries as entry (`mob:${a.agent}:${entry.path}`)}
                {@const isSelected = selectedKey === `${a.agent}:${entry.path}`}
                <button
                  type="button"
                  class="w-full text-left p-3.5 rounded-[var(--r-inner)] border transition-colors flex items-center justify-between gap-3 {isSelected
                    ? 'bg-[var(--ht-pink-soft)] border-[var(--ht-pink)]'
                    : 'bg-[var(--bg-subtle)] border-[var(--border)] active:bg-[var(--bg-card-tint)]'}"
                  onclick={() => void selectNode(a, entry, true)}
                >
                  <div class="min-w-0 flex-1 space-y-1.5">
                    <div class="flex items-center gap-2 min-w-0">
                      <span
                        class="swatch-dot !w-2 !h-2 shrink-0"
                        style="background: {entry.load_mode === 'always_on' ? 'var(--ht-cyan)' : entry.load_mode === 'truncated' ? 'var(--ht-pink)' : 'var(--border-strong)'};"
                      ></span>
                      <span class="font-semibold mono text-[15px] truncate">{entry.skill?.name ?? fileName(entry.path)}</span>
                    </div>
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class="pill !px-2.5 !text-[12px] {badgeClass(entry.load_mode)}">{entry.load_mode}</span>
                      <span class="pill !px-2.5 !text-[12px] {syncClass(entry.sync_state)}">{entry.sync_state}</span>
                    </div>
                  </div>
                  <div class="text-right shrink-0">
                    <div class="mono text-[13px] font-semibold" style="color: var(--ht-cyan);">{formatTokens(entry.est_tokens)}</div>
                    <div class="mono text-[12px] text-[var(--text-muted)]">{formatBytes(entry.loaded_bytes)}</div>
                  </div>
                </button>
              {/each}
            </div>

            <!-- Desktop-only wide SVG capsule pipeline -->
            <div class="hidden md:block p-[var(--card-pad)] overflow-x-auto">
              <!-- Rounded capsule vector pipeline with concentric geometry (R_inner = R_outer - pad) -->
              <svg
                class="block w-full min-w-[720px]"
                viewBox="0 0 808 {Math.max(112, lane.shown.length * 58 + 32)}"
                role="img"
                aria-label="{a.display_name} context loading pipeline"
              >
                <defs>
                  <pattern
                    id="ht-dots-{a.agent}"
                    width="12"
                    height="12"
                    patternUnits="userSpaceOnUse"
                  >
                    <circle cx="6" cy="6" r="1.05" fill="var(--border-strong)" opacity="0.55" />
                  </pattern>
                  {#if a.agent === 'codex'}
                    <!-- Exact OpenAI Codex logo gradient (#B1A7FF -> #7A9DFF -> #3941FF) -->
                    <linearGradient
                      id="flow-grad-codex"
                      x1="0"
                      y1="0"
                      x2="0"
                      y2={Math.max(112, lane.shown.length * 58 + 32)}
                      gradientUnits="userSpaceOnUse"
                    >
                      <stop offset="0%" stop-color="#B1A7FF" />
                      <stop offset="50%" stop-color="#7A9DFF" />
                      <stop offset="100%" stop-color="#3941FF" />
                    </linearGradient>
                  {:else if a.agent === 'antigravity'}
                    <!-- Exact Google Antigravity icon blend (Blue -> Green -> Yellow -> Red -> Blue) -->
                    <linearGradient
                      id="flow-grad-antigravity"
                      x1="148"
                      y1={Math.max(112, lane.shown.length * 58 + 32)}
                      x2="796"
                      y2="0"
                      gradientUnits="userSpaceOnUse"
                    >
                      <stop offset="0%" stop-color="#3186FF" />
                      <stop offset="28%" stop-color="#00B95C" />
                      <stop offset="52%" stop-color="#FFE432" />
                      <stop offset="76%" stop-color="#FC413D" />
                      <stop offset="100%" stop-color="#3186FF" />
                    </linearGradient>
                    <linearGradient id="capsule-grad-antigravity" x1="0" y1="1" x2="1" y2="0">
                      <stop offset="0%" stop-color="#3186FF" />
                      <stop offset="26%" stop-color="#00B95C" />
                      <stop offset="50%" stop-color="#FFE432" />
                      <stop offset="74%" stop-color="#FC413D" />
                      <stop offset="100%" stop-color="#3186FF" />
                    </linearGradient>
                  {/if}
                </defs>
                <rect
                  x="0"
                  y="0"
                  width="808"
                  height={Math.max(112, lane.shown.length * 58 + 32)}
                  rx="21"
                  fill="url(#ht-dots-{a.agent})"
                />

                <!-- Target agent pill capsule: dynamic symmetric fit, official agent SVG centered concentrically at (x + r, midY) -->
                <rect
                  x={lane.agentX}
                  y={lane.midY - 32}
                  width={lane.agentW}
                  height="64"
                  rx="32"
                  fill="var(--bg-surface)"
                  stroke={a.agent === 'antigravity' ? 'url(#capsule-grad-antigravity)' : agentStroke(a.agent)}
                  stroke-width="2"
                />
                {#if a.agent === 'claude' || a.agent === 'codex' || a.agent === 'antigravity'}
                  {@const icoSize = a.agent === 'claude' ? 21 : a.agent === 'codex' ? 19 : 23}
                  <image
                    href="/icons/{a.agent}.svg"
                    x={lane.agentX + 32 - icoSize / 2}
                    y={lane.midY - icoSize / 2}
                    width={icoSize}
                    height={icoSize}
                    preserveAspectRatio="xMidYMid meet"
                  />
                {:else}
                  <circle cx={lane.agentX + 32} cy={lane.midY} r="7" fill={agentColor(a.agent)} />
                {/if}
                <text
                  x={lane.agentX + 50}
                  y={lane.midY - 4}
                  fill="var(--text-primary)"
                  font-size="14.5"
                  font-weight="700"
                  font-family="var(--font-display)"
                >{a.display_name}</text>
                <text
                  x={lane.agentX + 50}
                  y={lane.midY + 16}
                  fill="var(--text-muted)"
                  font-size="12.5"
                  font-family="var(--mono)"
                >{lane.tokensLabel}</text>

                {#each lane.shown as entry, i (`${a.agent}:${entry.path}`)}
                  {@const y = 16 + i * 58}
                  {@const cy = y + 24}
                  {@const isSelected = selectedKey === `${a.agent}:${entry.path}`}
                  {@const muted = entry.load_mode === 'shadowed' || entry.load_mode === 'demoted_to_pointer'}
                  {@const strokeCol = isSelected ? 'var(--ht-pink)' : muted ? 'var(--border-strong)' : agentStroke(a.agent)}
                  {@const midConnX = 522 + (lane.agentX - 522) * 0.5}

                  <!-- Scope pill -->
                  <rect
                    x="12"
                    y={y + 8}
                    width="102"
                    height="32"
                    rx="16"
                    fill="var(--bg-surface)"
                    stroke="var(--border-strong)"
                    stroke-width="1"
                  />
                  <text
                    x="63"
                    y={y + 28.5}
                    text-anchor="middle"
                    fill="var(--text-secondary)"
                    font-size="12"
                    font-weight="600"
                    font-family="var(--sans)"
                  >{entry.scope}</text>

                  <!-- Connector: Scope -> Entry -->
                  <path
                    d="M 114 {cy} L 148 {cy}"
                    stroke="var(--border-strong)"
                    stroke-width="1.5"
                    stroke-linecap="round"
                    fill="none"
                  />

                  <!-- Connector: Entry -> Agent -->
                  <path
                    d="M 522 {cy} C {midConnX} {cy}, {midConnX} {lane.midY}, {lane.agentX} {lane.midY}"
                    stroke={strokeCol}
                    stroke-width={isSelected ? '2.5' : '1.5'}
                    stroke-dasharray={muted ? '4 4' : undefined}
                    stroke-linecap="round"
                    fill="none"
                    style="transition: stroke 180ms ease, stroke-width 180ms ease;"
                  />

                  <!-- Entry pill capsule: left dot centered at (148 + 24, cy), right label mirrored at (522 - 24) -->
                  <g
                    class="cursor-pointer"
                    role="button"
                    tabindex="0"
                    onclick={() => void selectNode(a, entry)}
                    onkeydown={(ev) => {
                      if (ev.key === 'Enter' || ev.key === ' ') {
                        ev.preventDefault();
                        void selectNode(a, entry);
                      }
                    }}
                  >
                    <rect
                      x="148"
                      y={y}
                      width="374"
                      height="48"
                      rx="24"
                      fill={isSelected ? 'var(--ht-pink-soft)' : 'var(--bg-surface)'}
                      stroke={isSelected ? 'var(--ht-pink)' : 'var(--border-strong)'}
                      stroke-width={isSelected ? '1.8' : '1.1'}
                      style="transition: fill 160ms ease, stroke 160ms ease;"
                    />
                    <circle
                      cx="172"
                      cy={cy}
                      r="5.5"
                      fill={isSelected ? 'var(--ht-pink)' : muted ? 'var(--border-strong)' : a.agent === 'codex' ? 'url(#flow-grad-codex)' : a.agent === 'antigravity' ? 'url(#flow-grad-antigravity)' : agentColor(a.agent)}
                    />
                    <text
                      x="188"
                      y={y + 20}
                      fill="var(--text-primary)"
                      font-size="13.5"
                      font-weight="650"
                      font-family="var(--mono)"
                    >{truncateLabel(entry.skill?.name ?? fileName(entry.path), 25)}</text>
                    <text
                      x="188"
                      y={y + 37}
                      fill="var(--text-muted)"
                      font-size="11.5"
                      font-family="var(--sans)"
                    >{truncateLabel(`${entry.load_mode} · ${entry.sync_state} · ${formatBytes(entry.loaded_bytes)}`, 36)}</text>
                    <text
                      x="498"
                      y={y + 28.5}
                      text-anchor="end"
                      fill="var(--text-secondary)"
                      font-size="12.5"
                      font-weight="600"
                      font-family="var(--sans)"
                    >{formatTokens(entry.est_tokens)}</text>
                  </g>
                {/each}
              </svg>
              {#if lane.entries.length > 12}
                <p class="mt-3 text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
                  Showing first 12 of {lane.entries.length} entries in the flow print. Switch to Parity &amp; Drift for the complete matrix.
                </p>
              {/if}
            </div>
          {/if}

          {#if a.warnings.length > 0}
            <div class="px-5 py-3.5 border-t border-[var(--border)] bg-[var(--ht-pink-soft)] text-[14px] text-[var(--err)] space-y-1">
              {#each a.warnings as w}
                <div class="mono">{w}</div>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>

    <!-- Desktop-only sticky Inspector Drawer -->
    <aside class="hidden lg:block surface-pill-card p-[var(--card-pad)] h-fit lg:sticky lg:top-[76px]">
      <div class="flex items-center justify-between mb-4">
        <span class="print-label">Inspector</span>
        {#if selected}
          <span class="pill pill-accent mono">{selected.entry.scope}</span>
        {/if}
      </div>

      {#if selected}
        <div bind:this={drawerContentEl} class="space-y-4">
          <div>
            <div class="text-[16px] font-bold mono break-all leading-snug">{fileName(selected.entry.path)}</div>
            <div class="text-[13px] text-[var(--text-muted)] mono break-all mt-1">{shortPath(selected.entry.path)}</div>
          </div>

          <div class="flex flex-wrap gap-1.5">
            <span class="pill {badgeClass(selected.entry.load_mode)}">{selected.entry.load_mode}</span>
            <span class="pill {syncClass(selected.entry.sync_state)}">{selected.entry.sync_state}</span>
            <span class="pill pill-neutral">{selected.entry.origin}</span>
          </div>

          <div class="surface-soft p-3.5 grid grid-cols-2 gap-3 text-[14px]">
            <div>
              <div class="print-label">Agent</div>
              <div class="font-semibold mt-1">{selected.agent.display_name}</div>
            </div>
            <div>
              <div class="print-label">Kind</div>
              <div class="mono mt-1">{selected.entry.kind}</div>
            </div>
            <div>
              <div class="print-label">On Disk</div>
              <div class="mono mt-1">{formatBytes(selected.entry.bytes)}</div>
            </div>
            <div>
              <div class="print-label">Loaded</div>
              <div class="mono mt-1">{formatBytes(selected.entry.loaded_bytes)}</div>
            </div>
            <div class="col-span-2">
              <div class="print-label">Estimate</div>
              <div class="mono font-semibold mt-1" style="color: var(--ht-cyan);">{formatTokens(selected.entry.est_tokens)}</div>
            </div>
          </div>

          <div>
            <div class="print-label mb-1">Reason</div>
            <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">{selected.entry.reason}</p>
          </div>

          {#if selected.entry.globs && selected.entry.globs.length > 0}
            <div>
              <div class="print-label mb-1.5">Globs</div>
              <div class="flex flex-wrap gap-1.5">
                {#each selected.entry.globs as g}
                  <span class="pill pill-neutral mono">{g}</span>
                {/each}
              </div>
            </div>
          {/if}

          {#if selected.entry.symlink_target}
            <div>
              <div class="print-label mb-1">Symlink Target</div>
              <div class="text-[11px] mono break-all text-[var(--text-secondary)] surface-soft p-2.5">{selected.entry.symlink_target}</div>
            </div>
          {/if}
          {#if onOpenFile}
            <button
              type="button"
              class="btn btn-primary w-full"
              onclick={() => onOpenFile?.(selected.entry.path, selected.entry.skill?.name ?? fileName(selected.entry.path))}
            >
              <FilePenLine size={17} strokeWidth={1.9} />
              Read &amp; Edit File
            </button>
          {/if}
        </div>
      {:else}
        <div class="surface-soft p-5 text-center space-y-3">
          <div class="w-12 h-12 rounded-full mx-auto flex items-center justify-center" style="background: var(--ht-cyan-soft); color: var(--ht-cyan);">
            <MousePointerClick size={24} strokeWidth={1.9} />
          </div>
          <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
            Tap any capsule node to inspect its origin, load mode, sync state, and byte accounting.
          </p>
        </div>
      {/if}
    </aside>
  </div>

  <!-- Mobile-only slide-up bottom sheet inspector with motion enter & exit -->
  <ActionSheet
    open={sheetOpen && Boolean(selected)}
    title={selected ? fileName(selected.entry.path) : ''}
    subtitle={selected ? `${selected.agent.display_name} · ${selected.entry.scope}` : ''}
    onClose={() => (sheetOpen = false)}
  >
    {#if selected}
      <div class="text-[13px] text-[var(--text-muted)] mono break-all">{shortPath(selected.entry.path)}</div>

      <div class="flex flex-wrap gap-1.5">
        <span class="pill {badgeClass(selected.entry.load_mode)}">{selected.entry.load_mode}</span>
        <span class="pill {syncClass(selected.entry.sync_state)}">{selected.entry.sync_state}</span>
        <span class="pill pill-neutral">{selected.entry.origin}</span>
      </div>

      <div class="surface-soft p-3.5 grid grid-cols-3 gap-2 text-center text-[14px]">
        <div>
          <div class="print-label">Disk</div>
          <div class="num font-semibold mt-1">{formatBytes(selected.entry.bytes)}</div>
        </div>
        <div>
          <div class="print-label">Loaded</div>
          <div class="num font-semibold mt-1">{formatBytes(selected.entry.loaded_bytes)}</div>
        </div>
        <div>
          <div class="print-label">Tokens</div>
          <div class="num font-semibold mt-1" style="color: var(--ht-cyan);">{formatTokens(selected.entry.est_tokens)}</div>
        </div>
      </div>

      <div>
        <div class="print-label mb-1">Reason</div>
        <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">{selected.entry.reason}</p>
      </div>

      {#if selected.entry.globs && selected.entry.globs.length > 0}
        <div class="flex flex-wrap gap-1.5">
          {#each selected.entry.globs as g}
            <span class="pill pill-neutral mono">{g}</span>
          {/each}
        </div>
      {/if}
    {/if}
    {#snippet footer()}
      {#if selected && onOpenFile}
        <button
          type="button"
          class="btn btn-primary w-full"
          onclick={() => {
            const p = selected.entry.path;
            const t = selected.entry.skill?.name ?? fileName(p);
            sheetOpen = false;
            onOpenFile?.(p, t);
          }}
        >
          <FilePenLine size={16} />
          Read &amp; Edit File
        </button>
      {/if}
    {/snippet}
  </ActionSheet>
{/if}
