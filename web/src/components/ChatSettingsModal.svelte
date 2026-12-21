<script lang="ts">
  import { animate } from 'motion';
  import { CornerDownLeft, ListOrdered, X } from '@lucide/svelte';
  import { onDestroy, tick } from 'svelte';
  import AgentIcon from './AgentIcon.svelte';
  import ChatMobileSheet from './ChatMobileSheet.svelte';
  import { prefersReducedMotion } from '../lib/api';
  import { chatState, saveChatPrefs } from '../lib/chatStore.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { ChatFollowUpMode, ChatProviderId } from '../lib/types';

  interface Props {
    open: boolean;
    onclose: () => void;
  }

  let { open, onclose }: Props = $props();

  const providers: { id: ChatProviderId; label: string }[] = [
    { id: 'antigravity', label: 'Antigravity' },
    { id: 'claude', label: 'Claude' },
    { id: 'codex', label: 'Codex' },
  ];

  let rendered = $state(false);
  let backdropEl = $state<HTMLElement | null>(null);
  let cardEl = $state<HTMLElement | null>(null);
  let seq = 0;
  let lastOpen = false;
  let bgCtrl: ReturnType<typeof animate> | null = null;
  let cardCtrl: ReturnType<typeof animate> | null = null;

  function modeFor(id: ChatProviderId): ChatFollowUpMode {
    return chatState.followUpByProvider[id] ?? 'queue';
  }

  function setMode(id: ChatProviderId, mode: ChatFollowUpMode) {
    chatState.followUpByProvider = { ...chatState.followUpByProvider, [id]: mode };
    saveChatPrefs();
  }

  async function animateOpen() {
    const mySeq = ++seq;
    bgCtrl?.stop();
    cardCtrl?.stop();
    rendered = true;
    await tick();
    if (mySeq !== seq || !open || !backdropEl || !cardEl) return;
    backdropEl.style.pointerEvents = '';
    cardEl.style.pointerEvents = '';
    if (prefersReducedMotion()) {
      backdropEl.style.opacity = '1';
      cardEl.style.opacity = '1';
      cardEl.style.transform = 'scale(1) translateY(0px)';
      return;
    }
    bgCtrl = animate(backdropEl, { opacity: [0, 1] }, { duration: 0.18, ease: 'easeOut' });
    cardCtrl = animate(
      cardEl,
      {
        opacity: [0, 1],
        transform: ['scale(0.95) translateY(10px)', 'scale(1) translateY(0px)'],
      },
      { type: 'spring', stiffness: 430, damping: 32, mass: 0.78 }
    );
  }

  async function animateClose() {
    const mySeq = ++seq;
    bgCtrl?.stop();
    cardCtrl?.stop();
    if (!rendered) return;
    if (prefersReducedMotion() || !backdropEl || !cardEl) {
      rendered = false;
      return;
    }
    backdropEl.style.pointerEvents = 'none';
    cardEl.style.pointerEvents = 'none';
    bgCtrl = animate(backdropEl, { opacity: [1, 0] }, { duration: 0.14, ease: 'easeIn' });
    cardCtrl = animate(
      cardEl,
      {
        opacity: [1, 0],
        transform: ['scale(1) translateY(0px)', 'scale(0.96) translateY(8px)'],
      },
      { duration: 0.14, ease: [0.32, 0, 0.67, 0] }
    );
    await cardCtrl.finished.catch(() => {});
    if (mySeq === seq && !open) {
      rendered = false;
    }
  }

  $effect(() => {
    const next = open;
    if (next && !lastOpen) {
      lastOpen = true;
      void animateOpen();
    } else if (!next && lastOpen) {
      lastOpen = false;
      void animateClose();
    }
  });

  onDestroy(() => {
    seq++;
    bgCtrl?.stop();
    cardCtrl?.stop();
  });
</script>

