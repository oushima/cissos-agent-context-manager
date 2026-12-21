<script lang="ts">
  import { flip } from 'svelte/animate';
  import { Download, FilePenLine, GitCompareArrows, ListChecks, ShieldAlert, Upload } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import CopyPromptButton from './CopyPromptButton.svelte';
  import HelpTopicSheet from './HelpTopicSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import MotionBanner from './MotionBanner.svelte';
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
  } from '../lib/api';
  import { syncStateInfo } from '../lib/plainTerms';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    report: InspectReport | null;
    check: CheckReport | null;
    agentFilter: string;
    activeProfile: string;
    search: string;
    onOpenFile?: (path: string, title?: string) => void;
    onOpenFindings?: () => void;
    onRefresh: () => void;
  }

  let { report, check, agentFilter, activeProfile, search, onOpenFile, onOpenFindings, onRefresh }: Props = $props();
  let diffModal = $state<DiffReport | null>(null);
  let planModal = $state<PlanReport | null>(null);
  let scopeHelp = $state<HelpTopicId | null>(null);
  let busy = $state(false);

  function openScopeHelp(scope: ContextEntry['scope']) {
    scopeHelp = scope === 'global' ? 'scope_global' : scope === 'project' ? 'scope_project' : 'scope_policy';
  }
  let toast = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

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
    try {
      diffModal = await getDiff(entry.path);
    } catch (e) {
      toast = { kind: 'err', text: e instanceof Error ? e.message : 'Diff failed' };
    } finally {
      busy = false;
    }
  }

  async function runPull(entry: ContextEntry) {
    busy = true;
    toast = null;
    try {
      await postPull(entry.path);
      toast = { kind: 'ok', text: `Pulled ${fileName(entry.path)} into central store.` };
      onRefresh();
    } catch (e) {
      toast = { kind: 'err', text: e instanceof Error ? e.message : 'Pull failed' };
    } finally {
      busy = false;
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
    <div class="surface-pill-card p-[var(--card-pad)] flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2">
        <h2 class="text-[20px] font-bold tracking-tight m-0 mr-1 pl-3">{t('parity.title')}</h2>
        <span class="pill pill-neutral num !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold">{t('summary.rows', { n: rows.length })}</span>
        {#if check}
          <button
            type="button"
            class="pill !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold cursor-pointer transition-opacity hover:opacity-85 {check.summary.errors > 0 ? 'pill-err' : 'pill-ok'}"
            onclick={() => onOpenFindings?.()}
            title={t('findings.title')}
          >
            {check.summary.errors === 1 ? t('summary.errorOne') : t('summary.errorMany', { n: check.summary.errors })}
          </button>
          <span class="pill !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold {check.summary.warnings > 0 ? 'pill-warn' : 'pill-neutral'}">
            {t('summary.warningMany', { n: check.summary.warnings })}
          </span>
        {/if}
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <button class="btn" disabled={busy} onclick={runPlan}>
          <ListChecks size={17} strokeWidth={1.9} />
          {t('parity.plan')}
        </button>
        <button class="btn btn-primary" disabled={busy} onclick={() => runApply(false)}>
          <Upload size={17} strokeWidth={1.9} />
          {t('parity.apply')}
        </button>
        <InfoButton topic="parity" />
      </div>
    </div>

    <MotionBanner message={toast} onDismiss={() => (toast = null)} padClass="pt-4" />
  </div>

  <!-- Mobile-only stacked native drift cards (zero horizontal scroll on iPhone SE) -->
  <div class="md:hidden space-y-3">
    {#each rows as row (row.key)}
      <article class="surface p-4 space-y-3">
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
            <div class="surface-soft p-3 flex flex-wrap items-center justify-between gap-2 min-w-0">
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 text-[14px] font-semibold truncate">
                  <AgentIcon agent={a.id} size={17} />
                  <span class="truncate">{a.label}</span>
                </div>
                {#if entry}
                  <div class="flex flex-wrap items-center gap-1.5 mt-1">
                    <span class="pill !px-2.5 !text-[12px] {pillClass(entry.sync_state)}" title={syncStateInfo(entry.sync_state).description}>{syncStateInfo(entry.sync_state).label}</span>
                    <span class="text-[13px] num text-[var(--text-muted)]">{formatTokens(entry.est_tokens)}</span>
                  </div>
                {:else}
                  <div class="text-[13px] text-[var(--text-muted)] mt-0.5">Not loaded</div>
                {/if}
              </div>
              {#if entry}
                <div class="flex items-center gap-1.5 shrink-0">
                  {#if onOpenFile}
                    <button class="btn btn-sm !min-w-0 !px-2.5" onclick={() => onOpenFile?.(entry.path, row.name)} aria-label="Open {row.name}">
                      <FilePenLine size={16} strokeWidth={1.9} />
                      {t('common.open')}
                    </button>
                  {/if}
                  <button class="btn btn-sm !min-w-0 !px-2.5" disabled={busy} onclick={() => openDiff(entry)}>
                    <GitCompareArrows size={16} strokeWidth={1.9} />
                    {t('common.diff')}
                  </button>
                  {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted'}
                    <button class="btn btn-sm btn-pink !min-w-0 !px-3" disabled={busy} onclick={() => runPull(entry)}>
                      <Download size={16} strokeWidth={1.9} />
                      {t('common.pull')}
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
            class="border-b border-[var(--border)] last:border-b-0 hover:bg-[var(--bg-card-tint)] transition-colors"
          >
            <td class="px-5 py-4 align-middle">
              <div class="font-semibold mono text-[15px]">{row.name}</div>
              <div class="flex flex-wrap items-center gap-1.5 mt-1">
                <span class="text-[14px] text-[var(--text-muted)]">{row.kind}</span>
                {#each Object.values(row.byAgent).filter((e) => e.publisher && e.publisher !== 'local').slice(0, 1) as pubEntry (pubEntry.path)}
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
                      {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted'}
                        <button class="btn btn-sm btn-pink" disabled={busy} onclick={() => runPull(entry)}>
                          <Download size={16} strokeWidth={1.9} />
                          Pull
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
    <button type="button" class="btn" onclick={() => (planModal = null)}>Cancel</button>
    {#if planModal?.has_blocked}
      <button type="button" class="btn btn-pink" disabled={busy} onclick={() => runApply(true)}>Force Apply</button>
    {:else}
      <button type="button" class="btn btn-primary" disabled={busy || !planModal || planModal.change_count === 0} onclick={() => runApply(false)}>Apply Now</button>
    {/if}
  {/snippet}
</ActionSheet>

<HelpTopicSheet
  open={scopeHelp !== null}
  topic={scopeHelp ?? 'scope_global'}
  onClose={() => (scopeHelp = null)}
/>
