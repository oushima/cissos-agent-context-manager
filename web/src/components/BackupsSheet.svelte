<script lang="ts">
  import {
    AlertTriangle,
    CheckCircle2,
    ChevronDown,
    ChevronRight,
    FileText,
    FolderArchive,
    LoaderCircle,
    RefreshCw,
    ShieldAlert,
    Trash2,
  } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import CheckboxPill from './CheckboxPill.svelte';
  import { formatBytes, getBackupFile, getBackups, postDeleteBackups } from '../lib/api';
  import { localeState, t } from '../lib/i18n.svelte';
  import type { BackupFileContent, BackupKind, BackupSet, BackupsReport, DeleteBackupsReport } from '../lib/types';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  let report = $state<BackupsReport | null>(null);
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let selectedIds = $state<string[]>([]);
  let expandedIds = $state<string[]>([]);
  let activePreviewKey = $state<string | null>(null);
  let previewData = $state<BackupFileContent | null>(null);
  let previewLoading = $state(false);
  let previewError = $state<string | null>(null);
  let confirmMode = $state<'selected' | 'all' | null>(null);
  let deleting = $state(false);
  let deleteResult = $state<DeleteBackupsReport | null>(null);

  const backups = $derived(report?.backups ?? []);
  const allSelected = $derived(backups.length > 0 && selectedIds.length === backups.length);
  const selectedSets = $derived(backups.filter((b) => selectedIds.includes(b.id)));
  const selectedBytes = $derived(selectedSets.reduce((sum, b) => sum + b.total_bytes, 0));

  function kindLabel(kind: BackupKind): string {
    if (kind === 'adopt') return t('bak.kind.adopt');
    if (kind === 'delete') return t('bak.kind.delete');
    return t('bak.kind.backup');
  }

  function formatDate(ms?: number | null): string {
    if (!ms) return '';
    try {
      return new Intl.DateTimeFormat(localeState.resolved, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
      }).format(new Date(ms));
    } catch {
      return '';
    }
  }

  function fileCountLabel(count: number): string {
    return count === 1 ? t('bak.fileCountOne') : t('bak.fileCount', { count });
  }

  async function refresh() {
    loading = true;
    loadError = null;
    try {
      const next = await getBackups();
      report = next;
      const validIds = new Set(next.backups.map((b) => b.id));
      selectedIds = selectedIds.filter((id) => validIds.has(id));
      expandedIds = expandedIds.filter((id) => validIds.has(id));
      if (activePreviewKey && !validIds.has(activePreviewKey.split('::')[0] ?? '')) {
        activePreviewKey = null;
        previewData = null;
      }
    } catch (e) {
      loadError = e instanceof Error ? e.message : t('bak.loadError');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (open) {
      confirmMode = null;
      deleteResult = null;
      previewError = null;
      activePreviewKey = null;
      previewData = null;
      selectedIds = [];
      expandedIds = [];
      void refresh();
    }
  });

  function toggleSelected(id: string) {
    confirmMode = null;
    deleteResult = null;
    selectedIds = selectedIds.includes(id)
      ? selectedIds.filter((x) => x !== id)
      : [...selectedIds, id];
  }

  function toggleExpand(id: string) {
    expandedIds = expandedIds.includes(id)
      ? expandedIds.filter((x) => x !== id)
      : [...expandedIds, id];
  }

  function selectAll() {
    confirmMode = null;
    selectedIds = backups.map((b) => b.id);
  }

  function clearSelection() {
    confirmMode = null;
    selectedIds = [];
  }

  async function toggleFilePreview(set: BackupSet, relPath: string, isSymlink: boolean) {
    if (isSymlink) return;
    const key = `${set.id}::${relPath}`;
    if (activePreviewKey === key) {
      activePreviewKey = null;
      previewData = null;
      previewError = null;
      return;
    }
    activePreviewKey = key;
    previewData = null;
    previewError = null;
    previewLoading = true;
    try {
      const data = await getBackupFile(set.id, relPath);
      if (activePreviewKey === key) {
        previewData = data;
      }
    } catch (e) {
      if (activePreviewKey === key) {
        previewError = e instanceof Error ? e.message : t('bak.previewError');
      }
    } finally {
      if (activePreviewKey === key) {
        previewLoading = false;
      }
    }
  }

  async function confirmDelete() {
    if (!confirmMode || deleting) return;
    const isAll = confirmMode === 'all';
    deleting = true;
    loadError = null;
    try {
      const res = await postDeleteBackups(isAll ? [] : [...selectedIds], isAll);
      deleteResult = res;
      confirmMode = null;
      selectedIds = [];
      activePreviewKey = null;
      previewData = null;
      await refresh();
    } catch (e) {
      loadError = e instanceof Error ? e.message : t('bak.loadError');
      confirmMode = null;
    } finally {
      deleting = false;
    }
  }
</script>

<ActionSheet
  {open}
  title={t('bak.title')}
  subtitle={t('bak.subtitle')}
  maxWidthClass="md:max-w-[44rem]"
  {onClose}
