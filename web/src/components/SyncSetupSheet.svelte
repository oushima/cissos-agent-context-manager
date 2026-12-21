<script lang="ts">
  import { Link2, RefreshCw } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import { postConfigureRemote, postSync, syncDisplayLabel, syncTooltip } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { SyncStatus } from '../lib/types';

  interface Props {
    open: boolean;
    status: SyncStatus | null;
    onClose: () => void;
    onChange: (next: SyncStatus) => void;
  }

  let { open, status, onClose, onChange }: Props = $props();
  let remoteUrl = $state('');
  let busy = $state(false);
  let feedback = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);

  $effect(() => {
    if (open) {
      feedback = null;
    }
  });

  async function saveRemote() {
    if (!remoteUrl.trim()) {
      feedback = { kind: 'err', text: 'Paste a Git repository URL first.' };
      return;
    }
    busy = true;
    feedback = null;
    try {
      const next = await postConfigureRemote(remoteUrl.trim());
      onChange(next);
      remoteUrl = '';
      feedback = { kind: 'ok', text: 'Git remote connected. You can sync anytime.' };
    } catch (e) {
      feedback = { kind: 'err', text: e instanceof Error ? e.message : 'Could not connect remote.' };
    } finally {
      busy = false;
    }
  }

  async function runSync() {
    busy = true;
    feedback = null;
    try {
      const res = await postSync(false);
      onChange(res.status);
      feedback = {
        kind: 'ok',
        text: `Synced${res.committed ? ' · committed' : ''}${res.pushed ? ' · pushed' : ''}.`,
      };
    } catch (e) {
      feedback = { kind: 'err', text: e instanceof Error ? e.message : 'Sync failed.' };
    } finally {
      busy = false;
    }
  }
</script>

<ActionSheet
  {open}
  title={t('sync.sheetTitle')}
  subtitle={syncTooltip(status?.label)}
  onClose={onClose}
>
  <div class="surface-soft p-4 flex items-center justify-between gap-3">
    <div class="min-w-0">
      <div class="print-label">{t('sync.currentStatus')}</div>
      <div class="text-[15px] font-semibold mt-0.5">{syncDisplayLabel(status?.label)}</div>
      {#if status?.remote}
        <div class="text-[13px] text-[var(--text-muted)] mono mt-0.5 truncate">
          Remote: {status.remote}{status.branch ? ` · ${status.branch}` : ''}
        </div>
      {/if}
    </div>
    <span class="pill shrink-0 {status?.label === 'synced' ? 'pill-ok' : status?.label === 'conflict' ? 'pill-err' : status?.label === 'local' || !status ? 'pill-neutral' : 'pill-warn'}">
      {syncDisplayLabel(status?.label)}
    </span>
  </div>

  <form
    class="space-y-2.5"
    onsubmit={(e) => {
      e.preventDefault();
      void saveRemote();
    }}
  >
    <label class="block space-y-1.5">
      <span class="print-label">{status?.has_remote ? t('sync.updateLabel') : t('sync.connectLabel')}</span>
      <input
        type="text"
        class="h-[var(--h-control)] px-4 w-full"
        placeholder="https://github.com/you/cissos-store.git"
        bind:value={remoteUrl}
        aria-label="Git remote URL"
      />
    </label>
    <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
      {t('sync.connectHelp')}
    </p>
  </form>

  {#if feedback}
    <div class="text-[14px] font-medium {feedback.kind === 'ok' ? 'text-[var(--ok)]' : 'text-[var(--err)]'}">
      {feedback.text}
    </div>
  {/if}

  {#snippet footer()}
    {#if status?.has_remote}
      <button type="button" class="btn" disabled={busy} onclick={() => void runSync()}>
        <RefreshCw size={17} strokeWidth={1.9} />
        {busy ? t('sync.syncing') : t('sync.syncNow')}
      </button>
    {/if}
    <button type="button" class="btn btn-primary" disabled={busy} onclick={() => void saveRemote()}>
      <Link2 size={17} strokeWidth={1.9} />
      {busy ? t('sync.saving') : status?.has_remote ? t('sync.updateBtn') : t('sync.connectBtn')}
    </button>
  {/snippet}
</ActionSheet>
