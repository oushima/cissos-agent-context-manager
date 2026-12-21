<script lang="ts">
  import { animate, stagger } from 'motion';
  import { flip } from 'svelte/animate';
  import { CheckCircle2, Download, FilePenLine, GitCompareArrows, ListChecks, LoaderCircle, ShieldAlert, Upload, X } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import CopyPromptButton from './CopyPromptButton.svelte';
  import HelpTopicSheet from './HelpTopicSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import LoadingPulse from './LoadingPulse.svelte';
  import MotionBanner from './MotionBanner.svelte';
  import MotionReveal from './MotionReveal.svelte';
  import PublisherBadge from './PublisherBadge.svelte';
  import { buildDriftPrompt, buildFindingPrompt } from '../lib/agentPrompts';
  import type { HelpTopicId } from '../lib/helpTopics';
  import type { CheckReport, ContextEntry, DiffReport, InspectReport, PlanReport } from '../lib/types';
  import {
    fileName,
    formatBytes,
    formatExactBytes,
    formatTokens,
    getDiff,
    postApply,
    postPlan,
    postPull,
    prefersReducedMotion,
  } from '../lib/api';
  import { syncStateInfo } from '../lib/plainTerms';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    report: InspectReport | null;
    check: CheckReport | null;
    loading?: boolean;
    agentFilter: string;
    activeProfile: string;
    search: string;
    onOpenFile?: (path: string, title?: string) => void;
    onOpenFindings?: () => void;
    onRefresh: () => void;
  }

  let { report, check, loading = false, agentFilter, activeProfile, search, onOpenFile, onOpenFindings, onRefresh }: Props = $props();

  const PARITY_SKEL_ROWS = [
    { nameW: '140px', kindW: '56px' },
    { nameW: '180px', kindW: '44px' },
    { nameW: '124px', kindW: '62px' },
    { nameW: '164px', kindW: '48px' },
    { nameW: '132px', kindW: '52px' },
  ];

  function revealParity(contentEl: HTMLElement) {
    if (prefersReducedMotion()) return;
    const trs = [...contentEl.querySelectorAll<HTMLElement>('.parity-row-item')].slice(0, 12);
    if (trs.length > 0) {
      animate(
        trs,
        { opacity: [0, 1], transform: ['translateY(8px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 380, damping: 34, delay: stagger(0.028, { startDelay: 0.03 }) }
      );
    }
  }
  let diffModal = $state<DiffReport | null>(null);
  let planModal = $state<PlanReport | null>(null);
  let scopeHelp = $state<HelpTopicId | null>(null);
  let busy = $state(false);
  let pullingPath = $state<string | null>(null);
  let rowNotices = $state<Record<string, { kind: 'ok' | 'err'; text: string }>>({});

  function openScopeHelp(scope: ContextEntry['scope']) {
    scopeHelp = scope === 'global' ? 'scope_global' : scope === 'project' ? 'scope_project' : 'scope_policy';
  }
  let toast = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  function setRowNotice(path: string, notice: { kind: 'ok' | 'err'; text: string } | null) {
    if (!notice) {
      const next = { ...rowNotices };
      delete next[path];
      rowNotices = next;
      return;
    }
    rowNotices = { ...rowNotices, [path]: notice };
  }

  interface MatrixRow {
    key: string;
    name: string;
    kind: ContextEntry['kind'];
    scope: ContextEntry['scope'];
    byAgent: Record<string, ContextEntry | undefined>;
  }

  const rows = $derived.by((): MatrixRow[] => {
    if (!report) return [];
    const q = search.trim().toLowerCase();
    const map = new Map<string, MatrixRow>();
    for (const agent of report.agents) {
      if (agentFilter !== 'all' && agent.agent !== agentFilter) continue;
      for (const e of agent.entries) {
        const name = e.skill?.name ?? fileName(e.path);
        const key = `${e.kind}:${e.scope}:${name}`;
        if (q && !name.toLowerCase().includes(q) && !e.path.toLowerCase().includes(q) && !e.sync_state.includes(q)) {
          continue;
        }
        let row = map.get(key);
        if (!row) {
          row = { key, name, kind: e.kind, scope: e.scope, byAgent: {} };
          map.set(key, row);
        }
        row.byAgent[agent.agent] = e;
      }
    }
    return [...map.values()].sort((a, b) => a.scope.localeCompare(b.scope) || a.name.localeCompare(b.name));
  });

  const agentIds = $derived(
    report
      ? report.agents
          .filter((a) => agentFilter === 'all' || a.agent === agentFilter)
          .map((a) => ({ id: a.agent, label: a.display_name }))
      : []
  );

  async function openDiff(entry: ContextEntry) {
    busy = true;
    toast = null;
    setRowNotice(entry.path, null);
    try {
      diffModal = await getDiff(entry.path);
    } catch (e) {
      const msg = e instanceof Error ? e.message : 'Diff failed';
      toast = { kind: 'err', text: msg };
      setRowNotice(entry.path, { kind: 'err', text: msg });
    } finally {
      busy = false;
    }
  }

  async function runPull(entry: ContextEntry) {
    const label = fileName(entry.path);
    busy = true;
    pullingPath = entry.path;
    toast = null;
    setRowNotice(entry.path, null);
    try {
      await postPull(entry.path);
      const okMsg = t('parity.pulled', { name: label });
      toast = { kind: 'ok', text: okMsg };
      setRowNotice(entry.path, { kind: 'ok', text: okMsg });
      onRefresh();
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : t('parity.pullFailed', { name: label });
      toast = { kind: 'err', text: errMsg };
      setRowNotice(entry.path, { kind: 'err', text: errMsg });
    } finally {
      busy = false;
      pullingPath = null;
    }
  }

  async function runPlan() {
    busy = true;
    toast = null;
    try {
      planModal = await postPlan(agentFilter, activeProfile);
    } catch (e) {
      toast = { kind: 'err', text: e instanceof Error ? e.message : 'Plan failed' };
    } finally {
      busy = false;
    }
  }

  async function runApply(force = false) {
    busy = true;
    toast = null;
    try {
      const res = await postApply(agentFilter, force, activeProfile);
      toast = {
        kind: 'ok',
        text: `Applied: ${res.written.length} written, ${res.pruned.length} pruned, ${res.unchanged} unchanged.`,
      };
      planModal = null;
      onRefresh();
    } catch (e) {
      toast = { kind: 'err', text: e instanceof Error ? e.message : 'Apply failed' };
    } finally {
      busy = false;
    }
  }

  function pillClass(state: ContextEntry['sync_state']): string {
    if (state === 'verified') return 'pill-ok';
    if (state === 'drifted' || state === 'missing') return 'pill-err';
    if (state === 'cloud_placeholder') return 'pill-warn';
    return 'pill-neutral';
  }
</script>

<div class="space-y-5">
  <div>
    <div class="surface-pill-card p-[var(--card-pad)] flex flex-col gap-2.5 md:flex-row md:flex-wrap md:items-center md:justify-between md:gap-3">
      <div class="flex flex-col gap-2.5 md:flex-row md:flex-wrap md:items-center md:gap-2 min-w-0">
        <!-- Title row: mobile InfoButton hugs the top-right concentric curve -->
        <div class="flex items-start md:items-center justify-between gap-2.5 min-w-0">
          <h2 class="text-[20px] font-bold tracking-tight m-0 pl-2 md:pl-3 md:mr-1 leading-[var(--h-control)] truncate">{t('parity.title')}</h2>
          <span class="md:hidden shrink-0">
            <InfoButton topic="parity" />
          </span>
        </div>

        <!-- Flexible equal-width stat strip on mobile (wraps gracefully for long locales); inline pills on desktop -->
        <div class="flex flex-wrap items-center gap-1.5 w-full md:w-auto md:gap-2">
          {#if loading}
            <span class="skel h-[var(--h-control)] flex-1 md:flex-none md:w-24 rounded-full" aria-hidden="true"></span>
            <span class="skel h-[var(--h-control)] flex-1 md:flex-none md:w-24 rounded-full" aria-hidden="true"></span>
            <span class="skel h-[var(--h-control)] flex-1 md:hidden rounded-full" aria-hidden="true"></span>
          {:else}
            <span class="pill pill-neutral num flex-1 md:flex-none justify-center whitespace-nowrap !h-[var(--h-control)] !px-3 md:!px-4 !text-[13px] md:!text-[length:var(--text-meta)] !font-semibold">{t('summary.rows', { n: rows.length })}</span>
            {#if check}
              <button
                type="button"
                class="pill flex-1 md:flex-none justify-center whitespace-nowrap !h-[var(--h-control)] !px-3 md:!px-4 !text-[13px] md:!text-[length:var(--text-meta)] !font-semibold cursor-pointer transition-opacity hover:opacity-85 {check.summary.errors > 0 ? 'pill-err' : 'pill-ok'}"
                onclick={() => onOpenFindings?.()}
                title={t('findings.title')}
              >
                {check.summary.errors === 1 ? t('summary.errorOne') : t('summary.errorMany', { n: check.summary.errors })}
              </button>
              <span class="pill flex-1 md:flex-none justify-center whitespace-nowrap !h-[var(--h-control)] !px-3 md:!px-4 !text-[13px] md:!text-[length:var(--text-meta)] !font-semibold {check.summary.warnings > 0 ? 'pill-warn' : 'pill-neutral'}">
                {t('summary.warningMany', { n: check.summary.warnings })}
              </span>
            {/if}
          {/if}
        </div>
      </div>

      <!-- Equal 2-column action bar on mobile; inline buttons + InfoButton on desktop -->
      <div class="grid grid-cols-2 gap-2 w-full md:w-auto md:flex md:flex-wrap md:items-center md:gap-2">
        <button class="btn w-full md:w-auto justify-center whitespace-nowrap !min-w-0 !px-3.5 md:!px-4" disabled={busy} onclick={runPlan}>
          <ListChecks size={17} strokeWidth={1.9} class="shrink-0" />
          <span class="truncate">{t('parity.plan')}</span>
        </button>
        <button class="btn btn-primary w-full md:w-auto justify-center whitespace-nowrap !min-w-0 !px-3.5 md:!px-4" disabled={busy} onclick={() => runApply(false)}>
          <Upload size={17} strokeWidth={1.9} class="shrink-0" />
          <span class="truncate">{t('parity.apply')}</span>
        </button>
        <span class="hidden md:inline-flex shrink-0">
          <InfoButton topic="parity" />
        </span>
      </div>
    </div>

    <MotionBanner message={toast} onDismiss={() => (toast = null)} padClass="pt-4" />
  </div>

  <MotionReveal {loading} onReveal={revealParity}>
    {#snippet skeleton()}
      <div class="space-y-4" aria-busy="true">
        <!-- Mobile skeleton cards -->
        <div class="md:hidden space-y-3">
          {#each PARITY_SKEL_ROWS.slice(0, 3) as row, rIdx (rIdx)}
            <div class="surface p-4 space-y-3">
              <div class="flex items-start justify-between gap-2">
                <div class="space-y-2 flex-1">
                  <div class="skel-strong h-4 rounded-full" style="width: {row.nameW};"></div>
                  <div class="skel-strong h-3 rounded-full opacity-70" style="width: {row.kindW};"></div>
                </div>
                <div class="skel-strong h-[var(--h-pill)] w-16 rounded-full"></div>
              </div>
              <div class="space-y-2">
                <div class="surface-soft p-3 flex items-center justify-between gap-2">
                  <div class="skel-strong h-4 w-24 rounded-full"></div>
                  <div class="skel-strong h-[var(--h-control-sm)] w-20 rounded-full"></div>
                </div>
              </div>
            </div>
          {/each}
        </div>

        <!-- Desktop skeleton table -->
        <div class="hidden md:block surface overflow-hidden">
          <div class="grid grid-cols-[1.4fr_120px_1fr_1fr_1fr] gap-4 px-5 py-3.5 border-b border-[var(--border)] bg-[var(--bg-card-tint)]">
            <div class="skel-strong h-3 w-16 rounded-full"></div>
            <div class="skel-strong h-3 w-14 rounded-full"></div>
            <div class="flex items-center gap-2">
              <span class="w-4 h-4 rounded-full" style="background: var(--claude); opacity: 0.45;"></span>
              <div class="skel-strong h-3 w-14 rounded-full"></div>
            </div>
            <div class="flex items-center gap-2">
              <span class="w-4 h-4 rounded-full" style="background: var(--codex); opacity: 0.45;"></span>
              <div class="skel-strong h-3 w-12 rounded-full"></div>
            </div>
            <div class="flex items-center gap-2">
              <span class="w-4 h-4 rounded-full" style="background: var(--antigravity); opacity: 0.45;"></span>
              <div class="skel-strong h-3 w-20 rounded-full"></div>
            </div>
          </div>
          {#each PARITY_SKEL_ROWS as row, rIdx (rIdx)}
            <div class="grid grid-cols-[1.4fr_120px_1fr_1fr_1fr] gap-4 px-5 py-4 border-b border-[var(--border)] last:border-b-0 items-center">
              <div class="space-y-2">
                <div class="skel-strong h-4 rounded-full" style="width: {row.nameW};"></div>
                <div class="skel-strong h-3 rounded-full opacity-70" style="width: {row.kindW};"></div>
              </div>
              <div class="skel-strong h-[var(--h-pill)] w-16 rounded-full"></div>
              {#each [0, 1, 2] as cIdx (cIdx)}
                <div class="space-y-2">
                  {#if (rIdx + cIdx) % 4 === 0}
                    <div class="skel-strong h-3 w-8 rounded-full opacity-45"></div>
                  {:else}
                    <div class="flex items-center gap-2">
                      <div class="skel-strong h-[var(--h-pill)] w-16 rounded-full"></div>
                      <div class="skel-strong h-3.5 w-12 rounded-full opacity-70"></div>
                    </div>
                    <div class="flex items-center gap-2">
                      <div class="skel-strong h-[var(--h-control-sm)] w-16 rounded-full"></div>
                      <div class="skel-strong h-[var(--h-control-sm)] w-16 rounded-full"></div>
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {/each}
        </div>

        <div class="flex items-center justify-center">
          <LoadingPulse label={t('parity.loading')} size="sm" />
        </div>
      </div>
    {/snippet}

    <div class="space-y-5">
      <!-- Mobile-only stacked native drift cards (zero horizontal scroll on iPhone SE) -->
      <div class="md:hidden space-y-3">
        {#each rows as row (row.key)}
          <article class="parity-row-item surface p-4 space-y-3">
        <div class="flex items-start justify-between gap-2 min-w-0">
          <div class="min-w-0">
            <div class="font-bold mono text-[14px] truncate">{row.name}</div>
            <div class="text-[12px] text-[var(--text-muted)]">{row.kind}</div>
          </div>
          <button
            type="button"
            class="pill pill-neutral shrink-0 cursor-pointer hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
            title="{t('help.explain')}: {row.scope}"
            onclick={() => openScopeHelp(row.scope)}
          >{row.scope}</button>
        </div>

        <div class="space-y-2">
          {#each agentIds as a (a.id)}
            {@const entry = row.byAgent[a.id]}
            <div class="surface-soft p-3.5 space-y-2.5 min-w-0">
              <div class="flex items-center justify-between gap-2 min-w-0">
                <div class="flex items-center gap-2 text-[14.5px] font-semibold min-w-0">
                  <AgentIcon agent={a.id} size={17} className="shrink-0" />
                  <span class="truncate">{a.label}</span>
                </div>
                {#if entry}
                  <span class="text-[13px] num text-[var(--text-muted)] shrink-0 whitespace-nowrap">{formatTokens(entry.est_tokens)}</span>
                {:else}
                  <span class="text-[13px] text-[var(--text-muted)] shrink-0 whitespace-nowrap">Not loaded</span>
                {/if}
              </div>
              {#if entry}
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="pill !px-2.5 !text-[12px] {pillClass(entry.sync_state)}" title={syncStateInfo(entry.sync_state).description}>{syncStateInfo(entry.sync_state).label}</span>
                </div>
                <div class="flex items-center gap-2 pt-0.5">
                  {#if onOpenFile}
                    <button class="btn btn-sm flex-1 !min-w-0 !px-2.5 justify-center" onclick={() => onOpenFile?.(entry.path, row.name)} aria-label="Open {row.name}">
                      <FilePenLine size={16} strokeWidth={1.9} />
                      {t('common.open')}
                    </button>
                  {/if}
                  <button class="btn btn-sm flex-1 !min-w-0 !px-2.5 justify-center" disabled={busy} onclick={() => openDiff(entry)}>
                    <GitCompareArrows size={16} strokeWidth={1.9} />
                    {t('common.diff')}
                  </button>
                  {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted' && entry.pullable}
                    <button
                      type="button"
                      class="btn btn-sm btn-primary !min-w-0 !px-3 justify-center shrink-0"
                      disabled={busy}
                      onclick={() => runPull(entry)}
                    >
                      {#if pullingPath === entry.path}
                        <LoaderCircle size={15} strokeWidth={2} class="animate-spin shrink-0" />
                        {t('parity.pulling')}
                      {:else}
                        <Download size={16} strokeWidth={1.9} class="shrink-0" />
                        {t('common.pull')}
                      {/if}
                    </button>
                  {/if}
                  {#if entry.sync_state !== 'verified'}
                    <CopyPromptButton
                      prompt={buildDriftPrompt({
                        name: row.name,
                        scope: row.scope,
                        agentLabel: a.label,
                        path: entry.path,
                        syncState: entry.sync_state,
                        projectPath: report?.project.path ?? '',
                      })}
                      size="sm"
                      iconOnly={true}
                    />
                  {/if}
                </div>
                {#if rowNotices[entry.path]}
                  {@const notice = rowNotices[entry.path]}
                  <div
                    class="mt-1.5 rounded-[12px] border px-3 py-2 text-[12.5px] leading-snug flex items-start gap-2 {notice.kind === 'ok'
                      ? 'border-[var(--ok)] bg-[var(--ok-soft)] text-[var(--ok)]'
                      : 'border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)]'}"
                    role="status"
                  >
                    {#if notice.kind === 'ok'}
                      <CheckCircle2 size={15} strokeWidth={2} class="shrink-0 mt-0.5" />
                    {:else}
                      <ShieldAlert size={15} strokeWidth={2} class="shrink-0 mt-0.5" />
                    {/if}
                    <span class="min-w-0 flex-1 break-words">{notice.text}</span>
                  </div>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
      </article>
    {/each}
  </div>

  <!-- Desktop-only wide parity matrix table -->
  <div class="hidden md:block surface overflow-x-auto">
    <table class="w-full border-collapse text-[14px] min-w-[720px]">
      <thead>
        <tr class="border-b border-[var(--border)] bg-[var(--bg-card-tint)] text-left">
          <th class="px-5 py-3.5 print-label">{t('parity.entry')}</th>
          <th class="px-4 py-3.5 print-label w-32">{t('parity.scope')}</th>
          {#each agentIds as a (a.id)}
            <th class="px-4 py-3.5 print-label">
              <span class="inline-flex items-center gap-1.5">
                <AgentIcon agent={a.id} size={17} />
                {a.label}
              </span>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.key)}
          <tr
            animate:flip={{ duration: 220 }}
            class="parity-row-item border-b border-[var(--border)] last:border-b-0 hover:bg-[var(--bg-card-tint)] transition-colors"
          >
            <td class="px-5 py-4 align-middle">
              <div class="font-semibold mono text-[15px]">{row.name}</div>
              <div class="flex flex-wrap items-center gap-1.5 mt-1">
                <span class="text-[14px] text-[var(--text-muted)]">{row.kind}</span>
                {#each Object.values(row.byAgent).filter((e): e is NonNullable<typeof e> => Boolean(e?.publisher && e.publisher !== 'local')).slice(0, 1) as pubEntry (pubEntry.path)}
                  <PublisherBadge
                    publisher={pubEntry.publisher}
                    publisherName={pubEntry.publisher_name}
                    compact={true}
                  />
                {/each}
              </div>
            </td>
            <td class="px-4 py-4 align-middle">
              <button
                type="button"
                class="pill pill-neutral cursor-pointer hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition-colors"
                title="{t('help.explain')}: {row.scope}"
                onclick={() => openScopeHelp(row.scope)}
              >{row.scope}</button>
            </td>
            {#each agentIds as a (a.id)}
              {@const entry = row.byAgent[a.id]}
              <td class="px-4 py-4 align-middle">
                {#if entry}
                  <div class="space-y-2.5">
                    <div class="flex flex-wrap items-center gap-2">
                      <span class="pill {pillClass(entry.sync_state)}" title={syncStateInfo(entry.sync_state).description}>{syncStateInfo(entry.sync_state).label}</span>
                      <span class="text-[14px] num text-[var(--text-secondary)]" title={formatExactBytes(entry.loaded_bytes)}>{formatBytes(entry.loaded_bytes)}</span>
                      <span class="text-[14px] num text-[var(--text-muted)]">{formatTokens(entry.est_tokens)}</span>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                      {#if onOpenFile}
                        <button class="btn btn-sm" onclick={() => onOpenFile?.(entry.path, row.name)}>
                          <FilePenLine size={16} strokeWidth={1.9} />
                          Open
                        </button>
                      {/if}
                      <button class="btn btn-sm" disabled={busy} onclick={() => openDiff(entry)}>
                        <GitCompareArrows size={16} strokeWidth={1.9} />
                        Diff
                      </button>
                      {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted' && entry.pullable}
                        <button
                          type="button"
                          class="btn btn-sm btn-primary"
                          disabled={busy}
                          onclick={() => runPull(entry)}
                        >
                          {#if pullingPath === entry.path}
                            <LoaderCircle size={15} strokeWidth={2} class="animate-spin shrink-0" />
                            {t('parity.pulling')}
                          {:else}
                            <Download size={16} strokeWidth={1.9} class="shrink-0" />
                            {t('common.pull')}
                          {/if}
                        </button>
                      {/if}
                      {#if entry.sync_state !== 'verified'}
                        <CopyPromptButton
                          prompt={buildDriftPrompt({
                            name: row.name,
                            scope: row.scope,
                            agentLabel: a.label,
                            path: entry.path,
                            syncState: entry.sync_state,
                            projectPath: report?.project.path ?? '',
                          })}
                          size="sm"
                        />
                      {/if}
                    </div>
                    {#if rowNotices[entry.path]}
                      {@const notice = rowNotices[entry.path]}
                      <div
                        class="rounded-[12px] border px-3 py-2 text-[12.5px] leading-snug flex items-start gap-2 {notice.kind === 'ok'
                          ? 'border-[var(--ok)] bg-[var(--ok-soft)] text-[var(--ok)]'
                          : 'border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)]'}"
                        role="status"
                      >
                        {#if notice.kind === 'ok'}
                          <CheckCircle2 size={15} strokeWidth={2} class="shrink-0 mt-0.5" />
                        {:else}
                          <ShieldAlert size={15} strokeWidth={2} class="shrink-0 mt-0.5" />
                        {/if}
                        <span class="min-w-0 flex-1 break-words">{notice.text}</span>
                      </div>
                    {/if}
                  </div>
                {:else}
                  <span class="text-[13px] text-[var(--text-muted)]">—</span>
                {/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if check && check.findings.length > 0}
    <section class="surface p-4 sm:p-5 space-y-3">
      <div class="flex items-center justify-between">
        <h3 class="text-[15px] font-bold tracking-tight m-0 flex items-center gap-2">
          <ShieldAlert size={18} strokeWidth={1.9} style="color: var(--err);" />
          {t('parity.findings')}
        </h3>
        <span class="stamp">{check.findings.length} total</span>
      </div>
      <div class="space-y-2">
        {#each check.findings as f}
          <div class="flex flex-wrap items-center justify-between gap-2.5 text-[13px] p-3 surface-soft">
            <div class="flex flex-wrap items-center gap-2 min-w-0 flex-1">
              <span class="pill {f.severity === 'error' ? 'pill-err' : 'pill-warn'}">{f.code}</span>
              {#if f.agent}
                <span class="pill pill-neutral mono">{f.agent}</span>
              {/if}
              <span class="text-[var(--text-primary)]">{f.message}</span>
              {#if f.path}
                <span class="mono text-[12px] text-[var(--text-muted)] break-all">{fileName(f.path)}{f.line ? `:${f.line}` : ''}</span>
              {/if}
            </div>
            <CopyPromptButton prompt={buildFindingPrompt(f, report?.project.path ?? '')} size="sm" />
          </div>
        {/each}
      </div>
    </section>
  {/if}
    </div>
  </MotionReveal>
</div>

<ActionSheet
  open={Boolean(diffModal)}
  title="Target Diff"
  subtitle={diffModal?.target ?? ''}
  maxWidthClass="md:max-w-[42rem]"
  onClose={() => (diffModal = null)}
>
  {#if diffModal?.has_diff && diffModal.unified}
    <pre class="mono text-[13px] m-0 p-4 surface-soft overflow-x-auto">{diffModal.unified}</pre>
  {:else}
    <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
      No difference against the central store (this target is either in sync or unmanaged).
    </p>
  {/if}
</ActionSheet>

<ActionSheet
  open={Boolean(planModal)}
  title="Render Plan"
  subtitle={planModal ? `Profile: ${planModal.profile}` : ''}
  maxWidthClass="md:max-w-[42rem]"
  onClose={() => (planModal = null)}
>
  {#if !planModal || planModal.items.length === 0}
    <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">No central rules or skills configured yet.</p>
  {:else}
    <div class="space-y-2.5">
      {#each planModal.items as item}
        <div class="p-3.5 surface-soft space-y-1.5">
          <div class="flex flex-wrap items-center gap-2 text-[13px]">
            <span class="pill {item.action === 'blocked' ? 'pill-err' : item.action === 'unchanged' ? 'pill-neutral' : 'pill-ok'}">{item.action}</span>
            <span class="pill pill-neutral">{item.agent}</span>
            <span class="mono truncate">{item.target}</span>
          </div>
          <div class="text-[14px] text-[var(--text-secondary)] leading-relaxed">{item.reason}</div>
        </div>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (planModal = null)}>
      <X size={16} strokeWidth={2} />
      {t('common.cancel')}
    </button>
    {#if planModal?.has_blocked}
      <button type="button" class="btn btn-pink" disabled={busy} onclick={() => runApply(true)}>
        <Upload size={17} strokeWidth={1.9} />
        Force Apply
      </button>
    {:else}
      <button type="button" class="btn btn-primary" disabled={busy || !planModal || planModal.change_count === 0} onclick={() => runApply(false)}>
        <Upload size={17} strokeWidth={1.9} />
        Apply Now
      </button>
    {/if}
  {/snippet}
</ActionSheet>

<HelpTopicSheet
  open={scopeHelp !== null}
  topic={scopeHelp ?? 'scope_global'}
  onClose={() => (scopeHelp = null)}
/>

{#if toast}
  <!-- Viewport-anchored toast so Pull / Diff / Plan / Apply feedback is always visible regardless of scroll -->
  <div
    class="fixed inset-x-3 md:inset-x-auto md:right-6 md:max-w-md z-[90] bottom-[calc(5.75rem+env(safe-area-inset-bottom,0px))] md:bottom-6 pointer-events-auto"
    role="status"
  >
    <div
      class="rounded-[18px] border px-4 py-3 shadow-[0_14px_38px_-12px_rgba(0,0,0,0.35)] bg-[var(--bg-surface)] flex items-start gap-2.5 text-[14px] leading-snug {toast.kind === 'ok'
        ? 'border-[var(--ok)] text-[var(--ok)]'
        : 'border-[var(--err)] text-[var(--err)]'}"
    >
      {#if toast.kind === 'ok'}
        <CheckCircle2 size={18} strokeWidth={2} class="shrink-0 mt-0.5" />
      {:else}
        <ShieldAlert size={18} strokeWidth={2} class="shrink-0 mt-0.5" />
      {/if}
      <span class="min-w-0 flex-1 font-medium text-[var(--text-primary)] break-words">{toast.text}</span>
      <button
        type="button"
        class="w-7 h-7 rounded-full flex items-center justify-center shrink-0 bg-transparent border-0 text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer -mr-1 -mt-0.5"
        aria-label={t('common.close')}
        onclick={() => (toast = null)}
      >
        <X size={15} strokeWidth={2} />
      </button>
    </div>
  </div>
{/if}
