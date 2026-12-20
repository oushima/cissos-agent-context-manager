<script lang="ts">
  import { animate } from 'motion';
  import { Check, Eye, FileText, History, Pencil, RefreshCw, RotateCcw, Save, X } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import MorphTabs from './MorphTabs.svelte';
  import {
    fileName,
    formatBytes,
    getContextFile,
    getContextHistory,
    getContextSnapshot,
    postRestoreSnapshot,
    prefersReducedMotion,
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
  let rendered = $state(false);
  let closing = false;
  let backdropEl = $state<HTMLElement | null>(null);
  let panelEl = $state<HTMLElement | null>(null);

  let tab = $state<'read' | 'edit' | 'history'>('read');
  let loading = $state(false);
  let loadError = $state<string | null>(null);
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
    { id: 'read', label: 'Read', icon: Eye },
    { id: 'edit', label: 'Edit', icon: Pencil },
    { id: 'history', label: snapshots.length > 0 ? `History (${snapshots.length})` : 'History', icon: History },
  ]);

  function friendlyError(err: unknown, fallback: string): string {
    const raw = err instanceof Error ? err.message : fallback;
    if (/failed to fetch|networkerror|load failed/i.test(raw)) {
      return 'Could not reach the Cissos server. Refresh if it restarted, then try again.';
    }
    return raw;
  }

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

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  async function runEnter() {
    closing = false;
    rendered = true;
    await tick();
    if (prefersReducedMotion()) return;
    const mobile = window.innerWidth < 768;
    if (backdropEl) {
      animate(backdropEl, { opacity: [0, 1] }, { duration: 0.2, ease: 'easeOut' });
    }
    if (panelEl) {
      animate(
        panelEl,
        mobile
          ? { opacity: [0.7, 1], transform: ['translateY(100%)', 'translateY(0%)'] }
          : { opacity: [0.85, 1], transform: ['translateX(100%)', 'translateX(0%)'] },
        { type: 'spring', stiffness: 360, damping: 38, mass: 1 }
      );
    }
  }

  async function runExit() {
    if (!rendered || closing) return;
    if (prefersReducedMotion() || (!panelEl && !backdropEl)) {
      rendered = false;
      return;
    }
    closing = true;
    const mobile = window.innerWidth < 768;
    const jobs: Promise<unknown>[] = [];
    if (backdropEl) {
      jobs.push(
        animate(backdropEl, { opacity: [1, 0] }, { duration: 0.18, ease: 'easeOut' }).finished.catch(() => {})
      );
    }
    if (panelEl) {
      jobs.push(
        animate(
          panelEl,
          mobile
            ? { opacity: [1, 0.5], transform: ['translateY(0%)', 'translateY(100%)'] }
            : { opacity: [1, 0.7], transform: ['translateX(0%)', 'translateX(100%)'] },
          { type: 'spring', visualDuration: 0.2, bounce: 0 }
        ).finished.catch(() => {})
      );
    }
    await Promise.all(jobs);
    if (closing) {
      rendered = false;
      closing = false;
    }
  }

  async function loadAll(targetPath: string) {
    loading = true;
    loadError = null;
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
      loadError = friendlyError(e, 'Could not open file.');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (open) {
      void runEnter();
      if (project && path) {
        tab = 'read';
        void loadAll(path);
      }
    } else if (rendered) {
      void runExit();
    }
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (open && e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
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
      notice = { kind: 'err', text: friendlyError(e, 'Save failed.') };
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
      notice = { kind: 'err', text: friendlyError(e, 'Could not load snapshot.') };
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
      notice = { kind: 'err', text: friendlyError(e, 'Restore failed.') };
    } finally {
      restoring = false;
    }
  }
</script>

