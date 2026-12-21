<script lang="ts">
  import { animate } from 'motion';
  import { tick } from 'svelte';
  import { Cloud, Eye, FilePlus2, FileText, FolderInput, GitBranch, HardDrive, RefreshCw, Save, Undo2, X } from '@lucide/svelte';
  import type { SyncStatus } from '../lib/types';
  import MorphTabs from './MorphTabs.svelte';
  import ActionSheet from './ActionSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import LoadingPulse from './LoadingPulse.svelte';
  import MotionReveal from './MotionReveal.svelte';
  import {
    getStoreFile,
    postAdopt,
    postSync,
    prefersReducedMotion,
    previewMarkdown,
    putStoreFile,
    syncDisplayLabel,
    syncTooltip,
  } from '../lib/api';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    files: string[];
    loading?: boolean;
    syncStatus: SyncStatus | null;
    onOpenSync?: () => void;
    onSyncChange: (status: SyncStatus) => void;
    onSaved: () => void;
  }

  const NEW_RULE_PATH = 'rules/new-rule.md';
  const NEW_RULE_TEMPLATE =
    '---\nid: new-rule\ndescription: New rule\nscope: global\nload_mode: always_on\npriority: 100\n---\nWrite your rule here.\n';

  interface EditorSnapshot {
    activePath: string;
    content: string;
    previewHtml: string;
    isNewDraft: boolean;
  }

  let { files, loading = false, syncStatus, onOpenSync, onSyncChange, onSaved }: Props = $props();
  let activePath = $state<string>('rules/default.md');
  let content = $state<string>('');
  let isNewDraft = $state(false);
  let undoSnapshot = $state<EditorSnapshot | null>(null);

  const editorStats = $derived.by(() => {
    const trimmed = content.trim();
    const words = trimmed ? trimmed.split(/\s+/).filter(Boolean).length : 0;
    const chars = content.length;
    const charsNoSpaces = content.replace(/\s+/g, '').length;
    const bytes = new TextEncoder().encode(content).length;
    return { words, chars, charsNoSpaces, bytes };
  });
  let previewHtml = $state<string>('');
  let saving = $state(false);
  let syncing = $state(false);
  let adopting = $state(false);
  let openingFile = $state(false);
  let adoptOpen = $state(false);

  const editorBusyLoading = $derived(loading || openingFile);
  const SOURCE_SKEL_LINES = ['34%', '56%', '42%', '68%', '24%', '88%', '76%', '82%', '52%', '72%', '60%'];
  const PREVIEW_SKEL_LINES = ['48%', '92%', '86%', '64%', '36%', '84%', '78%', '58%'];
  let adoptItems = $state<Array<{ agent?: string; source?: string; central_path?: string; action?: string; reason?: string }>>([]);
  let mobilePane = $state<'files' | 'write' | 'preview'>('write');
  let notice = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let previewSeq = 0;
  let openSeq = 0;

  let draftRendered = $state(false);
  let draftClosing = false;
  let draftOuterEl = $state<HTMLElement | null>(null);
  let draftInnerEl = $state<HTMLElement | null>(null);
  let draftAnims: Array<ReturnType<typeof animate>> = [];
  let draftSeq = 0;

  let pathInputEl = $state<HTMLInputElement | null>(null);
  let textareaEl = $state<HTMLTextAreaElement | null>(null);
  let previewEl = $state<HTMLElement | null>(null);
  let textAnims: Array<ReturnType<typeof animate>> = [];
  let textAnimSeq = 0;

  const mobilePaneOptions = [
    { id: 'files', label: 'Files' },
    { id: 'write', label: 'Write' },
    { id: 'preview', label: 'Preview' },
  ];

  const syncPillClass = $derived.by(() => {
    if (!syncStatus || syncStatus.label === 'local' || syncStatus.label === 'offline') return 'pill-neutral';
    if (syncStatus.label === 'synced') return 'pill-ok';
    if (syncStatus.label === 'conflict') return 'pill-err';
    return 'pill-warn';
  });

  $effect(() => {
    if (files.length > 0 && !files.includes(activePath) && content === '') {
      void openFile(files[0]);
    }
  });

  function stopDraftAnims() {
    for (const ctrl of draftAnims) ctrl.stop();
    draftAnims = [];
  }

  function stopTextAnims(resetStyles = true) {
    for (const ctrl of textAnims) ctrl.stop();
    textAnims = [];
    if (resetStyles) {
      for (const el of [pathInputEl, textareaEl, previewEl]) {
        if (el) {
          el.style.opacity = '';
          el.style.transform = '';
        }
      }
    }
  }

  async function expandDraftBar() {
    const seq = ++draftSeq;
    const wasClosing = draftClosing;
    const resumeH = wasClosing && draftOuterEl ? draftOuterEl.offsetHeight : 0;
    stopDraftAnims();
    draftClosing = false;
    draftRendered = true;
    await tick();
    if (seq !== draftSeq || !draftOuterEl || !draftInnerEl) return;
    if (prefersReducedMotion()) {
      draftOuterEl.style.height = 'auto';
      draftOuterEl.style.overflow = '';
      draftInnerEl.style.opacity = '1';
      draftInnerEl.style.transform = '';
      return;
    }
    const targetH = draftInnerEl.offsetHeight;
    draftOuterEl.style.overflow = 'hidden';
    const innerCtrl = animate(
      draftInnerEl,
      { opacity: [0, 1], transform: ['translateY(-8px) scale(0.985)', 'translateY(0px) scale(1)'] },
      { type: 'spring', stiffness: 380, damping: 36, mass: 0.9 }
    );
    const outerCtrl = animate(
      draftOuterEl,
      { height: [`${resumeH}px`, `${targetH}px`] },
      { type: 'spring', stiffness: 380, damping: 36, mass: 0.9 }
    );
    draftAnims = [innerCtrl, outerCtrl];
    outerCtrl.finished
      .then(() => {
        if (seq === draftSeq && draftOuterEl && !draftClosing) {
          draftOuterEl.style.height = 'auto';
          draftOuterEl.style.overflow = '';
        }
      })
      .catch(() => {});
  }

  async function collapseDraftBar() {
    if (!draftRendered || draftClosing) return;
    const seq = ++draftSeq;
    stopDraftAnims();
    if (prefersReducedMotion() || !draftOuterEl || !draftInnerEl) {
      draftRendered = false;
      draftClosing = false;
      return;
    }
    draftClosing = true;
    const startH = draftOuterEl.offsetHeight;
    draftOuterEl.style.overflow = 'hidden';
    const innerCtrl = animate(
      draftInnerEl,
      { opacity: [1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-8px) scale(0.985)'] },
      { duration: 0.16, ease: 'easeIn' }
    );
    const outerCtrl = animate(
      draftOuterEl,
      { height: [`${startH}px`, '0px'] },
      { type: 'spring', visualDuration: 0.22, bounce: 0 }
    );
    draftAnims = [innerCtrl, outerCtrl];
    await outerCtrl.finished.catch(() => {});
    if (seq === draftSeq && draftClosing) {
      draftRendered = false;
      draftClosing = false;
    }
  }

  $effect(() => {
    if (isNewDraft) {
      void expandDraftBar();
    } else if (draftRendered) {
      void collapseDraftBar();
    }
  });

  function animateElementIn(el: HTMLElement | null, yPx = 10, startOpacity = 0) {
    if (!el || prefersReducedMotion()) return null;
    const ctrl = animate(
      el,
      { opacity: [startOpacity, 1], transform: [`translateY(${yPx}px)`, 'translateY(0px)'] },
      { type: 'spring', stiffness: 360, damping: 34, mass: 0.85 }
    );
    ctrl.finished
      .then(() => {
        if (el) {
          el.style.opacity = '';
          el.style.transform = '';
        }
      })
      .catch(() => {});
    return ctrl;
  }

  function animateEditorFieldsIn(includePreview: boolean) {
    if (prefersReducedMotion()) return;
    stopTextAnims();
    const ctrls: Array<ReturnType<typeof animate>> = [];
    const pCtrl = animateElementIn(pathInputEl, 4, 0.35);
    const tCtrl = animateElementIn(textareaEl, 10, 0);
    if (pCtrl) ctrls.push(pCtrl);
    if (tCtrl) ctrls.push(tCtrl);
    if (includePreview) {
      const vCtrl = animateElementIn(previewEl, 10, 0);
      if (vCtrl) ctrls.push(vCtrl);
    }
    textAnims = ctrls;
  }

  function cancelPendingPreview() {
    if (previewTimer) {
      clearTimeout(previewTimer);
      previewTimer = null;
    }
    previewSeq += 1;
  }

  async function startNewRule() {
    if (isNewDraft && activePath === NEW_RULE_PATH && content === NEW_RULE_TEMPLATE) {
      return;
    }
    const seq = ++textAnimSeq;
    cancelPendingPreview();
    undoSnapshot = {
      activePath,
      content,
      previewHtml,
      isNewDraft,
    };
    isNewDraft = true;
    activePath = NEW_RULE_PATH;
    content = NEW_RULE_TEMPLATE;
    notice = null;
    await tick();
    if (seq !== textAnimSeq) return;
    animateEditorFieldsIn(false);
    void refreshPreview(content, true);
  }

  async function undoNewRule() {
    if (!undoSnapshot) return;
    const seq = ++textAnimSeq;
    const prev = undoSnapshot;
    undoSnapshot = null;
    cancelPendingPreview();
    isNewDraft = prev.isNewDraft;
    notice = null;

    if (!prefersReducedMotion() && textareaEl) {
      stopTextAnims(false);
      const outCtrls: Array<ReturnType<typeof animate>> = [
        animate(
          textareaEl,
          { opacity: [1, 0], transform: ['translateY(0px)', 'translateY(6px)'] },
          { duration: 0.11, ease: 'easeIn' }
        ),
      ];
      if (previewEl) {
        outCtrls.push(
          animate(
            previewEl,
            { opacity: [1, 0], transform: ['translateY(0px)', 'translateY(6px)'] },
            { duration: 0.11, ease: 'easeIn' }
          )
        );
      }
      textAnims = outCtrls;
      await Promise.all(outCtrls.map((c) => c.finished.catch(() => {})));
      if (seq !== textAnimSeq) return;
    }

    activePath = prev.activePath;
    content = prev.content;
    previewHtml = prev.previewHtml;
    await tick();
    if (seq !== textAnimSeq) return;
    animateEditorFieldsIn(true);
  }

  async function openFile(path: string) {
    cancelPendingPreview();
    textAnimSeq += 1;
    stopTextAnims();
    const seq = ++openSeq;
    activePath = path;
    isNewDraft = false;
    undoSnapshot = null;
    notice = null;
    openingFile = true;
    try {
      const res = await getStoreFile(path);
      if (seq !== openSeq) return;
      content = res.content;
      await refreshPreview(res.content);
    } catch (e) {
      if (seq !== openSeq) return;
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Failed to load file' };
    } finally {
      if (seq === openSeq) openingFile = false;
    }
  }

  async function refreshPreview(md: string, animateOnUpdate = false) {
    const seq = ++previewSeq;
    try {
      const res = await previewMarkdown(md);
      if (seq === previewSeq) {
        previewHtml = res.html;
        if (animateOnUpdate && !prefersReducedMotion()) {
          await tick();
          if (seq === previewSeq) {
            const vCtrl = animateElementIn(previewEl, 10, 0);
            if (vCtrl) textAnims = [...textAnims, vCtrl];
          }
        }
      }
    } catch {
      // Preserve previous preview while typing.
    }
  }

  function handleInput(e: Event) {
    if (textAnims.length > 0) {
      textAnimSeq += 1;
      stopTextAnims();
    }
    const val = (e.currentTarget as HTMLTextAreaElement).value;
    content = val;
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => void refreshPreview(val), 120);
  }

  async function saveLocal() {
    if (!activePath.trim()) return;
    saving = true;
    notice = null;
    try {
      await putStoreFile(activePath.trim(), content);
      isNewDraft = false;
      undoSnapshot = null;
      notice = { kind: 'ok', text: `Saved ${activePath} on this computer.` };
      onSaved();
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Save failed' };
    } finally {
      saving = false;
    }
  }

  async function runSync() {
    if (!syncStatus?.has_remote) {
      onOpenSync?.();
      return;
    }
    syncing = true;
    notice = null;
    try {
      const res = await postSync(false);
      onSyncChange(res.status);
      notice = {
        kind: 'ok',
        text: `Sync complete${res.committed ? ' · committed' : ''}${res.pushed ? ' · pushed' : ''}.`,
      };
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Sync failed' };
    } finally {
      syncing = false;
    }
  }

  async function previewAdopt() {
    adopting = true;
    notice = null;
    try {
      const res = await postAdopt('all', false);
      const rawItems = Array.isArray(res.items) ? res.items : Array.isArray(res.entries) ? res.entries : [];
      adoptItems = rawItems as typeof adoptItems;
      adoptOpen = true;
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Could not preview existing rules' };
    } finally {
      adopting = false;
    }
  }

  async function confirmAdopt() {
    adopting = true;
    notice = null;
    try {
      await postAdopt('all', true);
      adoptOpen = false;
      notice = { kind: 'ok', text: 'Existing rules adopted into your central store.' };
      onSaved();
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Adopt failed' };
    } finally {
      adopting = false;
    }
  }