>
  {#snippet headerActions()}
    <button
      type="button"
      class="btn !min-w-0 !px-3.5 shrink-0"
      disabled={loading || deleting}
      onclick={() => void refresh()}
      aria-label={t('bak.refresh')}
      title={t('bak.refresh')}
    >
      <RefreshCw size={16} strokeWidth={1.9} class={loading ? 'animate-spin' : ''} />
      <span class="hidden sm:inline">{t('bak.refresh')}</span>
    </button>
  {/snippet}

  {#if loadError}
    <div class="surface-soft p-3.5 border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)] text-[14px] flex items-center gap-2.5">
      <ShieldAlert size={16} strokeWidth={2} class="shrink-0" />
      <span>{loadError}</span>
    </div>
  {/if}

  {#if deleteResult}
    <div class="surface-soft p-3.5 border-[var(--ok)] bg-[var(--ok-soft)] text-[var(--ok)] text-[14px] flex items-start gap-2.5">
      <CheckCircle2 size={17} strokeWidth={2} class="shrink-0 mt-0.5" />
      <span>
        {t('bak.deletedDone', {
          count: deleteResult.deleted_ids.length,
          files: deleteResult.deleted_files,
          size: formatBytes(deleteResult.freed_bytes),
        })}
      </span>
    </div>
  {/if}

  {#if report}
    <div class="surface-soft p-3.5 flex flex-wrap items-center justify-between gap-2.5">
      <div class="min-w-0 flex items-center gap-2.5">
        <FolderArchive size={18} strokeWidth={1.9} class="shrink-0 text-[var(--text-secondary)]" />
        <div class="min-w-0">
          <div class="text-[14px] font-semibold text-[var(--text-primary)]">
            {t('bak.summary', {
              backups: report.total_backups,
              files: report.total_files,
              size: formatBytes(report.total_bytes),
            })}
          </div>
          <div class="mono text-[12px] text-[var(--text-muted)] truncate mt-0.5" title={report.backups_dir}>
            {report.backups_dir}
          </div>
        </div>
      </div>

      {#if backups.length > 0}
        <div class="w-full sm:w-auto flex items-center gap-2 shrink-0">
          {#if allSelected}
            <button type="button" class="btn w-full sm:w-auto justify-center !min-w-0 !px-3.5 text-[13px]" onclick={clearSelection}>
              {t('bak.clearSelection')}
            </button>
          {:else}
            <button type="button" class="btn w-full sm:w-auto justify-center !min-w-0 !px-3.5 text-[13px]" onclick={selectAll}>
              {t('bak.selectAll')}
            </button>
          {/if}
        </div>
      {/if}
    </div>
  {/if}

  {#if confirmMode}
    <div class="surface-soft p-4 border-[var(--err)] bg-[var(--err-soft)] space-y-2.5">
      <div class="flex items-start gap-2.5 text-[var(--err)]">
        <AlertTriangle size={18} strokeWidth={2} class="shrink-0 mt-0.5" />
        <div class="space-y-1 min-w-0">
          <div class="text-[14px] font-semibold">
            {confirmMode === 'all'
              ? t('bak.confirmAll', {
                  count: report?.total_backups ?? 0,
                  size: formatBytes(report?.total_bytes ?? 0),
                })
              : t('bak.confirmSelected', {
                  count: selectedIds.length,
                  size: formatBytes(selectedBytes),
                })}
          </div>
          <p class="text-[13px] text-[var(--text-secondary)] m-0 leading-relaxed">
            {t('bak.confirmHint')}
          </p>
        </div>
      </div>
      <div class="flex items-center justify-end gap-2">
        <button
          type="button"
          class="btn !min-w-0 !px-4"
          disabled={deleting}
          onclick={() => (confirmMode = null)}
        >
          {t('bak.cancel')}
        </button>
        <button
          type="button"
          class="btn !min-w-0 !px-4 !bg-[var(--err)] !text-white !border-transparent hover:opacity-90"
          disabled={deleting}
          onclick={() => void confirmDelete()}
        >
          {#if deleting}
            <LoaderCircle size={16} strokeWidth={2} class="animate-spin" />
            {t('bak.deleting')}
          {:else}
            <Trash2 size={16} strokeWidth={1.9} />
            {t('bak.confirmBtn')}
          {/if}
        </button>
      </div>
    </div>
  {/if}

  {#if loading && !report}
    <div class="surface-soft p-6 flex items-center justify-center gap-2.5 text-[14px] text-[var(--text-muted)]">
      <LoaderCircle size={17} strokeWidth={2} class="animate-spin" />
      <span>{t('bak.previewLoading')}</span>
    </div>
  {:else if backups.length === 0}
    <div class="surface-soft p-6 text-center space-y-1.5">
      <FolderArchive size={22} strokeWidth={1.8} class="mx-auto text-[var(--text-muted)]" />
      <div class="text-[15px] font-semibold text-[var(--text-primary)]">{t('bak.emptyTitle')}</div>
      <p class="text-[13.5px] text-[var(--text-secondary)] m-0 max-w-md mx-auto leading-relaxed">
        {t('bak.emptyBody')}
      </p>
    </div>
  {:else}
    <div class="space-y-2.5">
      {#each backups as set (set.id)}
        {@const checked = selectedIds.includes(set.id)}
        {@const expanded = expandedIds.includes(set.id)}
        <div class="surface-soft overflow-hidden">
          <div class="p-3.5 flex flex-col sm:flex-row sm:flex-wrap sm:items-center sm:justify-between gap-2">
            <div class="flex items-center gap-2 min-w-0 sm:flex-1">
              <div class="min-w-0 flex-1 flex items-center gap-2">
                <CheckboxPill
                  {checked}
                  label={set.id}
                  onchange={() => toggleSelected(set.id)}
                />
                <span class="pill shrink-0 {set.kind === 'delete' ? 'pill-warn' : set.kind === 'adopt' ? 'pill-info' : 'pill-neutral'}">
                  {kindLabel(set.kind)}
                </span>
              </div>
              <button
                type="button"
                class="btn sm:hidden !h-9 !w-9 !p-0 !min-w-0 shrink-0"
                onclick={() => toggleExpand(set.id)}
                aria-expanded={expanded}
                aria-label={set.id}
              >
                {#if expanded}
                  <ChevronDown size={16} strokeWidth={2} />
                {:else}
                  <ChevronRight size={16} strokeWidth={2} />
                {/if}
              </button>
            </div>

            <div class="flex items-center justify-between sm:justify-end gap-2 shrink-0 pl-1 sm:pl-0">
              <div class="text-left sm:text-right text-[12.5px] text-[var(--text-muted)]">
                <div>{fileCountLabel(set.file_count)} · {formatBytes(set.total_bytes)}</div>
                {#if set.created_ms}
                  <div class="text-[11.5px]">{formatDate(set.created_ms)}</div>
                {/if}
              </div>
              <button
                type="button"
                class="hidden sm:inline-flex btn !h-9 !w-9 !p-0 !min-w-0 shrink-0"
                onclick={() => toggleExpand(set.id)}
                aria-expanded={expanded}
                aria-label={set.id}
              >
                {#if expanded}
                  <ChevronDown size={16} strokeWidth={2} />
                {:else}
                  <ChevronRight size={16} strokeWidth={2} />
                {/if}
              </button>
            </div>
          </div>

          {#if expanded}
            <div class="border-t border-[var(--border)] divide-y divide-[var(--border)]">
              {#each set.files as file (file.relative_path)}
                {@const previewKey = `${set.id}::${file.relative_path}`}
                {@const isActive = activePreviewKey === previewKey}
                <div class="px-3.5 py-2.5 space-y-2">
                  <button
                    type="button"
                    class="w-full flex items-center justify-between gap-2 text-left bg-transparent border-0 p-0 cursor-pointer disabled:cursor-default text-[var(--text-primary)]"
                    disabled={file.is_symlink}
                    onclick={() => void toggleFilePreview(set, file.relative_path, file.is_symlink)}
                  >
                    <span class="flex items-center gap-2 min-w-0">
                      <FileText size={15} strokeWidth={1.9} class="shrink-0 text-[var(--text-muted)]" />
                      <span class="mono text-[13px] truncate">{file.relative_path}</span>
                    </span>
                    <span class="flex items-center gap-2 shrink-0 text-[12px] text-[var(--text-muted)]">
                      {#if file.is_symlink}
                        <span class="pill pill-neutral">{t('bak.symlink')}</span>
                      {:else}
                        <span>{formatBytes(file.bytes)}</span>
                        {#if isActive}
                          <span class="font-medium text-[var(--text-primary)]">{t('bak.hidePreview')}</span>
                        {/if}
                      {/if}
                    </span>
                  </button>

                  {#if isActive}
                    {#if previewLoading}
                      <div class="text-[12.5px] text-[var(--text-muted)] flex items-center gap-2 py-1">
                        <LoaderCircle size={15} strokeWidth={2} class="animate-spin" />
                        <span>{t('bak.previewLoading')}</span>
                      </div>
                    {:else if previewError}
                      <div class="text-[12.5px] text-[var(--err)] py-1">{previewError}</div>
                    {:else if previewData}
                      <pre class="mono text-[12px] leading-relaxed p-3 m-0 rounded-[12px] border border-[var(--border)] bg-[var(--bg-canvas)] text-[var(--text-primary)] overflow-x-auto max-h-64 whitespace-pre-wrap break-words">{previewData.content}</pre>
                    {/if}
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#snippet footer()}
    <button
      type="button"
      class="btn !min-w-0 !px-4"
      disabled={selectedIds.length === 0 || deleting || confirmMode !== null}
      onclick={() => {
        deleteResult = null;
        confirmMode = 'selected';
      }}
    >
      <Trash2 size={16} strokeWidth={1.9} />
      {t('bak.deleteSelected', { count: selectedIds.length })}
    </button>
    <button
      type="button"
      class="btn !min-w-0 !px-4 !text-[var(--err)]"
      disabled={backups.length === 0 || deleting || confirmMode !== null}
      onclick={() => {
        deleteResult = null;
        confirmMode = 'all';
      }}
    >
      <Trash2 size={16} strokeWidth={1.9} />
      {t('bak.deleteAll')}
    </button>
  {/snippet}
</ActionSheet>
