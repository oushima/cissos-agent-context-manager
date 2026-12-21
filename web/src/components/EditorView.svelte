<script lang="ts">
  import { Cloud, Eye, FilePlus2, FileText, FolderInput, GitBranch, HardDrive, RefreshCw, Save } from '@lucide/svelte';
  import type { SyncStatus } from '../lib/types';
  import MorphTabs from './MorphTabs.svelte';
  import ActionSheet from './ActionSheet.svelte';
  import InfoButton from './InfoButton.svelte';
  import {
    getStoreFile,
    postAdopt,
    postSync,
    previewMarkdown,
    putStoreFile,
    syncDisplayLabel,
    syncTooltip,
  } from '../lib/api';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    files: string[];
    syncStatus: SyncStatus | null;
    onOpenSync?: () => void;
    onSyncChange: (status: SyncStatus) => void;
    onSaved: () => void;
  }

  let { files, syncStatus, onOpenSync, onSyncChange, onSaved }: Props = $props();
  let activePath = $state<string>('rules/default.md');
  let content = $state<string>('');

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
  let adoptOpen = $state(false);
  let adoptItems = $state<Array<{ agent?: string; source?: string; central_path?: string; action?: string; reason?: string }>>([]);
  let mobilePane = $state<'files' | 'write' | 'preview'>('write');
  let notice = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  let previewTimer: ReturnType<typeof setTimeout> | null = null;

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

  async function openFile(path: string) {
    activePath = path;
    notice = null;
    try {
      const res = await getStoreFile(path);
      content = res.content;
      await refreshPreview(res.content);
    } catch (e) {
      notice = { kind: 'err', text: e instanceof Error ? e.message : 'Failed to load file' };
    }
  }

  async function refreshPreview(md: string) {
    try {
      const res = await previewMarkdown(md);
      previewHtml = res.html;
    } catch {
      // Preserve previous preview while typing.
    }
  }

  function handleInput(e: Event) {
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

<!-- Mobile-only segmented Files | Write | Preview switcher -->
<div class="md:hidden mb-3 flex justify-center">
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
      <button
        class="btn btn-primary shrink-0 !min-w-0 !px-4"
        onclick={() => {
          activePath = 'rules/new-rule.md';
          content = '---\nid: new-rule\ndescription: New rule\nscope: global\nload_mode: always_on\npriority: 100\n---\nWrite your rule here.\n';
          void refreshPreview(content);
        }}
      >
        <FilePlus2 size={17} strokeWidth={1.9} />
        {t('editor.newRule')}
      </button>
    </div>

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
  </aside>

  <section class="surface-pill-card overflow-hidden flex flex-col min-w-0 {mobilePane === 'files' ? 'hidden md:flex' : 'flex'}">
    <div class="p-[var(--card-pad)] border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2.5 min-w-0 flex-1">
        <input
          type="text"
          class="mono h-[var(--h-control)] px-4 w-full sm:w-64 max-w-full"
          bind:value={activePath}
          placeholder="rules/example.md"
          aria-label="Store file path"
        />
        <button
          type="button"
          class="pill !h-[var(--h-control)] !px-4 !text-[length:var(--text-ui)] cursor-pointer transition-[border-color,background-color] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] hover:border-[var(--text-muted)] {syncPillClass}"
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
      </div>
      <div class="flex items-center gap-2 shrink-0">
        <button class="btn" disabled={adopting} onclick={() => void previewAdopt()}>
          <FolderInput size={17} strokeWidth={1.9} />
          {adopting ? t('editor.scanning') : t('common.adopt')}
        </button>
        <button class="btn" disabled={syncing} onclick={runSync}>
          {#if syncStatus?.has_remote}
            <RefreshCw size={17} strokeWidth={1.9} />
          {:else}
            <GitBranch size={17} strokeWidth={1.9} />
          {/if}
          {syncing ? t('sync.syncing') : syncStatus?.has_remote ? t('editor.syncGit') : t('editor.setupSync')}
        </button>
        <button class="btn btn-primary" disabled={saving} onclick={saveLocal}>
          <Save size={17} strokeWidth={1.9} />
          {saving ? t('sync.saving') : t('editor.saveLocal')}
        </button>
        <InfoButton topic="store" />
      </div>
    </div>

    {#if notice}
      <div class="px-5 py-2.5 text-[14px] font-medium border-b border-[var(--border)] {notice.kind === 'ok' ? 'text-[var(--ok)] bg-[var(--ok-soft)]' : 'text-[var(--err)] bg-[var(--err-soft)]'}">
        {notice.text}
      </div>
    {/if}

    <div class="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[var(--border)] min-h-[380px] md:min-h-[440px]">
      <div class="flex flex-col {mobilePane === 'preview' ? 'hidden md:flex' : 'flex'}">
        <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5" title="Saved using standard Unix (LF) line endings">
          <FileText size={15} strokeWidth={2} class="opacity-70" />
          {t('editor.source')}
        </div>
        <textarea
          class="flex-1 w-full p-4 mono text-[16px] md:text-[14px] bg-[var(--bg-surface)] !border-0 !rounded-none resize-none min-h-[340px] md:min-h-[380px]"
          value={content}
          oninput={handleInput}
          placeholder="Write agent-agnostic markdown rules"
          aria-label="Markdown editor"
        ></textarea>
      </div>
      <div class="flex flex-col min-w-0 {mobilePane === 'write' ? 'hidden md:flex' : 'flex'}">
        <div class="px-4 py-2 print-label border-b border-[var(--border)] flex items-center gap-1.5" title="Safe HTML preview with scripts stripped">
          <Eye size={15} strokeWidth={2} class="opacity-70" />
          {t('editor.preview')}
        </div>
        <div class="p-4 md:p-5 md-preview overflow-auto min-h-[340px] md:min-h-[380px]">
          {#if previewHtml}
            <!-- HTML is rendered server-side by pulldown-cmark and sanitized by ammonia::clean -->
            {@html previewHtml}
          {:else}
            <p class="text-[15px] text-[var(--text-muted)] m-0">{t('editor.previewEmpty')}</p>
          {/if}
        </div>
      </div>
    </div>

    <div
      class="p-[var(--card-pad)] border-t border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-2"
      title={t('doc.charsNoSpaces', { n: editorStats.charsNoSpaces.toLocaleString('en-US') })}
    >
      <span class="pill pill-neutral !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] num">
        {editorStats.words === 1 ? t('doc.wordOne') : t('doc.wordMany', { n: editorStats.words.toLocaleString('en-US') })}
        <span class="opacity-45">·</span>
        {editorStats.chars === 1 ? t('doc.charOne') : t('doc.charMany', { n: editorStats.chars.toLocaleString('en-US') })}
      </span>
      <span class="pill pill-neutral !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] num text-[var(--text-muted)]">
        {editorStats.bytes.toLocaleString('en-US')} B
        <span class="opacity-45">·</span>
        ~{Math.round(editorStats.bytes / 4).toLocaleString('en-US')} tokens
      </span>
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
    <button type="button" class="btn" onclick={() => (adoptOpen = false)}>Cancel</button>
    <button type="button" class="btn btn-primary" disabled={adopting || adoptItems.length === 0} onclick={() => void confirmAdopt()}>
      {adopting ? 'Adopting' : 'Adopt Now'}
    </button>
  {/snippet}
</ActionSheet>
