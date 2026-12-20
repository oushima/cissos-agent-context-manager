<script lang="ts">
  import type { SyncStatus } from '../lib/types';
  import MorphTabs from './MorphTabs.svelte';
  import {
    getStoreFile,
    postSync,
    previewMarkdown,
    putStoreFile,
    syncDisplayLabel,
    syncTooltip,
  } from '../lib/api';

  interface Props {
    files: string[];
    syncStatus: SyncStatus | null;
    onSyncChange: (status: SyncStatus) => void;
    onSaved: () => void;
  }

  let { files, syncStatus, onSyncChange, onSaved }: Props = $props();
  let activePath = $state<string>('rules/default.md');
  let content = $state<string>('');
  let previewHtml = $state<string>('');
  let saving = $state(false);
  let syncing = $state(false);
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

<div class="grid gap-5 lg:grid-cols-[260px_1fr]">
  <aside class="surface p-4 h-fit space-y-3 {mobilePane === 'files' ? 'block' : 'hidden md:block'}">
    <div class="flex items-center justify-between gap-2">
      <span class="print-label">Central Store</span>
      <button
        class="btn btn-sm btn-primary"
        onclick={() => {
          activePath = 'rules/new-rule.md';
          content = '---\nid: new-rule\ndescription: New rule\nscope: global\nload_mode: always_on\npriority: 100\n---\nWrite your rule here.\n';
          void refreshPreview(content);
        }}
      >New Rule</button>
    </div>

    {#if files.length === 0}
      <div class="surface-soft p-4 text-[14px] text-[var(--text-secondary)] leading-relaxed">
        No files in central store yet. Tap New Rule or run <span class="mono">cissos adopt --apply</span>.
      </div>
    {:else}
      <div class="space-y-1.5">
        {#each files as f (f)}
          <button
            class="w-full h-10 text-left px-3.5 rounded-full text-[13px] mono truncate border cursor-pointer transition-colors {activePath === f
              ? 'bg-[var(--ht-cyan-soft)] border-[var(--ht-cyan)] text-[var(--ok)] font-semibold'
              : 'border-transparent hover:bg-[var(--bg-subtle)] text-[var(--text-secondary)]'}"
            onclick={() => openFile(f)}
          >{f}</button>
        {/each}
      </div>
    {/if}
  </aside>

  <section class="surface overflow-hidden flex flex-col {mobilePane === 'files' ? 'hidden md:flex' : 'flex'}">
    <div class="px-4 sm:px-5 py-3.5 border-b border-[var(--border)] bg-[var(--bg-card-tint)] flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-2.5 min-w-0 flex-1">
        <input
          type="text"
          class="mono h-[var(--h-control)] px-4 w-full sm:w-64 max-w-full"
          bind:value={activePath}
          placeholder="rules/example.md"
          aria-label="Store file path"
        />
        <span class="pill {syncPillClass}" title={syncTooltip(syncStatus?.label)}>
          <span class="swatch-dot !w-1.5 !h-1.5" style="background: currentColor;"></span>
          {syncDisplayLabel(syncStatus?.label)}
        </span>
      </div>
      <div class="flex items-center gap-2 shrink-0">
        <button class="btn" disabled={syncing} onclick={runSync}>
          {syncing ? 'Syncing' : 'Sync Git'}
        </button>
        <button class="btn btn-primary" disabled={saving} onclick={saveLocal}>
          {saving ? 'Saving' : 'Save Local'}
        </button>
      </div>
    </div>

    {#if notice}
      <div class="px-5 py-2.5 text-[14px] font-medium border-b border-[var(--border)] {notice.kind === 'ok' ? 'text-[var(--ok)] bg-[var(--ht-cyan-soft)]' : 'text-[var(--err)] bg-[var(--ht-pink-soft)]'}">
        {notice.text}
      </div>
    {/if}

    <div class="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[var(--border)] min-h-[380px] md:min-h-[440px]">
      <div class="flex flex-col {mobilePane === 'preview' ? 'hidden md:flex' : 'flex'}">
        <div class="px-4 py-2 print-label border-b border-[var(--border)]">
          Markdown Source (LF)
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
        <div class="px-4 py-2 print-label border-b border-[var(--border)]">
          Sanitized Preview
        </div>
        <div class="p-4 md:p-5 md-preview overflow-auto min-h-[340px] md:min-h-[380px]">
          {#if previewHtml}
            <!-- HTML is rendered server-side by pulldown-cmark and sanitized by ammonia::clean -->
            {@html previewHtml}
          {:else}
            <p class="text-[15px] text-[var(--text-muted)] m-0">Preview appears here as you type.</p>
          {/if}
        </div>
      </div>
    </div>
  </section>
</div>
