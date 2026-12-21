<script lang="ts">
  import { animate } from 'motion';
  import { AlertCircle, Check, Info, X } from '@lucide/svelte';
  import { tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    message: { kind: 'ok' | 'info' | 'warn' | 'err'; text: string } | null;
    onDismiss?: () => void;
    className?: string;
    padClass?: string;
  }

  let { message, onDismiss, className = '', padClass = 'py-0.5' }: Props = $props();
  let rendered = $state(false);
  let shown = $state<{ kind: 'ok' | 'info' | 'warn' | 'err'; text: string } | null>(null);
  let closing = false;
  let outerEl = $state<HTMLElement | null>(null);
  let innerEl = $state<HTMLElement | null>(null);

  async function pushIn(next: { kind: 'ok' | 'info' | 'warn' | 'err'; text: string }) {
    closing = false;
    shown = next;
    rendered = true;
    await tick();
    if (!outerEl || !innerEl) return;
    if (prefersReducedMotion()) {
      outerEl.style.height = 'auto';
      outerEl.style.opacity = '1';
      return;
    }
    const targetH = innerEl.offsetHeight;
    outerEl.style.overflow = 'hidden';
    animate(
      innerEl,
      { opacity: [0, 1], transform: ['translateY(-8px) scale(0.985)', 'translateY(0px) scale(1)'] },
      { type: 'spring', stiffness: 380, damping: 36, mass: 0.9 }
    );
    const ctrl = animate(
      outerEl,
      { height: ['0px', `${targetH}px`] },
      { type: 'spring', stiffness: 380, damping: 36, mass: 0.9 }
    );
    ctrl.finished
      .then(() => {
        if (outerEl && !closing) {
          outerEl.style.height = 'auto';
          outerEl.style.overflow = '';
        }
      })
      .catch(() => {});
  }

  async function pullOut() {
    if (!rendered || closing) return;
    if (prefersReducedMotion() || !outerEl || !innerEl) {
      rendered = false;
      shown = null;
      return;
    }
    closing = true;
    const startH = outerEl.offsetHeight;
    outerEl.style.overflow = 'hidden';
    animate(
      innerEl,
      { opacity: [1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-8px) scale(0.985)'] },
      { duration: 0.16, ease: 'easeIn' }
    );
    const ctrl = animate(
      outerEl,
      { height: [`${startH}px`, '0px'] },
      { type: 'spring', visualDuration: 0.22, bounce: 0 }
    );
    await ctrl.finished.catch(() => {});
    if (closing) {
      rendered = false;
      shown = null;
      closing = false;
    }
  }

  $effect(() => {
    const msg = message;
    if (msg) {
      if (!rendered) {
        void pushIn(msg);
      } else {
        closing = false;
        shown = msg;
        if (innerEl && !prefersReducedMotion()) {
          animate(innerEl, { opacity: [0.5, 1] }, { duration: 0.16, ease: 'easeOut' });
        }
      }
    } else if (rendered) {
      void pullOut();
    }
  });
</script>

{#if rendered && shown}
  <div bind:this={outerEl} class="w-full {className}" style="height: 0px;">
    <div bind:this={innerEl} class={padClass}>
      <div
        class="rounded-full border px-4 py-2.5 text-[14px] font-medium flex items-center justify-between gap-3 {shown.kind === 'ok'
          ? 'text-[var(--ok)] border-[var(--ok)] bg-[var(--ok-soft)]'
          : shown.kind === 'info'
            ? 'text-[var(--info)] border-[var(--info)] bg-[var(--info-soft)]'
            : shown.kind === 'warn'
              ? 'text-[var(--warn)] border-[var(--warn)] bg-[var(--warn-soft)]'
              : 'text-[var(--err)] border-[var(--err)] bg-[var(--err-soft)]'}"
        role="status"
      >
        <div class="flex items-center gap-2.5 min-w-0">
          {#if shown.kind === 'ok'}
            <Check size={17} strokeWidth={2.2} class="shrink-0" />
          {:else if shown.kind === 'info'}
            <Info size={17} strokeWidth={2} class="shrink-0" />
          {:else}
            <AlertCircle size={17} strokeWidth={2} class="shrink-0" />
          {/if}
          <span class="min-w-0 break-words">{shown.text}</span>
        </div>
        {#if onDismiss}
          <button
            type="button"
            class="w-7 h-7 rounded-full flex items-center justify-center shrink-0 border-0 bg-transparent text-current opacity-70 hover:opacity-100 hover:bg-black/5 dark:hover:bg-white/10 cursor-pointer transition-opacity"
            aria-label="Dismiss"
            onclick={onDismiss}
          >
            <X size={16} strokeWidth={2} />
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}
