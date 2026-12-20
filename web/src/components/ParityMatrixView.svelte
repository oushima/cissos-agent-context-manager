<script lang="ts">
  import { animate } from 'motion';
  import { flip } from 'svelte/animate';
  import type { CheckReport, ContextEntry, DiffReport, InspectReport, PlanReport } from '../lib/types';
  import {
    fileName,
    formatBytes,
    formatTokens,
    getDiff,
    postApply,
    postPlan,
    postPull,
    prefersReducedMotion,
  } from '../lib/api';

  interface Props {
    report: InspectReport | null;
    check: CheckReport | null;
    agentFilter: string;
    activeProfile: string;
    search: string;
    onRefresh: () => void;
  }

  let { report, check, agentFilter, activeProfile, search, onRefresh }: Props = $props();
  let diffModal = $state<DiffReport | null>(null);
  let planModal = $state<PlanReport | null>(null);
  let diffEl = $state<HTMLElement | null>(null);
  let planEl = $state<HTMLElement | null>(null);
  let busy = $state(false);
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

  $effect(() => {
    if (diffModal && diffEl && !prefersReducedMotion()) {
      animate(
        diffEl,
        { opacity: [0, 1], transform: ['scale(0.95) translateY(8px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
      );
    }
  });

  $effect(() => {
    if (planModal && planEl && !prefersReducedMotion()) {
      animate(
        planEl,
        { opacity: [0, 1], transform: ['scale(0.95) translateY(8px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
      );
    }
  });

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
  <div class="surface p-4 sm:p-5 flex flex-wrap items-center justify-between gap-3">
    <div class="flex flex-wrap items-center gap-2.5">
      <h2 class="text-[20px] font-bold tracking-tight m-0">Agent Parity &amp; Drift Matrix</h2>
      <span class="pill pill-neutral num">{rows.length} rows</span>
      {#if check}
        <span class="pill {check.summary.errors > 0 ? 'pill-err' : 'pill-ok'}">
          {check.summary.errors} errors
        </span>
        <span class="pill {check.summary.warnings > 0 ? 'pill-warn' : 'pill-neutral'}">
          {check.summary.warnings} warnings
        </span>
      {/if}
    </div>
    <div class="flex flex-wrap items-center gap-2">
      <button class="btn" disabled={busy} onclick={runPlan}>Plan Changes</button>
      <button class="btn btn-primary" disabled={busy} onclick={() => runApply(false)}>Apply Central</button>
    </div>
  </div>

  {#if toast}
    <div class="surface px-5 py-3 text-[14px] font-medium {toast.kind === 'ok' ? 'text-[var(--ok)] border-[var(--ht-cyan)] bg-[var(--ht-cyan-soft)]' : 'text-[var(--err)] border-[var(--ht-pink)] bg-[var(--ht-pink-soft)]'}">
      {toast.text}
    </div>
  {/if}

  <!-- Mobile-only stacked native drift cards (zero horizontal scroll on iPhone SE) -->
  <div class="md:hidden space-y-3">
    {#each rows as row (row.key)}
      <article class="surface p-4 space-y-3">
        <div class="flex items-start justify-between gap-2 min-w-0">
          <div class="min-w-0">
            <div class="font-bold mono text-[14px] truncate">{row.name}</div>
            <div class="text-[12px] text-[var(--text-muted)]">{row.kind}</div>
          </div>
          <span class="pill pill-neutral shrink-0">{row.scope}</span>
        </div>

        <div class="space-y-2">
          {#each agentIds as a (a.id)}
            {@const entry = row.byAgent[a.id]}
            <div class="surface-soft p-3 flex items-center justify-between gap-2">
              <div class="min-w-0">
                <div class="text-[13px] font-semibold truncate">{a.label}</div>
                {#if entry}
                  <div class="flex flex-wrap items-center gap-1.5 mt-1">
                    <span class="pill !px-2.5 !text-[12px] {pillClass(entry.sync_state)}">{entry.sync_state}</span>
                    <span class="text-[13px] num text-[var(--text-muted)]">{formatTokens(entry.est_tokens)}</span>
                  </div>
                {:else}
                  <div class="text-[13px] text-[var(--text-muted)] mt-0.5">Not loaded</div>
                {/if}
              </div>
              {#if entry}
                <div class="flex items-center gap-1.5 shrink-0">
                  <button class="btn btn-sm !min-w-0 !px-3" disabled={busy} onclick={() => openDiff(entry)}>
                    Diff
                  </button>
                  {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted'}
                    <button class="btn btn-sm btn-pink !min-w-0 !px-3" disabled={busy} onclick={() => runPull(entry)}>
                      Pull
                    </button>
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
          <th class="px-5 py-3.5 print-label">Entry</th>
          <th class="px-4 py-3.5 print-label w-32">Scope</th>
          {#each agentIds as a (a.id)}
            <th class="px-4 py-3.5 print-label">{a.label}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.key)}
          <tr
            animate:flip={{ duration: 220 }}
            class="border-b border-[var(--border)] last:border-b-0 hover:bg-[var(--bg-card-tint)] transition-colors"
          >
            <td class="px-5 py-3.5 align-middle">
              <div class="font-semibold mono text-[14px]">{row.name}</div>
              <div class="text-[13px] text-[var(--text-muted)] mt-0.5">{row.kind}</div>
            </td>
            <td class="px-4 py-3.5 align-middle">
              <span class="pill pill-neutral">{row.scope}</span>
            </td>
            {#each agentIds as a (a.id)}
              {@const entry = row.byAgent[a.id]}
              <td class="px-4 py-3.5 align-middle">
                {#if entry}
                  <div class="space-y-2">
                    <div class="flex flex-wrap items-center gap-2">
                      <span class="pill {pillClass(entry.sync_state)}">{entry.sync_state}</span>
                      <span class="text-[13px] num text-[var(--text-secondary)]">{formatBytes(entry.loaded_bytes)}</span>
                      <span class="text-[13px] num text-[var(--text-muted)]">{formatTokens(entry.est_tokens)}</span>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                      <button class="btn btn-sm" disabled={busy} onclick={() => openDiff(entry)}>
                        Diff
                      </button>
                      {#if entry.origin === 'central_managed' && entry.sync_state === 'drifted'}
                        <button class="btn btn-sm btn-pink" disabled={busy} onclick={() => runPull(entry)}>
                          Pull
                        </button>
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
        <h3 class="text-[15px] font-bold tracking-tight m-0">Check Findings</h3>
        <span class="stamp">{check.findings.length} total</span>
      </div>
      <div class="space-y-2">
        {#each check.findings as f}
          <div class="flex flex-wrap items-center gap-2.5 text-[13px] p-3 surface-soft">
            <span class="pill {f.severity === 'error' ? 'pill-err' : 'pill-warn'}">{f.code}</span>
            {#if f.agent}
              <span class="pill pill-neutral mono">{f.agent}</span>
            {/if}
            <span class="text-[var(--text-primary)]">{f.message}</span>
            {#if f.path}
              <span class="mono text-[12px] text-[var(--text-muted)] break-all">{fileName(f.path)}{f.line ? `:${f.line}` : ''}</span>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

{#if diffModal}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div bind:this={diffEl} class="surface w-full max-w-[min(42rem,calc(100vw-24px))] max-h-[85vh] flex flex-col overflow-hidden">
      <div class="px-5 py-4 border-b border-[var(--border)] flex items-center justify-between gap-3">
        <div class="mono text-[13px] font-semibold truncate">{diffModal.target}</div>
        <button class="btn btn-sm" onclick={() => (diffModal = null)}>Close</button>
      </div>
      <div class="p-5 overflow-auto">
        {#if diffModal.has_diff && diffModal.unified}
          <pre class="mono text-[12px] m-0 p-4 surface-soft overflow-x-auto">{diffModal.unified}</pre>
        {:else}
          <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
            No difference against the central store (this target is either in sync or unmanaged).
          </p>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if planModal}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div bind:this={planEl} class="surface w-full max-w-[min(42rem,calc(100vw-24px))] max-h-[85vh] flex flex-col overflow-hidden">
      <div class="px-5 py-4 border-b border-[var(--border)] flex items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <h3 class="text-[16px] font-bold m-0">Render Plan</h3>
          <span class="stamp">{planModal.profile}</span>
        </div>
        <button class="btn btn-sm" onclick={() => (planModal = null)}>Close</button>
      </div>
      <div class="p-5 overflow-auto space-y-2.5">
        {#if planModal.items.length === 0}
          <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">No central rules or skills configured yet.</p>
        {:else}
          {#each planModal.items as item}
            <div class="p-3.5 surface-soft space-y-1.5">
              <div class="flex flex-wrap items-center gap-2 text-[12px]">
                <span class="pill {item.action === 'blocked' ? 'pill-err' : item.action === 'unchanged' ? 'pill-neutral' : 'pill-ok'}">{item.action}</span>
                <span class="pill pill-neutral mono">{item.agent}</span>
                <span class="mono truncate">{item.target}</span>
              </div>
              <div class="text-[14px] text-[var(--text-secondary)] leading-relaxed">{item.reason}</div>
            </div>
          {/each}
        {/if}
      </div>
      <div class="px-5 py-4 border-t border-[var(--border)] flex items-center justify-end gap-2">
        <button class="btn" onclick={() => (planModal = null)}>Cancel</button>
        {#if planModal.has_blocked}
          <button class="btn btn-pink" disabled={busy} onclick={() => runApply(true)}>Force Apply</button>
        {:else}
          <button class="btn btn-primary" disabled={busy || planModal.change_count === 0} onclick={() => runApply(false)}>Apply Now</button>
        {/if}
      </div>
    </div>
  </div>
{/if}
