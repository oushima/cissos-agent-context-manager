<script lang="ts">
  import { animate } from 'motion';
  import { X } from '@lucide/svelte';
  import { onDestroy, tick, type Snippet } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    open: boolean;
    title: string;
    onclose: () => void;
    breakpoint?: 'sm' | 'md';
    headerAction?: Snippet;
    children: Snippet;
  }

  let { open, title, onclose, breakpoint = 'sm', headerAction, children }: Props = $props();

  let rendered = $state(false);
  let backdropEl = $state<HTMLElement | null>(null);
  let sheetEl = $state<HTMLElement | null>(null);
  let seq = 0;
  let lastOpen = false;
  let bgCtrl: ReturnType<typeof animate> | null = null;
  let sheetCtrl: ReturnType<typeof animate> | null = null;

  async function animateOpen() {
    const mySeq = ++seq;
    bgCtrl?.stop();
    sheetCtrl?.stop();
    rendered = true;
    await tick();
    if (mySeq !== seq || !open || !backdropEl || !sheetEl) return;
    backdropEl.style.pointerEvents = '';
    sheetEl.style.pointerEvents = '';
    if (prefersReducedMotion()) {
      backdropEl.style.opacity = '1';
      sheetEl.style.opacity = '1';
      sheetEl.style.transform = 'translate3d(0, 0px, 0)';
      return;
    }
    bgCtrl = animate(backdropEl, { opacity: [0, 1] }, { duration: 0.2, ease: 'easeOut' });
    sheetCtrl = animate(
      sheetEl,
      { opacity: [0.85, 1], transform: ['translate3d(0, 100%, 0)', 'translate3d(0, 0%, 0)'] },
      { type: 'spring', stiffness: 420, damping: 36, mass: 0.82 }
    );
  }

  async function animateClose() {
    const mySeq = ++seq;
    bgCtrl?.stop();
    sheetCtrl?.stop();
    if (!rendered) return;
    if (prefersReducedMotion() || !backdropEl || !sheetEl) {
      rendered = false;
      return;
    }
    backdropEl.style.pointerEvents = 'none';
    sheetEl.style.pointerEvents = 'none';
    bgCtrl = animate(backdropEl, { opacity: [1, 0] }, { duration: 0.16, ease: 'easeIn' });
    sheetCtrl = animate(
      sheetEl,
      { opacity: [1, 0.85], transform: ['translate3d(0, 0%, 0)', 'translate3d(0, 100%, 0)'] },
      { duration: 0.18, ease: [0.32, 0, 0.67, 0] }
    );
    await sheetCtrl.finished.catch(() => {});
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
    sheetCtrl?.stop();
  });
</script>

{#if rendered}
  <div
    class="fixed inset-0 z-[125] flex items-end justify-center {breakpoint === 'md' ? 'md:hidden' : 'sm:hidden'}"
    role="dialog"
    aria-modal="true"
    aria-label={title}
  >
    <div
      bind:this={backdropEl}
      style="opacity: 0;"
      class="absolute inset-0 bg-black/40 backdrop-blur-[2px]"
      role="presentation"
      onclick={onclose}
    ></div>

    <div
      bind:this={sheetEl}
      style="opacity: 0; transform: translate3d(0, 100%, 0); padding-bottom: max(12px, env(safe-area-inset-bottom, 0px));"
      class="relative z-10 w-full max-h-[82dvh] flex flex-col rounded-t-[26px] border-t border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_-18px_50px_-14px_rgba(0,0,0,0.45)] overflow-hidden will-change-[transform,opacity]"
    >
      <div class="pt-2.5 pb-1 flex justify-center shrink-0" aria-hidden="true">
        <span class="w-10 h-1 rounded-full bg-[var(--border-strong)]"></span>
      </div>

      <div class="px-4 py-2.5 border-b border-[var(--border)] flex items-center justify-between gap-2 shrink-0">
        <span class="text-[16px] font-semibold text-[var(--text-primary)] truncate">{title}</span>
        <div class="flex items-center gap-1 shrink-0">
          {#if headerAction}
            {@render headerAction()}
          {/if}
          <button
            type="button"
            class="w-9 h-9 rounded-full flex items-center justify-center bg-[var(--bg-canvas)] border border-[var(--border)] cursor-pointer text-[var(--text-secondary)]"
            aria-label={t('common.close')}
            onclick={onclose}
          >
            <X size={16} strokeWidth={2} />
          </button>
        </div>
      </div>

      <div class="overflow-y-auto overscroll-contain min-h-0 flex-1">
        {@render children()}
      </div>
    </div>
  </div>
{/if}
