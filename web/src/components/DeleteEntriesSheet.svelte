<script lang="ts">
  import { AlertTriangle, CheckCircle2, FolderArchive, Link2Off, LoaderCircle, ShieldAlert, Trash2 } from '@lucide/svelte';
  import { animate } from 'motion';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import CheckboxPill from './CheckboxPill.svelte';
  import { postDeleteContextEntries, prefersReducedMotion } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { DeleteEntriesReport, DeleteEntryTarget } from '../lib/types';

  function reveal(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['translateY(6px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 400, damping: 34, mass: 0.8 }
      );
    }
    return {};
  }

  export interface DeletableEntryItem {
    key: string;
    path: string;
    label: string;
    kind: string;
    scope: string;
    agents: string[];
    agentPaths: Record<string, string>;
    isProtected: boolean;
  }

  interface Props {
    open: boolean;
    project: string;
    entries: DeletableEntryItem[];
    agentLabels: Record<string, string>;
    onClose: () => void;
    onDeleted: () => void;
  }

  let { open, project, entries, agentLabels, onClose, onDeleted }: Props = $props();

  let selectedAgentsByKey = $state<Record<string, string[]>>({});
  let allowShared = $state(false);
  let preview = $state<DeleteEntriesReport | null>(null);
  let result = $state<DeleteEntriesReport | null>(null);
  let loadingPreview = $state(false);
  let showSpinner = $state(false);
  let spinnerTimer: ReturnType<typeof setTimeout> | null = null;
  let executing = $state(false);
  let errorMsg = $state<string | null>(null);
  let previewSeq = 0;

  function clearSpinnerTimer() {
    if (spinnerTimer) {
      clearTimeout(spinnerTimer);
      spinnerTimer = null;
    }
    showSpinner = false;
  }

  const allAvailableAgents = $derived.by(() => {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const e of entries) {
      for (const a of e.agents) {
        if (!seen.has(a)) {
          seen.add(a);
          out.push(a);
        }
      }
    }
    return out;
  });

  const targets = $derived.by<DeleteEntryTarget[]>(() => {
    const out: DeleteEntryTarget[] = [];
    for (const e of entries) {
      const chosen = selectedAgentsByKey[e.key] ?? [];
      if (chosen.length === 0) continue;
      // Pass each chosen agent's specific path so symlinks can be removed per-provider cleanly.
      const byPath = new Map<string, string[]>();
      for (const ag of chosen) {
        const p = e.agentPaths[ag] ?? e.path;
        const arr = byPath.get(p) ?? [];
        arr.push(ag);
        byPath.set(p, arr);
      }
      for (const [path, agents] of byPath.entries()) {
        out.push({ path, agents });
      }
    }
    return out;
  });

  const hasSharedConflict = $derived(
    (preview?.items ?? []).some((i) => i.shared_with_unselected)
  );

  const readyDeleteCount = $derived(preview?.deleted_count ?? 0);

  function labelForAgent(id: string): string {
    return agentLabels[id] ?? id;
  }

  function resetFromEntries() {
    const next: Record<string, string[]> = {};
    for (const e of entries) {
      next[e.key] = [...e.agents];
    }
    selectedAgentsByKey = next;
    allowShared = false;
    result = null;
    errorMsg = null;
    preview = null;
    clearSpinnerTimer();
  }

  function toggleEntryAgent(key: string, agent: string) {
    const current = selectedAgentsByKey[key] ?? [];
    const exists = current.includes(agent);
    const next = exists ? current.filter((a) => a !== agent) : [...current, agent];
    selectedAgentsByKey = { ...selectedAgentsByKey, [key]: next };
  }

  function applyGlobalAgentFilter(agentId: string | 'all') {
    const next: Record<string, string[]> = {};
    for (const e of entries) {
      if (agentId === 'all') {
        next[e.key] = [...e.agents];
      } else {
        next[e.key] = e.agents.includes(agentId) ? [agentId] : [];
      }
    }
    selectedAgentsByKey = next;
  }

  function isGlobalAgentOnly(agentId: string): boolean {
    let anyMatch = false;
    for (const e of entries) {
      const chosen = selectedAgentsByKey[e.key] ?? [];
      if (e.agents.includes(agentId)) {
        if (chosen.length !== 1 || chosen[0] !== agentId) return false;
        anyMatch = true;
      } else if (chosen.length > 0) {
        return false;
      }
    }
    return anyMatch;
  }

  function isAllSelected(): boolean {
    if (entries.length === 0) return false;
    return entries.every((e) => {
      const chosen = selectedAgentsByKey[e.key] ?? [];
      return chosen.length === e.agents.length;
    });
  }

  async function runPreview() {
    if (!open || result || !project) return;
    if (targets.length === 0) {
      clearSpinnerTimer();
      preview = {
        dry_run: true,
        backup_dir: null,
        items: [],
        deleted_count: 0,
        blocked_count: 0,
        skipped_count: 0,
      };
      loadingPreview = false;
      errorMsg = null;
      return;
    }
    const seq = ++previewSeq;
    loadingPreview = true;
    errorMsg = null;
    // Delay spinner so fast localhost dry-runs never flash a loading state before expanding.
    if (!preview && !spinnerTimer) {
      spinnerTimer = setTimeout(() => {
        if (loadingPreview && !preview) showSpinner = true;
      }, 120);
    }
    try {
      const rep = await postDeleteContextEntries(project, targets, true, allowShared);
      if (seq === previewSeq) {
        clearSpinnerTimer();
        preview = rep;
      }
    } catch (err) {
      if (seq === previewSeq) {
        clearSpinnerTimer();
        errorMsg = err instanceof Error ? err.message : 'Preview failed';
      }
    } finally {
      if (seq === previewSeq) {
        loadingPreview = false;
      }
    }
  }

  async function executeDelete() {
    if (targets.length === 0 || readyDeleteCount === 0 || executing) return;
    executing = true;
    errorMsg = null;
    try {
      const rep = await postDeleteContextEntries(project, targets, false, allowShared);
      result = rep;
      onDeleted();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : 'Delete failed';
    } finally {
      executing = false;
    }
  }

  $effect(() => {
    if (open) {
      // Trigger when modal opens with a new entry list.
      void entries.length;
      resetFromEntries();
    }
  });

  $effect(() => {
    if (!open || result) return;
    // Track reactive dependencies explicitly so preview stays synced.
    void targets;
    void allowShared;
    void runPreview();
  });

  const sheetTitle = $derived(
    entries.length === 1 ? t('del.titleOne') : t('del.titleMany', { n: entries.length })
  );
