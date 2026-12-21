<script lang="ts">
  import { animate, stagger } from 'motion';
  import { FilePenLine, MousePointerClick } from '@lucide/svelte';
  import { tick } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import CopyPromptButton from './CopyPromptButton.svelte';
  import HelpTopicSheet from './HelpTopicSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import LoadingPulse from './LoadingPulse.svelte';
  import MotionReveal from './MotionReveal.svelte';
  import PublisherBadge from './PublisherBadge.svelte';
  import { buildBudgetPrompt, buildEntryPrompt } from '../lib/agentPrompts';
  import type { HelpTopicId } from '../lib/helpTopics';
  import type { AgentReport, ContextEntry, InspectReport } from '../lib/types';
  import { agentColor, fileName, formatBytes, formatExactBytes, formatTokens, prefersReducedMotion, shortPath } from '../lib/api';
  import { loadModeInfo, originInfo, syncStateInfo } from '../lib/plainTerms';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    report: InspectReport | null;
    loading?: boolean;
    agentFilter: string;
    search: string;
    onInspectEntry?: (entry: ContextEntry, agent: AgentReport) => void;
    onOpenFile?: (path: string, title?: string) => void;
  }

  let { report, loading = false, agentFilter, search, onInspectEntry, onOpenFile }: Props = $props();

  const FLOW_SKEL_LANES = [
    { color: 'var(--claude)', nameW: '72px', rows: 4 },
    { color: 'var(--codex)', nameW: '58px', rows: 3 },
  ];

  function revealLanes(contentEl: HTMLElement) {
    if (prefersReducedMotion()) return;
    const cards = contentEl.querySelectorAll<HTMLElement>('.flow-lane-card');
    if (cards.length > 0) {
      animate(
        cards,
        { opacity: [0, 1], transform: ['translateY(12px) scale(0.99)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 360, damping: 34, delay: stagger(0.055, { startDelay: 0.03 }) }
      );
    }
    const meters = contentEl.querySelectorAll<HTMLElement>('.flow-meter-bar');
    if (meters.length > 0) {
      animate(
        meters,
        { transform: ['scaleX(0.08)', 'scaleX(1)'] },
        { type: 'spring', stiffness: 300, damping: 30, delay: stagger(0.055, { startDelay: 0.08 }) }
      );
    }
    const inspector = contentEl.querySelector<HTMLElement>('.flow-inspector-card');
    if (inspector) {
      animate(
        inspector,
        { opacity: [0, 1], transform: ['translateY(10px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 360, damping: 34, delay: 0.08 }
      );
    }
  }
  let selectedKey = $state<string | null>(null);
  let drawerContentEl = $state<HTMLElement | null>(null);
  let sheetOpen = $state(false);
  let scopeHelp = $state<HelpTopicId | null>(null);

  function openScopeHelp(scope: ContextEntry['scope']) {
    scopeHelp = scope === 'global' ? 'scope_global' : scope === 'project' ? 'scope_project' : 'scope_policy';
  }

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

  const ADVISORY_TOKEN_TARGET = 15_000;

  function rawPct(used: number, budget?: number): number {
    if (!budget || budget <= 0) return 0;
    return Math.round((used / budget) * 100);
  }

  function barPct(used: number, budget?: number): number {
    return Math.min(100, rawPct(used, budget));
  }

  function meterColor(pct: number): string {
    if (pct >= 90) return 'var(--err)';
    if (pct >= 70) return 'var(--warn)';
    return 'var(--ok)';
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

<MotionReveal {loading} onReveal={revealLanes}>
  {#snippet skeleton()}
    <div class="grid gap-5 lg:grid-cols-[minmax(0,1fr)_336px] min-w-0" aria-busy="true">
      <div class="space-y-5 min-w-0">
        {#each FLOW_SKEL_LANES as lane, lIdx (lIdx)}
          <section class="surface-pill-card overflow-hidden">
            <div class="flex flex-wrap items-center justify-between gap-3 p-[var(--card-pad)] border-b border-[var(--border)] bg-[var(--bg-card-tint)]">
              <div class="flex items-center gap-3 min-w-0">
                <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-center shrink-0">
                  <span class="w-4 h-4 rounded-full" style="background: {lane.color}; opacity: 0.55;"></span>
                </span>
                <div class="skel-strong h-5 rounded-full" style="width: {lane.nameW};"></div>
                <div class="skel-strong h-[var(--h-pill)] w-20 rounded-full"></div>
              </div>
              <div class="skel-strong h-[var(--h-control)] w-48 rounded-full"></div>
            </div>
            <div class="p-[var(--card-pad)] space-y-2.5">
              {#each Array.from({ length: lane.rows }) as _, rIdx (rIdx)}
                <div class="surface-soft px-4 py-3 flex items-center justify-between gap-3">
                  <div class="space-y-1.5 flex-1 min-w-0">
                    <div class="skel-strong h-3.5 rounded-full" style="width: {rIdx % 2 === 0 ? '42%' : '56%'};"></div>
                    <div class="skel-strong h-3 rounded-full opacity-70" style="width: {rIdx % 2 === 0 ? '28%' : '36%'};"></div>
                  </div>
                  <div class="flex items-center gap-2 shrink-0">
                    <div class="skel-strong h-[var(--h-pill)] w-20 rounded-full"></div>
                    <div class="skel-strong h-3.5 w-14 rounded-full"></div>
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/each}
        <div class="flex items-center justify-center">
          <LoadingPulse label={t('flow.loading')} size="sm" />
        </div>
      </div>

      <aside class="hidden lg:block surface-pill-card p-[var(--card-pad)] h-fit space-y-4">
        <div class="skel-strong h-3.5 w-24 rounded-full"></div>
        <div class="surface-soft p-5 space-y-3 flex flex-col items-center">
          <div class="skel-strong w-12 h-12 rounded-full"></div>
          <div class="skel-strong h-3 w-4/5 rounded-full"></div>
          <div class="skel-strong h-3 w-3/5 rounded-full opacity-70"></div>
        </div>
      </aside>
    </div>
  {/snippet}

  {#if !report}
    <div class="surface p-10 text-center text-[var(--text-secondary)]">
      {t('flow.empty')}
    </div>
  {:else}
    <div class="grid gap-5 lg:grid-cols-[minmax(0,1fr)_336px] min-w-0">
      <div class="space-y-5 min-w-0">
        {#each lanes as lane, laneIdx (lane.agent.agent)}
          {@const a = lane.agent}
          {@const bPctRaw = rawPct(a.total_bytes, a.budget_bytes)}
          {@const bPctBar = barPct(a.total_bytes, a.budget_bytes)}
          {@const tPctRaw = rawPct(a.total_est_tokens, a.budget_est_tokens)}
          {@const tPctBar = barPct(a.total_est_tokens, a.budget_est_tokens)}
          <section class="flow-lane-card surface-pill-card overflow-hidden">
          <div class="flex flex-col sm:flex-row sm:flex-wrap sm:items-center sm:justify-between gap-3 p-[var(--card-pad)] border-b border-[var(--border)] bg-[var(--bg-card-tint)]">
            <div class="flex items-start sm:items-center justify-between gap-2.5 min-w-0">
              <div class="flex items-start sm:items-center gap-2.5 sm:gap-3 min-w-0">
                <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-center shrink-0">
                  <AgentIcon agent={a.agent} size={25} />
                </span>
                <div class="flex flex-col sm:flex-row sm:items-center gap-1.5 sm:gap-3 min-w-0 flex-wrap">
                  <h2 class="text-[20px] font-bold tracking-tight truncate m-0 leading-tight sm:leading-[var(--h-control)]">{a.display_name}</h2>
                  <div class="flex flex-wrap items-center gap-1.5">
                    <span class="pill pill-neutral num shrink-0">{t('summary.entries', { n: a.entry_count })}</span>
                    {#if a.truncated_count > 0}
                      <span class="pill pill-err shrink-0">{a.truncated_count} truncated</span>
                    {/if}
                  </div>
                </div>
              </div>
              {#if laneIdx === 0}
                <span class="sm:hidden shrink-0">
                  <InfoButton topic="flow" variant="subtle" />
                </span>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-2.5 w-full sm:w-auto min-w-0 text-[14px] text-[var(--text-secondary)] num">
              {#if a.budget_bytes}
                {@const over = a.total_bytes - a.budget_bytes}
                <span
                  class="rounded-[16px] sm:rounded-full border border-[var(--border)] bg-[var(--bg-surface)] w-full sm:w-auto min-w-0 px-3.5 py-2.5 sm:h-[var(--h-control)] sm:py-0 sm:px-4 text-[length:var(--text-meta)] num flex flex-col sm:flex-row sm:items-center gap-2 sm:gap-2.5"
                  title="{formatExactBytes(a.total_bytes)} / {formatExactBytes(a.budget_bytes)}"
                >
                  <span class="flex items-center justify-between gap-2 min-w-0">
                    <span class="min-w-0 break-words">
                      {t('flow.ofLimit', { used: formatBytes(a.total_bytes), limit: formatBytes(a.budget_bytes) })}
                      <span class="text-[var(--text-muted)]"> · {formatTokens(a.total_est_tokens)}</span>
                    </span>
                    <span
                      class="sm:hidden font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="color: {over > 0 ? 'var(--err)' : meterColor(bPctRaw)};"
                    >{bPctRaw}%</span>
                  </span>
                  <span class="w-full sm:w-20 h-2 rounded-full bg-[var(--border-strong)]/60 overflow-hidden block shrink-0" title="{bPctRaw}%">
                    <span
                      class="flow-meter-bar block h-full rounded-full origin-left transition-[width,background-color] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="width: {bPctBar}%; background: {over > 0 ? 'var(--err)' : meterColor(bPctRaw)}"
                    ></span>
                  </span>
                  <span
                    class="hidden sm:inline font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                    style="color: {over > 0 ? 'var(--err)' : meterColor(bPctRaw)};"
                  >{bPctRaw}%</span>
                </span>
                {#if over > 0}
                  <span class="pill pill-err !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold">
                    {t('flow.overBy', { size: formatBytes(over) })}
                  </span>
                  <CopyPromptButton
                    prompt={buildBudgetPrompt({
                      agentId: a.agent,
                      agentDisplay: a.display_name,
                      usedLabel: formatBytes(a.total_bytes),
                      limitLabel: formatBytes(a.budget_bytes),
                      overLabel: t('flow.overBy', { size: formatBytes(over) }),
                      projectPath: report?.project.path ?? '',
                    })}
                    size="md"
                  />
                {/if}
              {:else if a.budget_est_tokens}
                {@const overTok = a.total_est_tokens - a.budget_est_tokens}
                <span class="rounded-[16px] sm:rounded-full border border-[var(--border)] bg-[var(--bg-surface)] w-full sm:w-auto min-w-0 px-3.5 py-2.5 sm:h-[var(--h-control)] sm:py-0 sm:px-4 text-[length:var(--text-meta)] num flex flex-col sm:flex-row sm:items-center gap-2 sm:gap-2.5">
                  <span class="flex items-center justify-between gap-2 min-w-0">
                    <span class="min-w-0 break-words">
                      {t('flow.ofLimit', { used: formatTokens(a.total_est_tokens), limit: a.budget_est_tokens.toLocaleString('en-US') })}
                    </span>
                    <span
                      class="sm:hidden font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="color: {overTok > 0 ? 'var(--err)' : meterColor(tPctRaw)};"
                    >{tPctRaw}%</span>
                  </span>
                  <span class="w-full sm:w-20 h-2 rounded-full bg-[var(--border-strong)]/60 overflow-hidden block shrink-0" title="{tPctRaw}%">
                    <span
                      class="flow-meter-bar block h-full rounded-full origin-left transition-[width,background-color] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="width: {tPctBar}%; background: {overTok > 0 ? 'var(--err)' : meterColor(tPctRaw)}"
                    ></span>
                  </span>
                  <span
                    class="hidden sm:inline font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                    style="color: {overTok > 0 ? 'var(--err)' : meterColor(tPctRaw)};"
                  >{tPctRaw}%</span>
                </span>
                {#if overTok > 0}
                  <span class="pill pill-err !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold">{t('flow.overLimit')}</span>
                  <CopyPromptButton
                    prompt={buildBudgetPrompt({
                      agentId: a.agent,
                      agentDisplay: a.display_name,
                      usedLabel: formatTokens(a.total_est_tokens),
                      limitLabel: a.budget_est_tokens.toLocaleString('en-US'),
                      overLabel: t('flow.overLimit'),
                      projectPath: report?.project.path ?? '',
                    })}
                    size="md"
                  />
                {/if}
              {:else}
                {@const advPctRaw = rawPct(a.total_est_tokens, ADVISORY_TOKEN_TARGET)}
                {@const advPctBar = barPct(a.total_est_tokens, ADVISORY_TOKEN_TARGET)}
                <span
                  class="rounded-[16px] sm:rounded-full border border-[var(--border)] bg-[var(--bg-surface)] w-full sm:w-auto min-w-0 px-3.5 py-2.5 sm:h-[var(--h-control)] sm:py-0 sm:px-4 text-[length:var(--text-meta)] num flex flex-col sm:flex-row sm:items-center gap-2 sm:gap-2.5"
                  title="{formatExactBytes(a.total_bytes)} · Advisory context target: {ADVISORY_TOKEN_TARGET.toLocaleString('en-US')} tokens (no hard cutoff)"
                >
                  <span class="flex items-center justify-between gap-2 min-w-0">
                    <span class="min-w-0 break-words">
                      {formatBytes(a.total_bytes)}
                      <span class="opacity-45"> · </span>
                      {t('flow.ofTarget', { used: formatTokens(a.total_est_tokens), target: ADVISORY_TOKEN_TARGET.toLocaleString('en-US') })}
                    </span>
                    <span
                      class="sm:hidden font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="color: {meterColor(advPctRaw)};"
                    >{advPctRaw}%</span>
                  </span>
                  <span class="w-full sm:w-20 h-2 rounded-full bg-[var(--border-strong)]/60 overflow-hidden block shrink-0" title="{advPctRaw}%">
                    <span
                      class="flow-meter-bar block h-full rounded-full origin-left transition-[width,background-color] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                      style="width: {advPctBar}%; background: {meterColor(advPctRaw)}"
                    ></span>
                  </span>
                  <span
                    class="hidden sm:inline font-semibold num shrink-0 transition-colors duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]"
                    style="color: {meterColor(advPctRaw)};"
                  >{advPctRaw}%</span>
                </span>
              {/if}
              {#if laneIdx === 0}
                <span class="hidden sm:inline-flex">
                  <InfoButton topic="flow" variant="subtle" />
                </span>
              {/if}
            </div>
          </div>

          {#if lane.entries.length === 0}
            <div class="px-5 py-8 text-[15px] text-[var(--text-muted)]">
              {t('flow.empty')}
            </div>
          {:else}
            <!-- Mobile-only native iOS grouped inset card list (concentric inside .surface-pill-card) -->
            <div class="md:hidden p-[var(--card-pad)] space-y-2">
              {#each lane.entries as entry (`mob:${a.agent}:${entry.path}`)}
                {@const isSelected = selectedKey === `${a.agent}:${entry.path}`}
                <button
                  type="button"
                  class="w-full text-left p-3.5 rounded-[var(--r-inner)] border transition-colors flex items-center justify-between gap-3 {isSelected
                    ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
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
                      <span class="pill !px-2.5 !text-[12px] {badgeClass(entry.load_mode)}" title={loadModeInfo(entry.load_mode).description}>{loadModeInfo(entry.load_mode).label}</span>
                      <span class="pill !px-2.5 !text-[12px] {syncClass(entry.sync_state)}" title={syncStateInfo(entry.sync_state).description}>{syncStateInfo(entry.sync_state).label}</span>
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
                  stroke={agentColor(a.agent)}
                  stroke-width="2"
                />
                {#if a.agent === 'claude' || a.agent === 'codex' || a.agent === 'antigravity'}
                  {@const icoSize = a.agent === 'claude' ? 21 : a.agent === 'codex' ? 19 : 23}
                  <image
                    href="{import.meta.env.BASE_URL}icons/{a.agent}.svg"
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
                  {@const strokeCol = isSelected ? 'var(--accent)' : muted ? 'var(--border-strong)' : agentColor(a.agent)}
                  {@const midConnX = 522 + (lane.agentX - 522) * 0.5}

                  <!-- Scope pill (clickable to explain scope in plain language) -->
                  <g
                    role="button"
                    tabindex="0"
                    class="cursor-pointer transition-opacity hover:opacity-80"
                    aria-label="{t('help.explain')}: {entry.scope}"
                    onclick={(e) => {
                      e.stopPropagation();
                      openScopeHelp(entry.scope);
                    }}
                    onkeydown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        openScopeHelp(entry.scope);
                      }
                    }}
                  >
                    <title>{t('help.explain')}: {entry.scope}</title>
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
                  </g>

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
                      fill={isSelected ? 'var(--accent-soft)' : 'var(--bg-surface)'}
                      stroke={isSelected ? 'var(--accent)' : 'var(--border-strong)'}
                      stroke-width={isSelected ? '1.8' : '1.1'}
                      style="transition: fill 160ms ease, stroke 160ms ease;"
                    />
                    <circle
                      cx="172"
                      cy={cy}
                      r="5.5"
                      fill={isSelected ? 'var(--accent)' : muted ? 'var(--border-strong)' : agentColor(a.agent)}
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
                    >{truncateLabel(`${loadModeInfo(entry.load_mode).label} · ${syncStateInfo(entry.sync_state).label} · ${formatBytes(entry.loaded_bytes)}`, 38)}</text>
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
                <div class="mt-[var(--card-pad)] min-h-[var(--h-control)] px-5 py-2.5 rounded-[var(--r-inner)] bg-[var(--bg-card-tint)] border border-[var(--border)] flex items-center">
                  <p class="text-[14px] text-[var(--text-secondary)] leading-snug m-0">
                    {t('flow.moreShown', { n: lane.entries.length })}
                  </p>
                </div>
              {/if}
            </div>
          {/if}

          {#if a.warnings.length > 0}
            <div class="mx-[var(--card-pad)] mb-[var(--card-pad)] rounded-[var(--r-inner)] border border-[var(--err)]/25 bg-[var(--err-soft)] px-5 py-3 text-[14px] text-[var(--err)] space-y-1">
              {#each a.warnings as w}
                <div class="mono">{w}</div>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>

    <!-- Desktop-only sticky Inspector Drawer -->
    <aside class="flow-inspector-card hidden lg:block surface-pill-card p-[var(--card-pad)] h-fit lg:sticky lg:top-[76px]">
      <div class="min-h-[34px] flex items-center justify-between gap-2 pl-3 mb-3">
        <span class="print-label">{t('flow.inspector')}</span>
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
            <span class="pill {badgeClass(selected.entry.load_mode)}" title={loadModeInfo(selected.entry.load_mode).description}>{loadModeInfo(selected.entry.load_mode).label}</span>
            <span class="pill {syncClass(selected.entry.sync_state)}" title={syncStateInfo(selected.entry.sync_state).description}>{syncStateInfo(selected.entry.sync_state).label}</span>
            <span class="pill pill-neutral" title={originInfo(selected.entry.origin).description}>{originInfo(selected.entry.origin).label}</span>
          </div>

          <div class="surface-soft p-3.5 grid grid-cols-2 gap-3 text-[14px]">
            <div class="col-span-2">
              <div class="print-label">{t('pub.source')}</div>
              <div class="mt-1">
                <PublisherBadge
                  publisher={selected.entry.publisher}
                  publisherName={selected.entry.publisher_name}
                  showLocal={true}
                  compact={true}
                />
              </div>
            </div>
            <div>
              <div class="print-label">{t('pub.loadedIn')}</div>
              <div class="font-semibold mt-1 inline-flex items-center gap-1.5">
                <AgentIcon agent={selected.agent.agent} size={15} />
                {selected.agent.display_name}
              </div>
            </div>
            <div>
              <div class="print-label">{t('flow.type')}</div>
              <div class="mt-1 capitalize">{selected.entry.kind}</div>
            </div>
            <div>
              <div class="print-label">{t('flow.fileSize')}</div>
              <div class="mono mt-1" title={formatExactBytes(selected.entry.bytes)}>{formatBytes(selected.entry.bytes)}</div>
            </div>
            <div>
              <div class="print-label">{t('flow.loadedChat')}</div>
              <div class="mono mt-1" title={formatExactBytes(selected.entry.loaded_bytes)}>{formatBytes(selected.entry.loaded_bytes)}</div>
            </div>
            <div class="col-span-2">
              <div class="print-label">{t('flow.tokens')}</div>
              <div class="mono font-semibold mt-1" style="color: var(--accent);">{formatTokens(selected.entry.est_tokens)}</div>
            </div>
          </div>

          <div>
            <div class="print-label mb-1">{t('flow.reason')}</div>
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
          <div class="space-y-2">
            {#if onOpenFile}
              <button
                type="button"
                class="btn btn-primary w-full"
                onclick={() => onOpenFile?.(selected.entry.path, selected.entry.skill?.name ?? fileName(selected.entry.path))}
              >
                <FilePenLine size={17} strokeWidth={1.9} />
                {t('flow.openDoc')}
              </button>
            {/if}
            <CopyPromptButton
              prompt={buildEntryPrompt({
                agentId: selected.agent.agent,
                agentDisplay: selected.agent.display_name,
                path: selected.entry.path,
                loadMode: selected.entry.load_mode,
                syncState: selected.entry.sync_state,
                bytesLabel: formatBytes(selected.entry.loaded_bytes),
                projectPath: report?.project.path ?? '',
              })}
              size="md"
              fullWidth={true}
            />
          </div>
        </div>
      {:else}
        <div class="surface-soft p-5 text-center space-y-3">
          <div class="w-12 h-12 rounded-full mx-auto flex items-center justify-center" style="background: var(--ht-cyan-soft); color: var(--ht-cyan);">
            <MousePointerClick size={24} strokeWidth={1.9} />
          </div>
          <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
            {t('flow.inspectorHint')}
          </p>
        </div>
      {/if}
    </aside>
  </div>
  {/if}
</MotionReveal>

<!-- Mobile-only slide-up bottom sheet inspector with motion enter & exit -->
{#if report}
  <ActionSheet
    open={sheetOpen && Boolean(selected)}
    title={selected ? fileName(selected.entry.path) : ''}
    subtitle={selected ? `${selected.agent.display_name} · ${selected.entry.scope}` : ''}
    onClose={() => (sheetOpen = false)}
  >
    {#if selected}
      <div class="text-[13px] text-[var(--text-muted)] mono break-all">{shortPath(selected.entry.path)}</div>

      <div class="flex flex-wrap gap-1.5">
        <span class="pill {badgeClass(selected.entry.load_mode)}" title={loadModeInfo(selected.entry.load_mode).description}>{loadModeInfo(selected.entry.load_mode).label}</span>
        <span class="pill {syncClass(selected.entry.sync_state)}" title={syncStateInfo(selected.entry.sync_state).description}>{syncStateInfo(selected.entry.sync_state).label}</span>
        <span class="pill pill-neutral" title={originInfo(selected.entry.origin).description}>{originInfo(selected.entry.origin).label}</span>
      </div>

      <div class="surface-soft p-3.5 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-2 items-center text-[14px]">
        <span class="print-label">{t('pub.source')}</span>
        <div>
          <PublisherBadge
            publisher={selected.entry.publisher}
            publisherName={selected.entry.publisher_name}
            showLocal={true}
            compact={true}
          />
        </div>
        <span class="print-label">{t('pub.loadedIn')}</span>
        <div class="font-semibold inline-flex items-center gap-1.5">
          <AgentIcon agent={selected.agent.agent} size={15} />
          {selected.agent.display_name}
        </div>
      </div>

      <div class="surface-soft p-3.5 grid grid-cols-3 gap-2 text-center text-[14px]">
        <div>
          <div class="print-label">Size</div>
          <div class="num font-semibold mt-1" title={formatExactBytes(selected.entry.bytes)}>{formatBytes(selected.entry.bytes)}</div>
        </div>
        <div>
          <div class="print-label">Loaded</div>
          <div class="num font-semibold mt-1" title={formatExactBytes(selected.entry.loaded_bytes)}>{formatBytes(selected.entry.loaded_bytes)}</div>
        </div>
        <div>
          <div class="print-label">Tokens</div>
          <div class="num font-semibold mt-1" style="color: var(--accent);">{formatTokens(selected.entry.est_tokens)}</div>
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
      {#if selected}
        <CopyPromptButton
          prompt={buildEntryPrompt({
            agentId: selected.agent.agent,
            agentDisplay: selected.agent.display_name,
            path: selected.entry.path,
            loadMode: selected.entry.load_mode,
            syncState: selected.entry.sync_state,
            bytesLabel: formatBytes(selected.entry.loaded_bytes),
            projectPath: report?.project.path ?? '',
          })}
          size="md"
        />
      {/if}
      {#if selected && onOpenFile}
        <button
          type="button"
          class="btn btn-primary flex-1"
          onclick={() => {
            const p = selected.entry.path;
            const t = selected.entry.skill?.name ?? fileName(p);
            sheetOpen = false;
            onOpenFile?.(p, t);
          }}
        >
          <FilePenLine size={16} />
          {t('flow.openDoc')}
        </button>
      {/if}
    {/snippet}
  </ActionSheet>

  <HelpTopicSheet
    open={scopeHelp !== null}
    topic={scopeHelp ?? 'scope_global'}
    onClose={() => (scopeHelp = null)}
  />
{/if}
