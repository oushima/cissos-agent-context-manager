<script lang="ts">
  import { Check, Eye, History, Pencil, RotateCcw, Save } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import MorphTabs from './MorphTabs.svelte';
  import {
    fileName,
    formatBytes,
    getContextFile,
    getContextHistory,
    getContextSnapshot,
    postRestoreSnapshot,
    previewMarkdown,
    putContextFile,
  } from '../lib/api';
  import type { HistorySnapshot } from '../lib/types';

  interface Props {
    open: boolean;
    project: string;
    path: string | null;
    title?: string;
    onClose: () => void;
    onSaved?: () => void;
  }

  let { open, project, path, title, onClose, onSaved }: Props = $props();
  let tab = $state<'read' | 'edit' | 'history'>('read');
  let loading = $state(false);
  let saving = $state(false);
  let restoring = $state(false);
  let writable = $state(true);
  let originalContent = $state('');
  let draft = $state('');
  let previewHtml = $state('');
  let snapshots = $state<HistorySnapshot[]>([]);
  let selectedSnapId = $state<string | null>(null);
  let selectedSnapHtml = $state('');
  let notice = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  const dirty = $derived(draft !== originalContent);
  const tabOptions = $derived([
    { id: 'read', label: 'Read' },
    { id: 'edit', label: 'Edit' },
    { id: 'history', label: snapshots.length > 0 ? `History (${snapshots.length})` : 'History' },
  ]);

  function relativeTime(ms: number): string {
    const diffSec = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (diffSec < 60) return 'Just now';
    if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
    if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
    const days = Math.floor(diffSec / 86400);
    if (days === 1) return 'Yesterday';
    if (days < 7) return `${days}d ago`;
    return new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  }

  async function loadAll(targetPath: string) {
    loading = true;
    notice = null;
    selectedSnapId = null;
    selectedSnapHtml = '';
    try {
      const [fileRes, histRes] = await Promise.all([
        getContextFile(project, targetPath),
        getContextHistory(project, targetPath),
      ]);
      originalContent = fileRes.content;
      draft = fileRes.content;
      previewHtml = fileRes.html;
      writable = fileRes.writable;
      snapshots = histRes.snapshots;
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Could not open file.' };
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (open && project && path) {
      tab = 'read';
      void loadAll(path);
    }
  });

  async function switchTab(next: string) {
    tab = next as 'read' | 'edit' | 'history';
    if (next === 'read' && dirty) {
      try {
        const res = await previewMarkdown(draft);
        previewHtml = res.html;
      } catch {
        // Keep last preview.
      }
    }
    if (next === 'history' && path) {
      try {
        const hist = await getContextHistory(project, path);
        snapshots = hist.snapshots;
      } catch {
        // Keep previous snapshot list.
      }
    }
  }

  async function saveChanges() {
    if (!path || !writable) return;
    saving = true;
    notice = null;
    try {
      const res = await putContextFile(project, path, draft);
      originalContent = draft;
      previewHtml = res.html;
      const hist = await getContextHistory(project, path);
      snapshots = hist.snapshots;
      notice = { kind: 'ok', text: 'Saved. Previous version stored in 30-day Time Machine history.' };
      onSaved?.();
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Save failed.' };
    } finally {
      saving = false;
    }
  }

  async function inspectSnapshot(snap: HistorySnapshot) {
    if (!path) return;
    selectedSnapId = snap.id;
    try {
      const res = await getContextSnapshot(project, path, snap.id);
      selectedSnapHtml = res.html;
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Could not load snapshot.' };
    }
  }

  async function restoreSelected() {
    if (!path || !selectedSnapId || !writable) return;
    restoring = true;
    notice = null;
    try {
      const res = await postRestoreSnapshot(project, path, selectedSnapId);
      originalContent = res.content;
      draft = res.content;
      previewHtml = res.html;
      const hist = await getContextHistory(project, path);
      snapshots = hist.snapshots;
      selectedSnapId = null;
      tab = 'read';
      notice = { kind: 'ok', text: 'Restored! Previous version was also saved so you can undo.' };
      onSaved?.();
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Restore failed.' };
    } finally {
      restoring = false;
    }
  }
</script>

<ActionSheet
  {open}
  title={title || (path ? fileName(path) : 'Context File')}
  subtitle={path ?? ''}
  maxWidthClass="md:max-w-[52rem]"
  {onClose}
