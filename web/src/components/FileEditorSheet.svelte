<script lang="ts">
  import { animate } from 'motion';
  import {
    AlertCircle,
    Bold,
    Check,
    Code,
    FileText,
    Heading1,
    Heading2,
    History,
    Italic,
    List,
    ListOrdered,
    LoaderCircle,
    Quote,
    RefreshCw,
    RotateCcw,
    SquareCode,
    Undo2,
    X,
  } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import MorphTabs from './MorphTabs.svelte';
  import MotionBanner from './MotionBanner.svelte';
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
  import { htmlElementToMarkdown, joinFrontmatter, splitFrontmatter } from '../lib/htmlToMarkdown';
  import {
    applyInlineMarkdownRules,
    createCodeBlockElement,
    handleMarkdownKeydown,
  } from '../lib/markdownShortcuts';
  import { createSheetDrag } from '../lib/sheetDrag';
  import { localeState, t } from '../lib/i18n.svelte';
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
  let editorEl = $state<HTMLElement | null>(null);
  let statusPillEl = $state<HTMLElement | null>(null);
  let statusInnerEl = $state<HTMLElement | null>(null);
  let lastStatusWidth = 0;
  let lastStatusKey = 'saved';

  const sheetDrag = createSheetDrag({
    getPanel: () => panelEl,
    getBackdrop: () => backdropEl,
    onDismiss: () => void requestClose(),
  });

  let tab = $state<'document' | 'history'>('document');
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let saveState = $state<'saved' | 'saving' | 'pending' | 'error'>('saved');
  let saveError = $state<string | null>(null);
  let restoring = $state(false);
  let writable = $state(true);
  let frontmatter = $state('');
  let savedContent = $state('');
  let latestMarkdown = $state('');
  let undoStack = $state<string[]>([]);
  const docStats = $derived.by(() => {
    const { body } = splitFrontmatter(latestMarkdown);
    const trimmed = body.trim();
    const words = trimmed ? trimmed.split(/\s+/).filter(Boolean).length : 0;
    const chars = body.length;
    const charsNoSpaces = body.replace(/\s+/g, '').length;
    const bytes = new TextEncoder().encode(latestMarkdown).length;
    const estTokens = Math.max(0, Math.round(bytes / 4));
    return { words, chars, charsNoSpaces, bytes, estTokens };
  });

  function formatCount(n: number): string {
    return n.toLocaleString('en-US');
  }

  let snapshots = $state<HistorySnapshot[]>([]);
  let selectedSnapId = $state<string | null>(null);
  let selectedSnapHtml = $state('');
  let notice = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let saveSeq = 0;

  let activeFmt = $state({
    h1: false,
    h2: false,
    bold: false,
    italic: false,
    code: false,
    codeBlock: false,
    ul: false,
    ol: false,
    quote: false,
  });

  const canUndo = $derived(writable && (latestMarkdown !== savedContent || undoStack.length > 0));
  const tabOptions = $derived([
    { id: 'document', label: t('doc.document'), icon: FileText },
    { id: 'history', label: snapshots.length > 0 ? `${t('doc.history')} (${snapshots.length})` : t('doc.history'), icon: History },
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

  async function setEditorFromMarkdown(fullMarkdown: string) {
    const parts = splitFrontmatter(fullMarkdown);
    frontmatter = parts.frontmatter;
    let html = '';
    if (parts.body.trim()) {
      const res = await previewMarkdown(parts.body);
      html = res.html;
    }
    await tick();
    if (editorEl) {
      editorEl.innerHTML = html;
    }
  }

  async function runEnter() {
    closing = false;
    rendered = true;
    await tick();
    if (prefersReducedMotion()) return;
    if (statusPillEl && statusInnerEl) {
      lastStatusWidth = Math.ceil(statusInnerEl.getBoundingClientRect().width) + 2;
    }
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
      const startTransform = mobile
        ? panelEl.style.transform && panelEl.style.transform !== 'none'
          ? panelEl.style.transform
          : 'translateY(0%)'
        : 'translateX(0%)';
      jobs.push(
        animate(
          panelEl,
          mobile
            ? { opacity: [1, 0.5], transform: [startTransform, 'translateY(100%)'] }
            : { opacity: [1, 0.7], transform: [startTransform, 'translateX(100%)'] },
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
    selectedSnapId = null;
    selectedSnapHtml = '';
    undoStack = [];
    try {
      const [fileRes, histRes] = await Promise.all([
        getContextFile(project, targetPath),
        getContextHistory(project, targetPath),
      ]);
      savedContent = fileRes.content;
      latestMarkdown = fileRes.content;
      writable = fileRes.writable;
      snapshots = histRes.snapshots;

      const parts = splitFrontmatter(fileRes.content);
      frontmatter = parts.frontmatter;
      const bodyHtml = parts.frontmatter
        ? parts.body.trim()
          ? (await previewMarkdown(parts.body)).html
          : ''
        : fileRes.html;

      loading = false;
      await tick();
      if (editorEl) {
        editorEl.innerHTML = bodyHtml;
      }
    } catch (e) {
      loading = false;
      loadError = friendlyError(e, 'Could not open file.');
    }
  }

  const statusKey = $derived(
    `${localeState.resolved}:${!writable ? 'readonly' : saveState === 'saving' || saveState === 'pending' ? 'saving' : saveState === 'error' ? 'error' : 'saved'}`
  );
  const statusKind = $derived(
    !writable ? 'readonly' : saveState === 'saving' || saveState === 'pending' ? 'saving' : saveState === 'error' ? 'error' : 'saved'
  );

  const statusPillClass = $derived(
    statusKind === 'readonly'
      ? 'pill-warn'
      : statusKind === 'saving'
        ? 'pill-accent'
        : statusKind === 'error'
          ? 'pill-err cursor-pointer'
          : 'pill-neutral'
  );

  async function morphStatusPill(nextKey: string) {
    if (!statusPillEl || !statusInnerEl) return;
    if (nextKey === lastStatusKey) return;
    const prevW = lastStatusWidth || statusPillEl.getBoundingClientRect().width;
    lastStatusKey = nextKey;
    await tick();
    if (!statusPillEl || !statusInnerEl) return;
    // Measure natural target width without flashing the layout.
    const nextW = Math.ceil(statusInnerEl.getBoundingClientRect().width) + 2; // +2px for 1px borders
    lastStatusWidth = nextW;
    if (prefersReducedMotion() || prevW <= 0 || Math.abs(nextW - prevW) < 1) {
      statusPillEl.style.width = '';
      return;
    }
    statusPillEl.style.width = `${prevW}px`;
    animate(
      statusInnerEl,
      { opacity: [0.35, 1], transform: ['translateY(2px)', 'translateY(0px)'] },
      { duration: 0.2, ease: 'easeOut' }
    );
    const ctrl = animate(
      statusPillEl,
      { width: [`${prevW}px`, `${nextW}px`] },
      { type: 'spring', stiffness: 420, damping: 36, mass: 0.9 }
    );
    ctrl.finished
      .then(() => {
        if (statusPillEl && lastStatusKey === nextKey) {
          statusPillEl.style.width = '';
        }
      })
      .catch(() => {});
  }

  $effect(() => {
    const key = statusKey;
    if (rendered) {
      void morphStatusPill(key);
    } else {
      lastStatusKey = key;
    }
  });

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
        void requestClose();
      }
    };
    const onSel = () => updateActiveFormats();
    document.addEventListener('keydown', onKey);
    document.addEventListener('selectionchange', onSel);
    return () => {
      if (saveTimer) clearTimeout(saveTimer);
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('selectionchange', onSel);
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
      await putContextFile(project, path, contentToSave);
      if (mySeq !== saveSeq) return;
      if (pushUndo && previous !== contentToSave) {
        undoStack = [...undoStack.slice(-19), previous];
      }
      savedContent = contentToSave;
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

  function handleEditorInput() {
    if (!editorEl || !writable || !path) return;
    applyInlineMarkdownRules(editorEl);
    const nextMd = joinFrontmatter(frontmatter, htmlElementToMarkdown(editorEl));
    latestMarkdown = nextMd;
    updateActiveFormats();
    if (nextMd === savedContent) {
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
      void persistNow(latestMarkdown, true);
    }, 650);
  }

  function handleEditorKeydown(e: KeyboardEvent) {
    if (!editorEl || !writable) return;
    handleMarkdownKeydown(e, editorEl, {
      formatDoc,
      toggleBlock,
      wrapInlineCode,
      insertCodeBlock,
      notifyChanged: () => {
        handleEditorInput();
        updateActiveFormats();
      },
    });
  }

  function handlePaste(e: ClipboardEvent) {
    e.preventDefault();
    const text = e.clipboardData?.getData('text/plain') ?? '';
    if (!text) return;
    document.execCommand('insertText', false, text);
  }

  function selectionAncestor(selector: string): HTMLElement | null {
    if (!editorEl) return null;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return null;
    let node: Node | null = sel.anchorNode;
    if (!node || !editorEl.contains(node)) return null;
    if (node.nodeType === Node.TEXT_NODE) node = node.parentElement;
    if (!(node instanceof HTMLElement)) return null;
    const hit = node.closest(selector);
    return hit instanceof HTMLElement && editorEl.contains(hit) ? hit : null;
  }

  function updateActiveFormats() {
    if (!editorEl) return;
    const sel = window.getSelection();
    if (!sel || !sel.anchorNode || !editorEl.contains(sel.anchorNode)) {
      activeFmt = {
        h1: false,
        h2: false,
        bold: false,
        italic: false,
        code: false,
        codeBlock: false,
        ul: false,
        ol: false,
        quote: false,
      };
      return;
    }
    const inPre = Boolean(selectionAncestor('pre'));
    activeFmt = {
      h1: Boolean(selectionAncestor('h1')),
      h2: Boolean(selectionAncestor('h2')),
      bold: document.queryCommandState('bold'),
      italic: document.queryCommandState('italic'),
      code: Boolean(selectionAncestor('code')) && !inPre,
      codeBlock: inPre,
      ul: document.queryCommandState('insertUnorderedList'),
      ol: document.queryCommandState('insertOrderedList'),
      quote: Boolean(selectionAncestor('blockquote')),
    };
  }

  function unwrapElement(el: HTMLElement) {
    const sel = window.getSelection();
    const savedRange = sel && sel.rangeCount > 0 ? sel.getRangeAt(0).cloneRange() : null;
    const parent = el.parentNode;
    if (!parent) return;
    const firstMoved = el.firstChild;
    const lastMoved = el.lastChild;
    while (el.firstChild) {
      parent.insertBefore(el.firstChild, el);
    }
    parent.removeChild(el);
    if (sel && firstMoved && lastMoved) {
      try {
        if (savedRange && savedRange.startContainer !== el && savedRange.endContainer !== el) {
          sel.removeAllRanges();
          sel.addRange(savedRange);
        } else {
          const range = document.createRange();
          range.setStartBefore(firstMoved);
          range.setEndAfter(lastMoved);
          range.collapse(false);
          sel.removeAllRanges();
          sel.addRange(range);
        }
      } catch {
        // Ignore stale range restore errors.
      }
    }
  }

  function formatDoc(cmd: string, value?: string) {
    if (!editorEl || !writable) return;
    editorEl.focus();
    document.execCommand(cmd, false, value);
    handleEditorInput();
    updateActiveFormats();
  }

  function toggleBlock(tag: 'h1' | 'h2' | 'h3' | 'blockquote') {
    if (!editorEl || !writable) return;
    editorEl.focus();
    const existing = selectionAncestor(tag);
    if (existing) {
      if (tag === 'blockquote') {
        const hasBlock = Array.from(existing.children).some((c) =>
          ['p', 'div', 'ul', 'ol', 'h1', 'h2', 'h3', 'pre'].includes(c.tagName.toLowerCase())
        );
        if (!hasBlock && editorEl && existing.parentNode === editorEl) {
          const p = document.createElement('p');
          while (existing.firstChild) p.appendChild(existing.firstChild);
          existing.replaceWith(p);
          const sel = window.getSelection();
          if (sel) {
            const r = document.createRange();
            r.selectNodeContents(p);
            r.collapse(false);
            sel.removeAllRanges();
            sel.addRange(r);
          }
        } else {
          unwrapElement(existing);
        }
      } else {
        document.execCommand('formatBlock', false, 'p');
      }
    } else {
      document.execCommand('formatBlock', false, tag);
    }
    handleEditorInput();
    updateActiveFormats();
  }

  function insertCodeBlock(lang = '') {
    if (!editorEl || !writable) return;
    editorEl.focus();
    const existingPre = selectionAncestor('pre');
    if (existingPre) {
      const p = document.createElement('p');
      p.textContent = (existingPre.textContent ?? '').replace(/\n$/, '');
      if (!p.textContent) p.appendChild(document.createElement('br'));
      existingPre.replaceWith(p);
      const sel = window.getSelection();
      if (sel) {
        const r = document.createRange();
        r.selectNodeContents(p);
        r.collapse(false);
        sel.removeAllRanges();
        sel.addRange(r);
      }
      handleEditorInput();
      updateActiveFormats();
      return;
    }
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    const selectedText = range.toString();
    const { pre, textNode } = createCodeBlockElement(lang, selectedText);
    const currentBlock = selectionAncestor('p, div, h1, h2, h3, h4, h5, h6');
    if (currentBlock && currentBlock !== editorEl && (!selectedText || selectedText === currentBlock.textContent)) {
      currentBlock.replaceWith(pre);
    } else {
      range.deleteContents();
      range.insertNode(pre);
    }
    const nextRange = document.createRange();
    nextRange.setStart(textNode, selectedText.length);
    nextRange.collapse(true);
    sel.removeAllRanges();
    sel.addRange(nextRange);
    handleEditorInput();
    updateActiveFormats();
  }

  function wrapInlineCode() {
    if (!editorEl || !writable) return;
    editorEl.focus();
    const existing = selectionAncestor('code');
    if (existing && !existing.closest('pre')) {
      unwrapElement(existing);
      handleEditorInput();
      updateActiveFormats();
      return;
    }
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    const text = range.toString() || 'code';
    const code = document.createElement('code');
    code.textContent = text;
    range.deleteContents();
    range.insertNode(code);
    range.setStartAfter(code);
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
    handleEditorInput();
    updateActiveFormats();
  }

  async function undoLastChange() {
    if (!path || !writable) return;
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (latestMarkdown !== savedContent) {
      latestMarkdown = savedContent;
      saveState = 'saved';
      saveError = null;
      await setEditorFromMarkdown(savedContent);
      notice = { kind: 'ok', text: 'Reverted unsaved changes.' };
      return;
    }
    const previous = undoStack[undoStack.length - 1];
    if (previous === undefined) return;
    undoStack = undoStack.slice(0, -1);
    latestMarkdown = previous;
    await setEditorFromMarkdown(previous);
    await persistNow(previous, false);
    notice = { kind: 'ok', text: 'Undid last change and saved automatically.' };
  }

  async function requestClose() {
    if (saveTimer || latestMarkdown !== savedContent) {
      await persistNow(latestMarkdown, true);
    }
    onClose();
  }

  async function switchTab(next: string) {
    if (next === tab) return;
    if (saveTimer || latestMarkdown !== savedContent) {
      await persistNow(latestMarkdown, true);
    }
    tab = next as 'document' | 'history';
    if (next === 'document') {
      await setEditorFromMarkdown(savedContent);
    } else if (next === 'history' && path) {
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
      latestMarkdown = res.content;
      saveState = 'saved';
      const hist = await getContextHistory(project, path);
      snapshots = hist.snapshots;
      selectedSnapId = null;
      tab = 'document';
      await setEditorFromMarkdown(res.content);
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
  <!-- Desktop & tablet: right slide-in Microsoft Word-style A4 document drawer; Mobile: full-height native sheet -->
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

      <!-- Top drawer header (uniform 16px concentric padding around 42px Close pill; drag down on mobile to dismiss) -->
      <header
        class="p-[var(--sheet-pad)] border-b border-[var(--border)] space-y-1.5 shrink-0 bg-[var(--bg-surface)] touch-none md:touch-auto select-none md:select-auto"
        onpointerdown={sheetDrag.onPointerDown}
        onpointermove={sheetDrag.onPointerMove}
        onpointerup={sheetDrag.onPointerUp}
        onpointercancel={sheetDrag.onPointerCancel}
      >
        <div class="flex items-center justify-between gap-3">
          <div class="flex items-center gap-3 min-w-0 flex-1">
            <span class="w-[var(--h-control)] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-subtle)] flex items-center justify-center shrink-0">
              <FileText size={22} strokeWidth={1.9} class="opacity-80" />
            </span>
            <h3 class="text-[19px] font-bold tracking-tight m-0 leading-tight truncate">
              {title || (path ? fileName(path) : 'Context File')}
            </h3>
          </div>
          <button type="button" class="btn !min-w-0 !px-4 shrink-0" onclick={() => void requestClose()}>
            <X size={17} strokeWidth={2} />
            {t('common.close')}
          </button>
        </div>
        {#if path}
          <p class="mono text-[13px] text-[var(--text-muted)] m-0 truncate" title={path}>{path}</p>
        {/if}
      </header>

      <!-- Document / History bar + Word-style compact formatting ribbon + live Auto-save & Undo -->
      <div class="px-[var(--sheet-pad)] py-2.5 border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-2.5 shrink-0">
        <div class="flex flex-wrap items-center gap-2.5">
          <MorphTabs
            options={tabOptions}
            value={tab}
            onchange={(id) => void switchTab(id)}
            variant="surface"
            ariaLabel="Document view"
          />

          {#if tab === 'document' && writable && !loading && !loadError}
            <div class="hidden sm:inline-flex items-center gap-0.5 p-[3px] h-[var(--h-control)] rounded-full border border-[var(--border)] bg-[var(--bg-surface)]" role="toolbar" aria-label="Text formatting">
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.h1} aria-pressed={activeFmt.h1} title="Heading 1" aria-label="Heading 1" onmousedown={(e) => { e.preventDefault(); toggleBlock('h1'); }}>
                <Heading1 size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.h2} aria-pressed={activeFmt.h2} title="Heading 2" aria-label="Heading 2" onmousedown={(e) => { e.preventDefault(); toggleBlock('h2'); }}>
                <Heading2 size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.bold} aria-pressed={activeFmt.bold} title="Bold" aria-label="Bold" onmousedown={(e) => { e.preventDefault(); formatDoc('bold'); }}>
                <Bold size={16} strokeWidth={2.2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.italic} aria-pressed={activeFmt.italic} title="Italic" aria-label="Italic" onmousedown={(e) => { e.preventDefault(); formatDoc('italic'); }}>
                <Italic size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.code} aria-pressed={activeFmt.code} title="Inline code (`code`)" aria-label="Inline code" onmousedown={(e) => { e.preventDefault(); wrapInlineCode(); }}>
                <Code size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.codeBlock} aria-pressed={activeFmt.codeBlock} title="Code block (```)" aria-label="Code block" onmousedown={(e) => { e.preventDefault(); insertCodeBlock(); }}>
                <SquareCode size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.ul} aria-pressed={activeFmt.ul} title="Bullet list" aria-label="Bullet list" onmousedown={(e) => { e.preventDefault(); formatDoc('insertUnorderedList'); }}>
                <List size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.ol} aria-pressed={activeFmt.ol} title="Numbered list" aria-label="Numbered list" onmousedown={(e) => { e.preventDefault(); formatDoc('insertOrderedList'); }}>
                <ListOrdered size={16} strokeWidth={2} />
              </button>
              <button type="button" class="a4-fmt-btn" data-active={activeFmt.quote} aria-pressed={activeFmt.quote} title="Blockquote" aria-label="Blockquote" onmousedown={(e) => { e.preventDefault(); toggleBlock('blockquote'); }}>
                <Quote size={16} strokeWidth={2} />
              </button>
            </div>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            bind:this={statusPillEl}
            type="button"
            disabled={statusKind !== 'error'}
            class="pill !px-0 !gap-0 justify-center overflow-hidden shrink-0 transition-[background-color,border-color,color] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] {statusPillClass} {statusKind === 'error' ? '' : '!cursor-default'}"
            title={statusKind === 'error'
              ? saveError ?? t('doc.retrySave')
              : statusKind === 'readonly'
                ? t('doc.readOnly')
                : t('doc.historyNote')}
            onclick={() => {
              if (statusKind === 'error') void persistNow(latestMarkdown, true);
            }}
          >
            <span bind:this={statusInnerEl} class="inline-flex items-center gap-1.5 px-[13px] whitespace-nowrap">
              {#if statusKind === 'readonly'}
                {t('doc.readOnly')}
              {:else if statusKind === 'saving'}
                <LoaderCircle size={15} strokeWidth={2} class="animate-spin shrink-0" />
                {t('doc.saving')}
              {:else if statusKind === 'error'}
                <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
                {t('doc.retrySave')}
              {:else}
                <Check size={15} strokeWidth={2.2} style="color: var(--ok);" class="shrink-0" />
                {t('doc.autoSave')}
              {/if}
            </span>
          </button>

          {#if canUndo && tab === 'document'}
            <button type="button" class="btn btn-sm !min-w-0 !px-3.5" onclick={() => void undoLastChange()}>
              <Undo2 size={16} strokeWidth={1.9} />
              {t('common.undo')}
            </button>
          {/if}
        </div>
      </div>

      <!-- Scrollable A4 desk surface -->
      <div class="a4-desk flex-1 overflow-y-auto p-4 sm:p-6 md:p-8 pb-12 flex flex-col items-center gap-4">
        <MotionBanner message={notice} onDismiss={() => (notice = null)} className="max-w-[794px] shrink-0" />

        {#if loading}
          <div class="a4-paper px-6 py-10 sm:px-14 sm:py-12 flex items-center justify-center text-[15px] text-[var(--text-muted)]">
            {t('doc.opening')}
          </div>
        {:else if loadError}
          <div class="a4-paper px-6 py-12 sm:px-14 sm:py-16 flex flex-col items-center justify-center text-center gap-4">
            <div class="w-12 h-12 rounded-full flex items-center justify-center bg-[var(--err-soft)] text-[var(--err)]">
              <X size={26} strokeWidth={2.1} />
            </div>
            <div class="space-y-1 max-w-md">
              <div class="text-[17px] font-bold">{t('doc.loadErrTitle')}</div>
              <p class="text-[15px] text-[var(--text-secondary)] m-0 leading-relaxed">{loadError}</p>
            </div>
            {#if path}
              <button type="button" class="btn btn-primary" onclick={() => path && void loadAll(path)}>
                <RefreshCw size={17} strokeWidth={1.9} />
                {t('common.retry')}
              </button>
            {/if}
          </div>
        {:else if tab === 'document'}
          <div class="a4-paper px-6 py-8 sm:px-14 sm:py-12 flex flex-col gap-5">
            {#if frontmatter}
              <div class="rounded-[12px] border border-[var(--border)] bg-[var(--bg-card-tint)] px-4 py-2.5 text-[12.5px] text-[var(--text-muted)] flex items-center gap-2 select-none" title="YAML frontmatter is preserved untouched on every auto-save">
                <FileText size={15} strokeWidth={1.9} class="shrink-0 opacity-75" />
                <span class="truncate">{t('doc.frontmatter')}</span>
              </div>
            {/if}

            <!-- True zero-flash Microsoft Word-like editable A4 surface -->
            <!-- HTML is sanitized server-side via pulldown-cmark + ammonia::clean -->
            <article
              bind:this={editorEl}
              class="a4-prose a4-editable flex-1 min-h-[620px]"
              contenteditable={writable ? 'true' : 'false'}
              spellcheck="true"
              data-placeholder="Start writing"
              onkeydown={handleEditorKeydown}
              oninput={handleEditorInput}
              onpaste={handlePaste}
            ></article>
          </div>
        {:else}
          <!-- 30-day Time Machine history rendered on A4 paper -->
          <div class="w-full max-w-[920px] shrink-0 space-y-3">
            <div class="text-[14px] text-[var(--text-secondary)] flex items-center gap-2">
              <History size={17} strokeWidth={1.9} class="shrink-0" />
              <span>{t('doc.historyNote')}</span>
            </div>

            {#if snapshots.length === 0}
              <div class="a4-paper mx-auto px-6 py-14 sm:px-14 text-center text-[15px] text-[var(--text-muted)]">
                {t('doc.noHistory')}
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
                      {t('doc.pickSnapshot')}
                    </p>
                  {/if}
                </article>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Word-style live status bar (document view) or Restore footer (history view) -->
      {#if !loading && !loadError && tab === 'document'}
        <footer
          class="px-[var(--sheet-pad)] py-2.5 border-t border-[var(--border)] bg-[var(--bg-surface)] flex flex-wrap items-center justify-between gap-2 text-[13px] num text-[var(--text-secondary)] shrink-0"
          title={t('doc.charsNoSpaces', { n: formatCount(docStats.charsNoSpaces) })}
        >
          <div class="flex flex-wrap items-center gap-2 min-w-0">
            <span>{docStats.words === 1 ? t('doc.wordOne') : t('doc.wordMany', { n: formatCount(docStats.words) })}</span>
            <span class="opacity-45">·</span>
            <span>{docStats.chars === 1 ? t('doc.charOne') : t('doc.charMany', { n: formatCount(docStats.chars) })}</span>
          </div>
          <div class="flex items-center gap-2 text-[var(--text-muted)] shrink-0">
            <span>{formatBytes(docStats.bytes)}</span>
            <span class="opacity-45">·</span>
            <span>~{formatCount(docStats.estTokens)} tokens</span>
          </div>
        </footer>
      {:else if !loading && !loadError && tab === 'history' && selectedSnapId && writable}
        <footer class="p-[var(--sheet-pad)] border-t border-[var(--border)] bg-[var(--bg-surface)] flex items-center justify-end gap-2 shrink-0">
          <button type="button" class="btn btn-primary" disabled={restoring} onclick={() => void restoreSelected()}>
            <RotateCcw size={17} strokeWidth={1.9} />
            {restoring ? t('doc.restoring') : t('doc.restore')}
          </button>
        </footer>
      {/if}
    </aside>
  </div>
{/if}
