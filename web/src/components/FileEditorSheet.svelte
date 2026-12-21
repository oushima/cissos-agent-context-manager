<script lang="ts">
  import { animate } from 'motion';
  import {
    AlertCircle,
    Check,
    Eye,
    FileText,
    History,
    LoaderCircle,
    RefreshCw,
    RotateCcw,
    Undo2,
    X,
  } from '@lucide/svelte';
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
  let textareaEl = $state<HTMLTextAreaElement | null>(null);

  let tab = $state<'document' | 'history'>('document');
  let editing = $state(false);
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let saveState = $state<'saved' | 'saving' | 'pending' | 'error'>('saved');
  let saveError = $state<string | null>(null);
  let restoring = $state(false);
  let writable = $state(true);
  let savedContent = $state('');
  let draft = $state('');
  let undoStack = $state<string[]>([]);
  let previewHtml = $state('');
  let snapshots = $state<HistorySnapshot[]>([]);
  let selectedSnapId = $state<string | null>(null);
  let selectedSnapHtml = $state('');
  let notice = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let saveSeq = 0;

  const canUndo = $derived(writable && (draft !== savedContent || undoStack.length > 0));
  const tabOptions = $derived([
    { id: 'document', label: 'Document', icon: FileText },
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

  function autoResize() {
    if (!textareaEl) return;
    textareaEl.style.height = 'auto';
    textareaEl.style.height = `${Math.max(760, textareaEl.scrollHeight)}px`;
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
    saveError = null;
    saveState = 'saved';
    editing = false;
    selectedSnapId = null;
    selectedSnapHtml = '';
    undoStack = [];
    try {
      const [fileRes, histRes] = await Promise.all([
        getContextFile(project, targetPath),
        getContextHistory(project, targetPath),
      ]);
      savedContent = fileRes.content;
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
        tab = 'document';
        void loadAll(path);
      }
    } else if (rendered) {
      void runExit();
    }
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!open) return;
      if (e.key === 'Escape') {
        if (editing) {
          void exitDirectEdit();
        } else {
          void requestClose();
        }
      }
    };
    document.addEventListener('keydown', onKey);
    return () => {
      if (saveTimer) clearTimeout(saveTimer);
      document.removeEventListener('keydown', onKey);
    };
  });

  async function persistNow(contentToSave: string, pushUndo = true) {
    if (!path || !writable) return;
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (contentToSave === savedContent) {
      saveState = 'saved';
      saveError = null;
      return;
    }
    const previous = savedContent;
    const mySeq = ++saveSeq;
    saveState = 'saving';
    saveError = null;
    try {
      const res = await putContextFile(project, path, contentToSave);
      if (mySeq !== saveSeq) return;
      if (pushUndo && previous !== contentToSave) {
        undoStack = [...undoStack.slice(-19), previous];
      }
      savedContent = contentToSave;
      previewHtml = res.html;
      saveState = 'saved';
      onSaved?.();
      try {
        const hist = await getContextHistory(project, path);
        snapshots = hist.snapshots;
      } catch {
        // Keep current snapshot count.
      }
    } catch (e) {
      if (mySeq !== saveSeq) return;
      saveState = 'error';
      saveError = friendlyError(e, 'Auto-save failed.');
    }
  }

  function scheduleAutoSave(nextContent: string) {
    draft = nextContent;
    autoResize();
    if (!writable || !path) return;
    if (nextContent === savedContent) {
      if (saveTimer) {
        clearTimeout(saveTimer);
        saveTimer = null;
      }
      saveState = 'saved';
      return;
    }
    saveState = 'pending';
    saveError = null;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      void persistNow(draft, true);
    }, 650);
  }

  async function enterDirectEdit() {
    if (!writable || editing || loading || loadError) return;
    const sel = window.getSelection();
    if (sel && sel.toString().length > 0) return;
    editing = true;
    await tick();
    autoResize();
    textareaEl?.focus();
  }

  async function exitDirectEdit() {
    if (!editing) return;
    editing = false;
    if (draft !== savedContent) {
      await persistNow(draft, true);
    } else {
      try {
        const res = await previewMarkdown(draft);
        previewHtml = res.html;
      } catch {
        // Keep existing preview.
      }
    }
  }

  async function undoLastChange() {
    if (!path || !writable) return;
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    // If there are unsaved keystrokes, revert back to the last saved version first.
    if (draft !== savedContent) {
      draft = savedContent;
      saveState = 'saved';
      saveError = null;
      await tick();
      autoResize();
      try {
        const res = await previewMarkdown(savedContent);
        previewHtml = res.html;
      } catch {
        // Keep previous preview.
      }
      notice = { kind: 'ok', text: 'Reverted unsaved changes.' };
      return;
    }
    // Otherwise pop the most recent auto-saved revision and save it back automatically.
    const previous = undoStack[undoStack.length - 1];
    if (previous === undefined) return;
    undoStack = undoStack.slice(0, -1);
    draft = previous;
    await tick();
    autoResize();
    await persistNow(previous, false);
    notice = { kind: 'ok', text: 'Undid last change and saved automatically.' };
  }

  async function requestClose() {
    if (saveTimer || draft !== savedContent) {
      await persistNow(draft, true);
    }
    onClose();
  }

  async function switchTab(next: string) {
    if (next === tab) return;
    if (editing || draft !== savedContent) {
      editing = false;
      await persistNow(draft, true);
    }
    tab = next as 'document' | 'history';
    if (next === 'history' && path) {
      try {
        const hist = await getContextHistory(project, path);
        snapshots = hist.snapshots;
      } catch {
        // Keep previous snapshot list.
      }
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
      const prev = savedContent;
      const res = await postRestoreSnapshot(project, path, selectedSnapId);
      undoStack = [...undoStack.slice(-19), prev];
      savedContent = res.content;
      draft = res.content;
      previewHtml = res.html;
      saveState = 'saved';
      const hist = await getContextHistory(project, path);
      snapshots = hist.snapshots;
      selectedSnapId = null;
      tab = 'document';
      notice = { kind: 'ok', text: 'Restored and saved automatically. You can still Undo.' };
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
      if (e.target === e.currentTarget) void requestClose();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') void requestClose();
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
        <div class="flex items-start gap-3 min-w-0 flex-1">
          <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-subtle)] flex items-center justify-center shrink-0">
            <FileText size={22} strokeWidth={1.9} class="opacity-80" />
          </span>
          <div class="min-w-0 flex-1">
            <h3 class="text-[19px] font-bold tracking-tight m-0 leading-tight truncate">
              {title || (path ? fileName(path) : 'Context File')}
            </h3>
            {#if path}
              <p class="mono text-[13px] text-[var(--text-muted)] m-0 mt-0.5 truncate">{path}</p>
            {/if}
          </div>
        </div>
        <button type="button" class="btn !min-w-0 !px-4 shrink-0" onclick={() => void requestClose()}>
          <X size={17} strokeWidth={2} />
          Close
        </button>
      </header>

      <!-- Document / History bar + live Auto-save status + Undo -->
      <div class="px-[var(--sheet-pad)] py-3 border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div class="flex flex-wrap items-center gap-2.5">
          <MorphTabs
            options={tabOptions}
            value={tab}
            onchange={(id) => void switchTab(id)}
            variant="surface"
            ariaLabel="Document view"
          />
          {#if tab === 'document' && editing}
            <button type="button" class="btn btn-sm !min-w-0 !px-3.5" onclick={() => void exitDirectEdit()}>
              <Eye size={16} strokeWidth={1.9} />
              Done
            </button>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2">
          {#if !writable}
            <span class="pill pill-warn">Read-only</span>
          {:else if saveState === 'saving' || saveState === 'pending'}
            <span class="pill pill-accent" title="Changes are saved automatically to disk with a 30-day Time Machine snapshot">
              <LoaderCircle size={15} strokeWidth={2} class="animate-spin shrink-0" />
              Saving
            </span>
          {:else if saveState === 'error'}
            <button
              type="button"
              class="pill pill-err cursor-pointer"
              title={saveError ?? 'Retry auto-save'}
              onclick={() => void persistNow(draft, true)}
            >
              <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
              Retry save
            </button>
          {:else}
            <span class="pill pill-neutral" title="Any edit you make is saved automatically with a 30-day Time Machine snapshot">
              <Check size={15} strokeWidth={2.2} style="color: var(--ok);" class="shrink-0" />
              Saves automatically
            </span>
          {/if}

          {#if canUndo && tab === 'document'}
            <button type="button" class="btn btn-sm !min-w-0 !px-3.5" onclick={() => void undoLastChange()}>
              <Undo2 size={16} strokeWidth={1.9} />
              Undo
            </button>
          {/if}
        </div>
      </div>

      <!-- Scrollable A4 desk surface (clicking the desk around the sheet returns to formatted preview) -->
      <div
        class="a4-desk flex-1 overflow-y-auto p-4 sm:p-6 md:p-8 pb-12 flex flex-col items-center gap-4"
        role="presentation"
        onclick={(e) => {
          if (e.target === e.currentTarget && editing) {
            void exitDirectEdit();
          }
        }}
      >
        {#if notice}
          <div
            class="w-full max-w-[794px] shrink-0 surface-soft px-4 py-2.5 text-[14px] font-medium flex items-center gap-2 bg-[var(--bg-surface)] {notice.kind === 'ok'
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
        {:else if tab === 'document'}
          {#if editing && writable}
            <div class="a4-paper flex flex-col">
              <textarea
                bind:this={textareaEl}
                class="w-full min-h-[760px] px-6 py-8 sm:px-14 sm:py-12 mono text-[16px] md:text-[14.5px] leading-[1.7] !border-0 !rounded-none !shadow-none !bg-transparent resize-none overflow-hidden"
                value={draft}
                oninput={(e) => scheduleAutoSave((e.currentTarget as HTMLTextAreaElement).value)}
                aria-label="Direct markdown editor"
                placeholder="Write rule or skill markdown"
              ></textarea>
            </div>
          {:else}
            <!-- Direct click-to-edit A4 paper sheet (no separate Edit button required) -->
            <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
            <article
              class="a4-paper px-6 py-8 sm:px-14 sm:py-12 a4-prose {writable ? 'cursor-text' : ''}"
              title={writable ? 'Click anywhere on this page to edit directly — changes save automatically' : undefined}
              onclick={() => void enterDirectEdit()}
            >
              {#if previewHtml}
                <!-- Sanitized server-side via pulldown-cmark + ammonia::clean -->
                {@html previewHtml}
              {:else}
                <p class="text-[15px] text-[var(--text-muted)] m-0">
                  {writable ? 'This document is empty. Click anywhere to start writing.' : 'This document is empty.'}
                </p>
              {/if}
            </article>
          {/if}
        {:else}
          <!-- 30-day Time Machine history rendered on A4 paper -->
          <div class="w-full max-w-[920px] shrink-0 space-y-3">
            <div class="text-[14px] text-[var(--text-secondary)] flex items-center gap-2">
              <History size={17} strokeWidth={1.9} class="shrink-0" />
              <span>Automatic local snapshots are kept for 30 days whenever you edit or restore.</span>
            </div>

            {#if snapshots.length === 0}
              <div class="a4-paper mx-auto px-6 py-14 sm:px-14 text-center text-[15px] text-[var(--text-muted)]">
                No previous versions yet. Click anywhere on the document to edit — your first snapshot will be saved automatically.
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

      <!-- Footer only appears when restoring a selected History snapshot -->
      {#if !loading && !loadError && tab === 'history' && selectedSnapId && writable}
        <footer class="p-[var(--sheet-pad)] border-t border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-end gap-2 shrink-0">
          <button type="button" class="btn btn-primary" disabled={restoring} onclick={() => void restoreSelected()}>
            <RotateCcw size={17} strokeWidth={1.9} />
            {restoring ? 'Restoring' : 'Restore This Version'}
          </button>
        </footer>
      {/if}
    </aside>
  </div>
{/if}