{#if rendered}
  <!-- Desktop & tablet: right slide-in A4 document drawer; Mobile: full-height native bottom sheet -->
  <div
    use:portal
    bind:this={backdropEl}
    class="fixed inset-0 z-[100] flex items-end md:items-stretch md:justify-end"
    style="background: rgba(10, 10, 11, 0.48); backdrop-filter: blur(6px); -webkit-backdrop-filter: blur(6px);"
    role="dialog"
    aria-modal="true"
    aria-label={title || (path ? fileName(path) : 'Document')}
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <aside
      bind:this={panelEl}
      class="a4-drawer-panel relative w-full h-[94vh] md:h-full md:w-[min(92vw,900px)] flex flex-col overflow-hidden"
      style="padding-bottom: env(safe-area-inset-bottom, 0px);"
    >
      <div class="md:hidden sheet-handle absolute top-1.5 left-1/2 -translate-x-1/2 !m-0 pointer-events-none" aria-hidden="true"></div>

      <!-- Top drawer header (uniform 16px concentric padding around 42px Close pill) -->
      <header class="p-[var(--sheet-pad)] border-b border-[var(--border)] flex items-start justify-between gap-3 shrink-0 bg-[var(--bg-surface)]">
        <div class="flex items-start gap-3 min-w-0">
          <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-subtle)] flex items-center justify-center shrink-0">
            <FileText size={22} strokeWidth={1.9} class="opacity-80" />
          </span>
          <div class="min-w-0">
            <h3 class="text-[19px] font-bold tracking-tight m-0 leading-tight truncate">
              {title || (path ? fileName(path) : 'Context File')}
            </h3>
            {#if path}
              <p class="mono text-[13px] text-[var(--text-muted)] m-0 mt-0.5 truncate">{path}</p>
            {/if}
          </div>
        </div>
        <button type="button" class="btn !min-w-0 !px-4 shrink-0" onclick={onClose}>
          <X size={17} strokeWidth={2} />
          Close
        </button>
      </header>

      <!-- Mode bar -->
      <div class="px-[var(--sheet-pad)] py-3 border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-3 shrink-0">
        <MorphTabs
          options={tabOptions}
          value={tab}
          onchange={(id) => void switchTab(id)}
          variant="surface"
          ariaLabel="Document mode"
        />
        <div class="flex items-center gap-2">
          <span class="pill pill-neutral hidden sm:inline-flex">A4 Paper</span>
          {#if !writable}
            <span class="pill pill-warn">Read-only</span>
          {/if}
          {#if dirty}
            <span class="pill pill-accent">Unsaved changes</span>
          {/if}
        </div>
      </div>

      <!-- Scrollable A4 desk surface -->
      <div class="a4-desk flex-1 overflow-y-auto p-4 sm:p-6 md:p-8 flex flex-col items-center gap-4">
        {#if notice}
          <div
            class="w-full max-w-[794px] surface-soft px-4 py-2.5 text-[14px] font-medium flex items-center gap-2 bg-[var(--bg-surface)] {notice.kind === 'ok'
              ? 'text-[var(--ok)] border-[var(--accent)]'
              : 'text-[var(--err)] border-[var(--err)]'}"
          >
            {#if notice.kind === 'ok'}
              <Check size={17} strokeWidth={2.2} />
            {/if}
            <span>{notice.text}</span>
          </div>
        {/if}

        {#if loading}
          <div class="a4-paper px-6 py-10 sm:px-14 sm:py-12 flex items-center justify-center text-[15px] text-[var(--text-muted)]">
            Opening document
          </div>
        {:else if loadError}
          <div class="a4-paper px-6 py-12 sm:px-14 sm:py-16 flex flex-col items-center justify-center text-center gap-4">
            <div class="w-12 h-12 rounded-full flex items-center justify-center bg-[var(--err-soft)] text-[var(--err)]">
              <X size={26} strokeWidth={2.1} />
            </div>
            <div class="space-y-1 max-w-md">
              <div class="text-[17px] font-bold">Could not load this file</div>
              <p class="text-[15px] text-[var(--text-secondary)] m-0 leading-relaxed">{loadError}</p>
            </div>
            {#if path}
              <button type="button" class="btn btn-primary" onclick={() => path && void loadAll(path)}>
                <RefreshCw size={17} strokeWidth={1.9} />
                Retry
              </button>
            {/if}
          </div>
        {:else if tab === 'read'}
          <article class="a4-paper px-6 py-8 sm:px-14 sm:py-12 a4-prose">
            {#if previewHtml}
              <!-- Sanitized server-side via pulldown-cmark + ammonia::clean -->
              {@html previewHtml}
            {:else}
              <p class="text-[15px] text-[var(--text-muted)] m-0">This document is empty.</p>
            {/if}
          </article>
        {:else if tab === 'edit'}
          <div class="a4-paper flex flex-col overflow-hidden">
            <textarea
              class="flex-1 w-full min-h-[720px] px-6 py-8 sm:px-14 sm:py-12 mono text-[16px] md:text-[14px] leading-[1.7] !border-0 !rounded-none !shadow-none !bg-transparent resize-none"
              bind:value={draft}
              readonly={!writable}
              aria-label="Edit markdown content"
              placeholder="Write rule or skill markdown"
            ></textarea>
          </div>
        {:else}
          <!-- 30-day Time Machine history rendered on A4 paper -->
          <div class="w-full max-w-[920px] space-y-3">
            <div class="text-[14px] text-[var(--text-secondary)] flex items-center gap-2">
              <History size={17} strokeWidth={1.9} class="shrink-0" />
              <span>Automatic local snapshots are kept for 30 days whenever you save or restore an edit.</span>
            </div>

            {#if snapshots.length === 0}
              <div class="a4-paper mx-auto px-6 py-14 sm:px-14 text-center text-[15px] text-[var(--text-muted)]">
                No previous versions yet. Edit and save this document to create your first snapshot.
              </div>
            {:else}
              <div class="grid gap-4 lg:grid-cols-[240px_1fr] items-start">
                <div class="space-y-1.5 max-h-[68vh] overflow-y-auto pr-0.5">
                  {#each snapshots as snap (snap.id)}
                    {@const active = selectedSnapId === snap.id}
                    <button
                      type="button"
                      class="w-full text-left p-3 rounded-[14px] border transition-colors cursor-pointer {active
                        ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
                        : 'bg-[var(--bg-surface)] border-[var(--border)] hover:bg-[var(--bg-card-tint)]'}"
                      onclick={() => void inspectSnapshot(snap)}
                    >
                      <div class="text-[14px] font-semibold">{relativeTime(snap.timestamp_ms)}</div>
                      <div class="text-[13px] text-[var(--text-muted)] num">{formatBytes(snap.bytes)}</div>
                      <div class="text-[13px] text-[var(--text-secondary)] truncate mt-1">{snap.preview}</div>
                    </button>
                  {/each}
                </div>

                <article class="a4-paper px-6 py-8 sm:px-10 sm:py-10 a4-prose">
                  {#if selectedSnapId && selectedSnapHtml}
                    {@html selectedSnapHtml}
                  {:else}
                    <p class="text-[15px] text-[var(--text-muted)] m-0">
                      Select a snapshot to preview it on A4 paper before restoring.
                    </p>
                  {/if}
                </article>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Footer -->
      {#if !loading && !loadError}
        <footer class="p-[var(--sheet-pad)] border-t border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-end gap-2 shrink-0">
          {#if tab === 'history' && selectedSnapId && writable}
            <button type="button" class="btn btn-primary" disabled={restoring} onclick={() => void restoreSelected()}>
              <RotateCcw size={17} strokeWidth={1.9} />
              {restoring ? 'Restoring' : 'Restore This Version'}
            </button>
          {:else if tab === 'edit' && writable}
            <button type="button" class="btn" disabled={!dirty} onclick={() => (draft = originalContent)}>
              Discard
            </button>
            <button type="button" class="btn btn-primary" disabled={saving || !dirty} onclick={() => void saveChanges()}>
              <Save size={17} strokeWidth={1.9} />
              {saving ? 'Saving' : 'Save Changes'}
            </button>
          {:else if tab === 'read' && writable}
            <button type="button" class="btn" onclick={() => void switchTab('history')}>
              <History size={17} strokeWidth={1.9} />
              History
            </button>
            <button type="button" class="btn btn-primary" onclick={() => void switchTab('edit')}>
              <Pencil size={17} strokeWidth={1.9} />
              Edit File
            </button>
          {:else}
            <button type="button" class="btn" onclick={() => void switchTab('read')}>
              <Eye size={17} strokeWidth={1.9} />
              Read
            </button>
          {/if}
        </footer>
      {/if}
    </aside>
  </div>
{/if}
