<script lang="ts">
  import { animate } from 'motion';
  import { FolderArchive, Link2, RefreshCw } from '@lucide/svelte';
  import { tick } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import HelpItemIcon from './HelpItemIcon.svelte';
  import InfoButton from './InfoButton.svelte';
  import { postConfigureRemote, postSync, prefersReducedMotion, syncDisplayLabel, syncTooltip } from '../lib/api';
  import { HELP_TOPICS } from '../lib/helpTopics';
  import { localeState, t } from '../lib/i18n.svelte';
  import type { SyncStatus } from '../lib/types';

  interface Props {
    open: boolean;
    status: SyncStatus | null;
    onClose: () => void;
    onChange: (next: SyncStatus) => void;
    onOpenBackups?: () => void;
  }

  let { open, status, onClose, onChange, onOpenBackups }: Props = $props();
  let remoteUrl = $state('');
  let busy = $state(false);
  let feedback = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  let helpOpen = $state(false);
  let helpRendered = $state(false);
  let helpOuterEl = $state<HTMLElement | null>(null);
  let helpInnerEl = $state<HTMLElement | null>(null);
  let heightCtrl: ReturnType<typeof animate> | null = null;
  let innerCtrl: ReturnType<typeof animate> | null = null;
  let helpAnimSeq = 0;

  const syncHelp = $derived(HELP_TOPICS[localeState.resolved].sync);

  function stopHelpAnims() {
    heightCtrl?.stop();
    innerCtrl?.stop();
    heightCtrl = null;
    innerCtrl = null;
  }

  async function expandHelp() {
    const seq = ++helpAnimSeq;
    const wasRendered = helpRendered;
    const prevH = wasRendered && helpOuterEl ? helpOuterEl.getBoundingClientRect().height : 0;
    stopHelpAnims();
    helpRendered = true;
    await tick();
    if (seq !== helpAnimSeq || !helpOuterEl || !helpInnerEl) return;

    if (prefersReducedMotion()) {
      helpOuterEl.style.height = 'auto';
      helpOuterEl.style.overflow = '';
      helpInnerEl.style.opacity = '1';
      helpInnerEl.style.transform = '';
      return;
    }

    const targetH = helpInnerEl.scrollHeight;
    helpOuterEl.style.overflow = 'hidden';
    helpOuterEl.style.height = `${prevH}px`;

    innerCtrl = animate(
      helpInnerEl,
      { opacity: [wasRendered ? Number(getComputedStyle(helpInnerEl).opacity) || 0 : 0, 1], transform: ['translateY(-8px) scale(0.985)', 'translateY(0px) scale(1)'] },
      { type: 'spring', visualDuration: 0.26, bounce: 0 }
    );
    heightCtrl = animate(
      helpOuterEl,
      { height: [`${prevH}px`, `${targetH}px`] },
      { type: 'spring', visualDuration: 0.28, bounce: 0 }
    );

    try {
      await heightCtrl.finished;
    } catch {
      return;
    }
    if (seq === helpAnimSeq && helpOpen && helpOuterEl) {
      helpOuterEl.style.height = 'auto';
      helpOuterEl.style.overflow = '';
    }
  }

  async function collapseHelp() {
    const seq = ++helpAnimSeq;
    if (!helpRendered) return;
    stopHelpAnims();
    if (prefersReducedMotion() || !helpOuterEl || !helpInnerEl) {
      helpRendered = false;
      return;
    }

    const startH = helpOuterEl.getBoundingClientRect().height;
    helpOuterEl.style.overflow = 'hidden';
    helpOuterEl.style.height = `${startH}px`;

    innerCtrl = animate(
      helpInnerEl,
      { opacity: [Number(getComputedStyle(helpInnerEl).opacity) || 1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-6px) scale(0.985)'] },
      { duration: 0.16, ease: 'easeOut' }
    );
    heightCtrl = animate(
      helpOuterEl,
      { height: [`${startH}px`, '0px'] },
      { type: 'spring', visualDuration: 0.24, bounce: 0 }
    );

    try {
      await heightCtrl.finished;
    } catch {
      return;
    }
    if (seq === helpAnimSeq && !helpOpen) {
      helpRendered = false;
    }
  }

  function toggleHelp() {
    helpOpen = !helpOpen;
    if (helpOpen) {
      void expandHelp();
    } else {
      void collapseHelp();
    }
  }

  $effect(() => {
    if (open) {
      stopHelpAnims();
      feedback = null;
      helpOpen = false;
      helpRendered = false;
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
  {#snippet headerActions()}
    <InfoButton topic="sync" onToggle={toggleHelp} expanded={helpOpen} />
  {/snippet}

  <div class="min-w-0">
    {#if helpRendered}
      <div
        bind:this={helpOuterEl}
        class="w-full min-w-0 overflow-hidden"
        style="height: 0px;"
      >
        <div bind:this={helpInnerEl} class="pb-4">
          <div class="surface-soft p-4 space-y-2.5 border-[var(--border-strong)] break-words">
            <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
              {syncHelp.summary}
            </p>
            <div class="space-y-2.5">
              {#each syncHelp.items as item (item.term)}
                <div class="flex items-start gap-2.5">
                  <HelpItemIcon name={item.icon} size={16} />
                  <div class="space-y-0.5 min-w-0">
                    <div class="text-[13.5px] font-semibold text-[var(--text-primary)]">{item.term}</div>
                    <p class="text-[13.5px] text-[var(--text-secondary)] leading-relaxed m-0">{item.meaning}</p>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        </div>
      </div>
    {/if}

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

  {#if onOpenBackups}
    <div class="surface-soft p-4 flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0 flex-1 space-y-0.5">
        <div class="text-[15px] font-semibold text-[var(--text-primary)]">{t('bak.rowTitle')}</div>
        <p class="text-[13.5px] text-[var(--text-secondary)] leading-relaxed m-0">
          {t('bak.rowHint')}
        </p>
      </div>
      <button
        type="button"
        class="btn !min-w-0 !px-4 shrink-0"
        onclick={() => {
          onClose();
          onOpenBackups();
        }}
      >
        <FolderArchive size={16} strokeWidth={1.9} />
        {t('bak.openBtn')}
      </button>
    </div>
  {/if}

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