{#snippet body()}
  <div class="space-y-4">
    <div class="space-y-1">
      <div class="text-[14px] font-semibold text-[var(--text-primary)]">
        {t('chat.settingsFollowUpTitle')}
      </div>
      <p class="text-[13px] text-[var(--text-secondary)] leading-relaxed m-0">
        {t('chat.settingsFollowUpDesc')}
      </p>
    </div>

    <div class="space-y-2">
      {#each providers as prov (prov.id)}
        {@const current = modeFor(prov.id)}
        <div class="surface-soft p-3 flex items-center justify-between gap-3">
          <span class="flex items-center gap-2.5 min-w-0">
            <AgentIcon agent={prov.id} size={18} className="shrink-0" />
            <span class="text-[14.5px] font-medium text-[var(--text-primary)] truncate">
              {prov.label}
            </span>
          </span>

          <div class="relative grid grid-cols-2 p-0.5 rounded-full border border-[var(--border)] bg-[var(--bg-surface)] shrink-0 w-[11.5rem]">
            <span
              class="absolute top-0.5 bottom-0.5 left-0.5 w-[calc(50%-2px)] rounded-full bg-[var(--accent)] pointer-events-none transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)]"
              style="transform: translateX({current === 'steer' ? '100%' : '0%'});"
              aria-hidden="true"
            ></span>
            <button
              type="button"
              aria-pressed={current === 'queue'}
              class="relative z-10 h-8 rounded-full text-[12.5px] font-semibold border-0 bg-transparent cursor-pointer inline-flex items-center justify-center gap-1 transition-colors duration-150 {current === 'queue' ? 'text-[var(--accent-text)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
              onclick={() => setMode(prov.id, 'queue')}
            >
              <ListOrdered size={14} strokeWidth={2} class="shrink-0" />
              <span>{t('chat.followUp.queue')}</span>
            </button>
            <button
              type="button"
              aria-pressed={current === 'steer'}
              class="relative z-10 h-8 rounded-full text-[12.5px] font-semibold border-0 bg-transparent cursor-pointer inline-flex items-center justify-center gap-1 transition-colors duration-150 {current === 'steer' ? 'text-[var(--accent-text)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
              onclick={() => setMode(prov.id, 'steer')}
            >
              <CornerDownLeft size={14} strokeWidth={2} class="shrink-0" />
              <span>{t('chat.followUp.steer')}</span>
            </button>
          </div>
        </div>
      {/each}
    </div>

    <div class="grid grid-cols-1 sm:grid-cols-2 gap-2 pt-0.5">
      <div class="rounded-[14px] border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2.5 flex items-start gap-2">
        <ListOrdered size={15} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--text-secondary)]" />
        <div class="min-w-0">
          <div class="text-[12.5px] font-semibold text-[var(--text-primary)]">{t('chat.followUp.queue')}</div>
          <div class="text-[12px] text-[var(--text-muted)] leading-snug mt-0.5">{t('chat.followUp.queueDesc')}</div>
        </div>
      </div>
      <div class="rounded-[14px] border border-[var(--border)] bg-[var(--bg-canvas)] px-3 py-2.5 flex items-start gap-2">
        <CornerDownLeft size={15} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--text-secondary)]" />
        <div class="min-w-0">
          <div class="text-[12.5px] font-semibold text-[var(--text-primary)]">{t('chat.followUp.steer')}</div>
          <div class="text-[12px] text-[var(--text-muted)] leading-snug mt-0.5">{t('chat.followUp.steerDesc')}</div>
        </div>
      </div>
    </div>
  </div>
{/snippet}

<!-- Desktop modal -->
{#if rendered}
  <div
    class="hidden sm:flex fixed inset-0 z-[130] items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
    aria-label={t('chat.settings')}
  >
    <div
      bind:this={backdropEl}
      style="opacity: 0;"
      class="absolute inset-0 bg-black/45 backdrop-blur-[3px]"
      role="presentation"
      onclick={onclose}
    ></div>

    <div
      bind:this={cardEl}
      style="opacity: 0;"
      class="relative z-10 w-full max-w-[30rem] rounded-[24px] border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_28px_70px_-16px_rgba(0,0,0,0.5)] overflow-hidden will-change-[transform,opacity]"
    >
      <div class="px-5 py-3.5 border-b border-[var(--border)] flex items-center justify-between gap-2">
        <span class="text-[16px] font-semibold text-[var(--text-primary)]">{t('chat.settings')}</span>
        <button
          type="button"
          class="w-8 h-8 rounded-full flex items-center justify-center bg-transparent border-0 cursor-pointer text-[var(--text-secondary)] transition-colors hover:bg-[var(--accent-soft)] hover:text-[var(--text-primary)]"
          aria-label={t('common.close')}
          onclick={onclose}
        >
          <X size={16} strokeWidth={2} />
        </button>
      </div>
      <div class="p-5">
        {@render body()}
      </div>
    </div>
  </div>
{/if}

<!-- Mobile bottom sheet -->
<ChatMobileSheet {open} title={t('chat.settings')} {onclose}>
  <div class="p-4">
    {@render body()}
  </div>
</ChatMobileSheet>