</script>

<ActionSheet
  {open}
  title={sheetTitle}
  subtitle={t('del.subtitle')}
  maxWidthClass="md:max-w-[42rem]"
  {onClose}
>
  {#if errorMsg}
    <div class="surface-soft p-3.5 border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)] text-[14px] flex items-center gap-2.5">
      <ShieldAlert size={16} strokeWidth={2} class="shrink-0" />
      <span>{errorMsg}</span>
    </div>
  {/if}

  {#if result}
    <div use:reveal class="space-y-3">
      <div class="surface-soft p-4 border-[var(--ok)] bg-[var(--ok-soft)] text-[var(--ok)] flex items-start gap-2.5">
        <CheckCircle2 size={18} strokeWidth={2} class="shrink-0 mt-0.5" />
        <div class="min-w-0 space-y-1">
          <div class="text-[15px] font-semibold">
            {t('del.resultSummary', {
              deleted: result.deleted_count,
              blocked: result.blocked_count,
              skipped: result.skipped_count,
            })}
          </div>
          {#if result.backup_dir}
            <div class="text-[13px] mono break-all opacity-90">
              {t('del.backupSaved', { path: result.backup_dir })}
            </div>
          {/if}
        </div>
      </div>

      <div class="space-y-2">
        {#each result.items as item (`${item.target_path ?? item.path}-${item.status}`)}
          <div class="surface-soft p-3 space-y-1">
            <div class="flex items-center justify-between gap-2">
              <span class="mono text-[13.5px] font-semibold break-all">{item.target_path ?? item.path}</span>
              <span
                class="pill shrink-0 !text-[12px] {item.status === 'deleted'
                  ? 'pill-ok'
                  : item.status === 'blocked'
                    ? 'pill-err'
                    : 'pill-neutral'}"
              >{item.status}</span>
            </div>
            <p class="text-[13px] text-[var(--text-secondary)] m-0">{item.reason}</p>
          </div>
        {/each}
      </div>
    </div>
  {:else}
    <!-- Quick provider filter bar -->
    {#if allAvailableAgents.length > 1}
      <div class="space-y-2">
        <div class="text-[13px] font-semibold text-[var(--text-secondary)]">{t('del.providersLabel')}</div>
        <div class="flex flex-wrap items-center gap-2">
          <CheckboxPill
            checked={isAllSelected()}
            label={t('del.allProviders')}
            onchange={() => applyGlobalAgentFilter('all')}
          />
          {#each allAvailableAgents as agId (agId)}
            <CheckboxPill
              checked={isGlobalAgentOnly(agId)}
              label={labelForAgent(agId)}
              onchange={() => applyGlobalAgentFilter(agId)}
            >
              {#snippet leading()}
                <AgentIcon agent={agId} size={15} />
              {/snippet}
            </CheckboxPill>
          {/each}
        </div>
      </div>
    {/if}

    <!-- Selected entries with per-entry provider toggles -->
    <div class="space-y-2.5">
      {#each entries as entry (entry.key)}
        {@const chosen = selectedAgentsByKey[entry.key] ?? []}
        <div class="surface-soft p-3.5 space-y-2.5">
          <div class="min-w-0">
            <div class="mono text-[14px] font-semibold truncate">{entry.label}</div>
            <div class="text-[12.5px] text-[var(--text-muted)]">{entry.kind} · {entry.scope}</div>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            {#each entry.agents as agId (agId)}
              {@const active = chosen.includes(agId)}
              <CheckboxPill
                checked={active}
                label={labelForAgent(agId)}
                onchange={() => toggleEntryAgent(entry.key, agId)}
              >
                {#snippet leading()}
                  <AgentIcon agent={agId} size={15} />
                {/snippet}
              </CheckboxPill>
            {/each}
          </div>
        </div>
      {/each}
    </div>

    <!-- Server-verified dry-run preview (preserved while revalidating to avoid flicker) -->
    {#if showSpinner && !preview}
      <div class="flex items-center gap-2 text-[14px] text-[var(--text-muted)] pt-1">
        <LoaderCircle size={16} strokeWidth={2} class="animate-spin" />
        <span>{t('del.previewLoading')}</span>
      </div>
    {:else if preview && preview.items.length > 0}
      <div class="space-y-2.5 pt-1 transition-opacity duration-150 {loadingPreview ? 'opacity-65' : 'opacity-100'}">
        {#if hasSharedConflict}
          <label class="surface-soft p-3.5 border-[var(--warn)] bg-[var(--warn-soft)] flex items-start gap-2.5 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={allowShared}
              class="mt-1 accent-[var(--accent)] w-4 h-4 shrink-0"
            />
            <div class="min-w-0 space-y-0.5 text-[13.5px]">
              <div class="font-semibold text-[var(--warn)] flex items-center gap-1.5">
                <AlertTriangle size={15} strokeWidth={2} class="shrink-0" />
                {t('del.allowShared')}
              </div>
              <div class="text-[var(--text-secondary)]">
                {t('del.sharedWarning', {
                  agents: [...new Set(
                    preview.items
                      .filter((i) => i.shared_with_unselected)
                      .flatMap((i) => i.affected_agents.map(labelForAgent))
                  )].join(', '),
                })}
              </div>
            </div>
          </label>
        {/if}

        <div use:reveal class="space-y-2">
          {#each preview.items as item (`${item.target_path ?? item.path}-${item.target_kind}`)}
            <div class="surface-soft p-3 space-y-1.5">
              <div class="flex items-center justify-between gap-2 min-w-0">
                <span class="mono text-[13px] font-medium break-all min-w-0">{item.target_path ?? item.path}</span>
                {#if item.status === 'blocked'}
                  <span class="pill pill-err shrink-0 !text-[12px]">{t('graph.protected')}</span>
                {:else if item.target_kind === 'symlink'}
                  <span class="pill pill-neutral shrink-0 !text-[12px]">
                    <Link2Off size={15} strokeWidth={1.9} />
                    symlink
                  </span>
                {:else}
                  <span class="pill pill-neutral shrink-0 !text-[12px]">
                    <FolderArchive size={15} strokeWidth={1.9} />
                    {item.target_kind === 'skill_dir' ? 'skill' : 'file'}
                  </span>
                {/if}
              </div>
              <div class="text-[12.5px] text-[var(--text-secondary)]">
                {#if item.status === 'blocked'}
                  <span class="text-[var(--err)]">{item.reason}</span>
                {:else if item.target_kind === 'symlink'}
                  {t('del.kindSymlink')}
                {:else if item.target_kind === 'skill_dir'}
                  {t('del.kindSkill')}
                {:else}
                  {t('del.kindFile')}
                {/if}
              </div>
              {#if item.central_managed && item.status !== 'blocked'}
                <div class="text-[12.5px] text-[var(--warn)] flex items-center gap-1.5">
                  <AlertTriangle size={15} strokeWidth={1.9} class="shrink-0" />
                  <span>{t('del.centralNote')}</span>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {:else if preview && preview.items.length === 0 && !loadingPreview}
      <div class="surface-soft p-4 text-center text-[14px] text-[var(--text-muted)]">
        {t('del.nothingReady')}
      </div>
    {/if}
  {/if}

  {#snippet footer()}
    {#if result}
      <button type="button" class="btn btn-primary !px-5" onclick={onClose}>
        {t('del.close')}
      </button>
    {:else}
      <button type="button" class="btn !px-4" onclick={onClose} disabled={executing}>
        {t('del.cancel')}
      </button>
      <button
        type="button"
        class="btn !px-5 border-0 cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed"
        style="background: var(--err); color: var(--err-text);"
        disabled={executing || loadingPreview || readyDeleteCount === 0}
        onclick={() => void executeDelete()}
      >
        {#if executing}
          <LoaderCircle size={16} strokeWidth={2} class="animate-spin" />
          {t('del.confirming')}
        {:else}
          <Trash2 size={16} strokeWidth={1.9} />
          {t('del.confirm', { n: readyDeleteCount })}
        {/if}
      </button>
    {/if}
  {/snippet}
</ActionSheet>