</script>

<!-- Mobile-only full-width segmented Files | Write | Preview switcher -->
<div class="editor-mobile-tabs md:hidden mb-3 w-full">
  <MorphTabs
    options={mobilePaneOptions}
    value={mobilePane}
    onchange={(id) => (mobilePane = id as 'files' | 'write' | 'preview')}
    variant="surface"
    ariaLabel="Editor panes"
  />
</div>

<div class="grid gap-5 lg:grid-cols-[300px_minmax(0,1fr)] min-w-0">
  <aside class="surface-pill-card p-[var(--card-pad)] h-fit space-y-3 {mobilePane === 'files' ? 'block' : 'hidden md:block'}">
    <div class="flex items-center justify-between gap-2.5 pl-3">
      <span class="print-label whitespace-nowrap">{t('editor.store')}</span>
      {#if isNewDraft}
        <button
          type="button"
          class="btn shrink-0 !min-w-0 !px-4"
          onclick={() => void undoNewRule()}
          title={t('editor.undoNewRuleTip')}
        >
          <Undo2 size={17} strokeWidth={1.9} />
          {t('common.undo')}
        </button>
      {:else}
        <button
          type="button"
          class="btn btn-primary shrink-0 !min-w-0 !px-4"
          onclick={() => void startNewRule()}
        >
          <FilePlus2 size={17} strokeWidth={1.9} />
          {t('editor.newRule')}
        </button>
      {/if}
    </div>

    <MotionReveal {loading}>
      {#snippet skeleton()}
        <div class="space-y-2" aria-busy="true">
          {#each ['78%', '64%', '84%', '56%'] as width, idx (idx)}
            <div class="h-11 px-4 rounded-full bg-[var(--bg-subtle)] flex items-center">
              <div class="skel-strong h-3.5 rounded-full" style="width: {width};"></div>
            </div>
          {/each}
          <div class="pt-1 flex justify-center">
            <LoadingPulse label={t('editor.loading')} size="sm" />
          </div>
        </div>
      {/snippet}

      {#if files.length === 0}
        <div class="surface-soft p-4 text-[15px] text-[var(--text-secondary)] leading-relaxed space-y-3">
          <p class="m-0">{t('editor.empty')}</p>
          <button type="button" class="btn w-full" disabled={adopting} onclick={() => void previewAdopt()}>
            <FolderInput size={17} strokeWidth={1.9} />
            {adopting ? t('editor.scanning') : t('editor.adoptAll')}
          </button>
        </div>
      {:else}
        <div class="space-y-1.5">
          {#each files as f (f)}
            <button
              class="w-full h-11 text-left px-4 rounded-full text-[14px] mono truncate border cursor-pointer transition-colors {activePath === f
                ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--text-primary)] font-semibold'
                : 'border-transparent hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
              onclick={() => openFile(f)}
            >{f}</button>
          {/each}
        </div>
      {/if}
    </MotionReveal>
  </aside>

  <section class="surface-pill-card overflow-hidden flex flex-col min-w-0 {mobilePane === 'files' ? 'hidden md:flex' : 'flex'}">
    <div class="p-[var(--card-pad)] border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-col gap-2.5 md:flex-row md:flex-wrap md:items-center md:justify-between md:gap-3">
      <div class="flex flex-col gap-2 md:flex-row md:flex-wrap md:items-center md:gap-2.5 min-w-0 md:flex-1">
        {#if loading}
          <div class="flex items-center gap-2 min-w-0 w-full md:w-auto">
            <span class="skel h-[var(--h-control)] flex-1 md:w-64 max-w-full rounded-full" aria-hidden="true"></span>
            <span class="md:hidden shrink-0">
              <InfoButton topic="store" />
            </span>
          </div>
          <span class="skel h-[var(--h-control)] w-24 rounded-full shrink-0" aria-hidden="true"></span>
        {:else}
          <div class="flex items-center gap-2 min-w-0 w-full md:w-auto">
            <input
              bind:this={pathInputEl}
              type="text"
              class="mono h-[var(--h-control)] px-4 flex-1 md:w-64 max-w-full min-w-0"
              bind:value={activePath}
              placeholder="rules/example.md"
              aria-label="Store file path"
            />
            <span class="md:hidden shrink-0">
              <InfoButton topic="store" />
            </span>
          </div>
          <button
            type="button"
            class="pill w-full md:w-auto justify-center !h-[var(--h-control)] !px-4 !text-[length:var(--text-ui)] cursor-pointer transition-[border-color,background-color] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] hover:border-[var(--text-muted)] {syncPillClass}"
            title={syncTooltip(syncStatus?.label)}
            onclick={() => onOpenSync?.()}
          >
            {#if syncStatus?.label === 'synced'}
              <Cloud size={17} strokeWidth={1.9} class="shrink-0" />
            {:else}
              <HardDrive size={17} strokeWidth={1.9} class="shrink-0" />
            {/if}
            {syncDisplayLabel(syncStatus?.label)}
          </button>
        {/if}
      </div>
      <div class="grid grid-cols-2 gap-2 w-full md:w-auto md:flex md:items-center md:gap-2 md:shrink-0">
        <button class="btn w-full md:w-auto justify-center !min-w-0 !px-3.5 md:!px-4" disabled={adopting} onclick={() => void previewAdopt()}>
          <FolderInput size={17} strokeWidth={1.9} class="shrink-0" />
          <span class="truncate">{adopting ? t('editor.scanning') : t('common.adopt')}</span>
        </button>
        <button class="btn w-full md:w-auto justify-center !min-w-0 !px-3.5 md:!px-4" disabled={syncing} onclick={runSync}>
          {#if syncStatus?.has_remote}
            <RefreshCw size={17} strokeWidth={1.9} class="shrink-0" />
          {:else}
            <GitBranch size={17} strokeWidth={1.9} class="shrink-0" />
          {/if}
          <span class="truncate">{syncing ? t('sync.syncing') : syncStatus?.has_remote ? t('editor.syncGit') : t('editor.setupSync')}</span>
        </button>
        <button class="btn btn-primary col-span-2 w-full md:w-auto justify-center !min-w-0 !px-3.5 md:!px-4" disabled={saving} onclick={saveLocal}>
          <Save size={17} strokeWidth={1.9} class="shrink-0" />
          <span class="truncate">{saving ? t('sync.saving') : t('editor.saveLocal')}</span>
        </button>
        <span class="hidden md:inline-flex shrink-0">
          <InfoButton topic="store" />
        </span>
      </div>
    </div>

    {#if draftRendered}
      <div bind:this={draftOuterEl} class="w-full" style="height: 0px;">
        <div
          bind:this={draftInnerEl}
          class="px-5 py-2.5 border-b border-[var(--border)] bg-[var(--bg-subtle)] flex flex-wrap items-center justify-between gap-2.5"
        >
          <span class="text-[14px] text-[var(--text-secondary)]">
            {t('editor.newRuleDraft')}
          </span>
          <button
            type="button"
            class="btn btn-sm !min-w-0 !px-3.5 shrink-0"
            onclick={() => void undoNewRule()}
            title={t('editor.undoNewRuleTip')}
          >
            <Undo2 size={16} strokeWidth={1.9} />
            {t('common.undo')}
          </button>
        </div>
      </div>
    {/if}

    {#if notice}
      <div class="px-5 py-2.5 text-[14px] font-medium border-b border-[var(--border)] {notice.kind === 'ok' ? 'text-[var(--ok)] bg-[var(--ok-soft)]' : 'text-[var(--err)] bg-[var(--err-soft)]'}">
        {notice.text}
      </div>
    {/if}

    <MotionReveal loading={editorBusyLoading}>
      {#snippet skeleton()}
        <div class="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[var(--border)] min-h-[380px] md:min-h-[440px]" aria-busy="true">
          <div class="flex flex-col overflow-hidden {mobilePane === 'preview' ? 'hidden md:flex' : 'flex'}">
            <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5">
              <FileText size={15} strokeWidth={2} class="opacity-70" />
              {t('editor.source')}
            </div>
            <div class="flex-1 p-4 md:p-5 space-y-3 min-h-[340px] md:min-h-[380px]">
              {#each SOURCE_SKEL_LINES as w, idx (idx)}
                <div
                  class="skel-strong h-3.5 rounded-full {idx === 4 ? 'mt-4' : ''}"
                  style="width: {w}; opacity: {idx === 0 || idx === 4 ? 0.55 : 0.88};"
                ></div>
              {/each}
            </div>
          </div>
          <div class="flex flex-col min-w-0 overflow-hidden {mobilePane === 'write' ? 'hidden md:flex' : 'flex'}">
            <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5">
              <Eye size={15} strokeWidth={2} class="opacity-70" />
              {t('editor.preview')}
            </div>
            <div class="p-4 md:p-5 space-y-3.5 min-h-[340px] md:min-h-[380px]">
              {#each PREVIEW_SKEL_LINES as w, idx (idx)}
                <div
                  class="skel-strong rounded-full {idx === 0 ? 'h-5 mb-4' : idx === 4 ? 'h-4 mt-5' : 'h-3.5'}"
                  style="width: {w};"
                ></div>
              {/each}
            </div>
          </div>
        </div>
      {/snippet}

      <div class="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[var(--border)] min-h-[380px] md:min-h-[440px]">
        <div class="flex flex-col overflow-hidden {mobilePane === 'preview' ? 'hidden md:flex' : 'flex'}">
          <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5" title="Saved using standard Unix (LF) line endings">
            <FileText size={15} strokeWidth={2} class="opacity-70" />
            {t('editor.source')}
          </div>
          <textarea
            bind:this={textareaEl}
            class="flex-1 w-full p-4 mono text-[16px] md:text-[14px] bg-[var(--bg-surface)] !border-0 !rounded-none resize-none min-h-[340px] md:min-h-[380px]"
            value={content}
            oninput={handleInput}
            placeholder="Write agent-agnostic markdown rules"
            aria-label="Markdown editor"
          ></textarea>
        </div>
        <div class="flex flex-col min-w-0 overflow-hidden {mobilePane === 'write' ? 'hidden md:flex' : 'flex'}">
          <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5" title="Safe HTML preview with scripts stripped">
            <Eye size={15} strokeWidth={2} class="opacity-70" />
            {t('editor.preview')}
          </div>
          <div bind:this={previewEl} class="p-4 md:p-5 md-preview overflow-auto min-h-[340px] md:min-h-[380px]">
            {#if previewHtml}
              <!-- HTML is rendered server-side by pulldown-cmark and sanitized by ammonia::clean -->
              {@html previewHtml}
            {:else}
              <p class="text-[15px] text-[var(--text-muted)] m-0">{t('editor.previewEmpty')}</p>
            {/if}
          </div>
        </div>
      </div>
    </MotionReveal>

    <div
      class="p-[var(--card-pad)] border-t border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between"
      title={t('doc.charsNoSpaces', { n: editorStats.charsNoSpaces.toLocaleString('en-US') })}
    >
      {#if editorBusyLoading}
        <span class="skel h-[var(--h-control)] w-full sm:w-44 rounded-full" aria-hidden="true"></span>
        <span class="skel h-[var(--h-control)] w-full sm:w-32 rounded-full" aria-hidden="true"></span>
      {:else}
        <span class="pill pill-neutral w-full sm:w-auto justify-center whitespace-nowrap !h-[var(--h-control)] !px-4 !text-[13.5px] sm:!text-[length:var(--text-meta)] num">
          {editorStats.words === 1 ? t('doc.wordOne') : t('doc.wordMany', { n: editorStats.words.toLocaleString('en-US') })}
          <span class="opacity-45">·</span>
          {editorStats.chars === 1 ? t('doc.charOne') : t('doc.charMany', { n: editorStats.chars.toLocaleString('en-US') })}
        </span>
        <span class="pill pill-neutral w-full sm:w-auto justify-center whitespace-nowrap !h-[var(--h-control)] !px-4 !text-[13.5px] sm:!text-[length:var(--text-meta)] num text-[var(--text-muted)]">
          {editorStats.bytes.toLocaleString('en-US')} B
          <span class="opacity-45">·</span>
          ~{Math.round(editorStats.bytes / 4).toLocaleString('en-US')} tokens
        </span>
      {/if}
    </div>
  </section>
</div>

<ActionSheet
  open={adoptOpen}
  title="Adopt Existing Rules"
  subtitle="Import unmanaged global rules and skills into your central store with automatic backups."
  maxWidthClass="md:max-w-[36rem]"
  onClose={() => (adoptOpen = false)}
>
  {#if adoptItems.length === 0}
    <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
      No new unmanaged global rules or skills were found to adopt right now.
    </p>
  {:else}
    <div class="space-y-2">
      {#each adoptItems as item, idx (item.central_path ?? item.source ?? idx)}
        <div class="surface-soft p-3.5 space-y-1">
          <div class="flex flex-wrap items-center gap-2">
            {#if item.agent}
              <span class="pill pill-neutral">{item.agent}</span>
            {/if}
            {#if item.action}
              <span class="pill pill-accent">{item.action}</span>
            {/if}
          </div>
          <div class="mono text-[13px] text-[var(--text-primary)] break-all">{item.central_path ?? item.source}</div>
          {#if item.reason}
            <div class="text-[13px] text-[var(--text-secondary)]">{item.reason}</div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (adoptOpen = false)}>
      <X size={16} strokeWidth={2} />
      {t('common.cancel')}
    </button>
    <button type="button" class="btn btn-primary" disabled={adopting || adoptItems.length === 0} onclick={() => void confirmAdopt()}>
      <FolderInput size={17} strokeWidth={1.9} />
      {adopting ? 'Adopting' : 'Adopt Now'}
    </button>
  {/snippet}
</ActionSheet>

<style>
  .editor-mobile-tabs :global(> div),
  .editor-mobile-tabs :global(.morph-track) {
    display: flex;
    width: 100%;
  }
  .editor-mobile-tabs :global(.morph-btn) {
    flex: 1 1 0%;
    justify-content: center;
    padding-inline: 10px;
  }
</style>