>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <MorphTabs
      options={tabOptions}
      value={tab}
      onchange={(id) => void switchTab(id)}
      variant="surface"
      ariaLabel="File view mode"
    />
    <div class="flex items-center gap-2">
      {#if !writable}
        <span class="pill pill-warn">Read-only</span>
      {/if}
      {#if dirty}
        <span class="pill pill-accent">Unsaved changes</span>
      {/if}
    </div>
  </div>

  {#if notice}
    <div
      class="surface-soft px-4 py-2.5 text-[14px] font-medium flex items-center gap-2 {notice.kind === 'ok'
        ? 'text-[var(--ok)] border-[var(--accent)]'
        : 'text-[var(--err)] border-[var(--err)]'}"
    >
      {#if notice.kind === 'ok'}
        <Check size={16} />
      {/if}
      <span>{notice.text}</span>
    </div>
  {/if}

  {#if loading}
    <div class="surface-soft p-8 text-center text-[15px] text-[var(--text-muted)]">
      Loading file
    </div>
  {:else if tab === 'read'}
    <div class="surface-soft p-5 md-preview max-h-[54vh] overflow-y-auto">
      {#if previewHtml}
        <!-- Sanitized server-side via pulldown-cmark + ammonia::clean -->
        {@html previewHtml}
      {:else}
        <p class="text-[15px] text-[var(--text-muted)] m-0">This file is empty.</p>
      {/if}
    </div>
  {:else if tab === 'edit'}
    <textarea
      class="w-full p-4 mono text-[16px] md:text-[14px] leading-relaxed min-h-[46vh] max-h-[56vh] resize-y"
      bind:value={draft}
      readonly={!writable}
      aria-label="Edit markdown content"
      placeholder="Write rule or skill markdown"
    ></textarea>
  {:else}
    <!-- 30-day Time Machine history -->
    <div class="space-y-3">
      <div class="text-[14px] text-[var(--text-secondary)] flex items-center gap-2">
        <History size={16} class="shrink-0" />
        <span>Automatic local snapshots are kept for 30 days whenever you save or restore an edit.</span>
      </div>

      {#if snapshots.length === 0}
        <div class="surface-soft p-6 text-center text-[15px] text-[var(--text-muted)]">
          No previous versions yet. Edit and save this file to create your first snapshot.
        </div>
      {:else}
        <div class="grid gap-3 md:grid-cols-[240px_1fr]">
          <div class="space-y-1.5 max-h-[46vh] overflow-y-auto pr-0.5">
            {#each snapshots as snap (snap.id)}
              {@const active = selectedSnapId === snap.id}
              <button
                type="button"
                class="w-full text-left p-3 rounded-[var(--r-inner)] border transition-colors cursor-pointer {active
                  ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
                  : 'bg-[var(--bg-subtle)] border-[var(--border)] hover:bg-[var(--bg-card-tint)]'}"
                onclick={() => void inspectSnapshot(snap)}
              >
                <div class="text-[14px] font-semibold">{relativeTime(snap.timestamp_ms)}</div>
                <div class="text-[13px] text-[var(--text-muted)] num">{formatBytes(snap.bytes)}</div>
                <div class="text-[13px] text-[var(--text-secondary)] truncate mt-1">{snap.preview}</div>
              </button>
            {/each}
          </div>

          <div class="surface-soft p-4 max-h-[46vh] overflow-y-auto md-preview">
            {#if selectedSnapId && selectedSnapHtml}
              {@html selectedSnapHtml}
            {:else}
              <p class="text-[15px] text-[var(--text-muted)] m-0">
                Select a snapshot to preview it before restoring.
              </p>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    {#if tab === 'history' && selectedSnapId && writable}
      <button type="button" class="btn btn-primary" disabled={restoring} onclick={() => void restoreSelected()}>
        <RotateCcw size={16} />
        {restoring ? 'Restoring' : 'Restore This Version'}
      </button>
    {:else if tab === 'edit' && writable}
      <button type="button" class="btn" disabled={!dirty} onclick={() => (draft = originalContent)}>
        Discard
      </button>
      <button type="button" class="btn btn-primary" disabled={saving || !dirty} onclick={() => void saveChanges()}>
        <Save size={16} />
        {saving ? 'Saving' : 'Save Changes'}
      </button>
    {:else if tab === 'read' && writable}
      <button type="button" class="btn" onclick={() => void switchTab('history')}>
        <History size={16} />
        History
      </button>
      <button type="button" class="btn btn-primary" onclick={() => void switchTab('edit')}>
        <Pencil size={16} />
        Edit File
      </button>
    {:else}
      <button type="button" class="btn" onclick={() => void switchTab('read')}>
        <Eye size={16} />
        Read
      </button>
    {/if}
  {/snippet}
</ActionSheet>
