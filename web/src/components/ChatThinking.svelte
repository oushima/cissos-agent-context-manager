<script lang="ts">
  import { animate } from 'motion';
  import { ChevronRight, LoaderCircle } from '@lucide/svelte';
  import { onDestroy, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    thinking: string;
    label: string;
    active?: boolean;
  }

  let { thinking, label, active = false }: Props = $props();

  let open = $state(false);
  let rendered = $state(false);
  let bodyEl = $state<HTMLElement | null>(null);
  let innerEl = $state<HTMLElement | null>(null);
  let hCtrl: ReturnType<typeof animate> | null = null;
  let opCtrl: ReturnType<typeof animate> | null = null;
  let ro: ResizeObserver | null = null;
  let roPrimed = false;
  let seq = 0;
  let lastOpen = false;
  let lastTargetH = 0;

  function disconnectRo() {
    ro?.disconnect();
    ro = null;
    roPrimed = false;
  }

  function observeInner() {
    disconnectRo();
    if (!innerEl || !bodyEl) return;
    roPrimed = false;
    ro = new ResizeObserver(() => {
      if (!roPrimed) {
        roPrimed = true;
        return;
      }
      if (!open || !rendered || !bodyEl || !innerEl) return;
      const targetH = innerEl.scrollHeight;
      if (Math.abs(targetH - lastTargetH) < 1) return;
      const fromH = bodyEl.getBoundingClientRect().height || lastTargetH;
      lastTargetH = targetH;
      hCtrl?.stop();
      if (prefersReducedMotion()) {
        bodyEl.style.height = 'auto';
        return;
      }
      hCtrl = animate(
        bodyEl,
        { height: [`${fromH}px`, `${targetH}px`] },
        { type: 'spring', stiffness: 440, damping: 34, mass: 0.72 }
      );
      void hCtrl.finished.catch(() => {}).then(() => {
        if (open && bodyEl) bodyEl.style.height = 'auto';
      });
    });
    ro.observe(innerEl);
  }

  async function animateOpen() {
    const mySeq = ++seq;
    const wasRendered = rendered;
    const fromH = wasRendered && bodyEl ? bodyEl.getBoundingClientRect().height : 0;
    const fromOp = wasRendered && bodyEl ? Number(getComputedStyle(bodyEl).opacity) || 0 : 0;
    hCtrl?.stop();
    opCtrl?.stop();
    rendered = true;
    await tick();
    if (mySeq !== seq || !open || !bodyEl || !innerEl) return;
    const targetH = innerEl.scrollHeight;
    lastTargetH = targetH;
    observeInner();
    if (prefersReducedMotion()) {
      bodyEl.style.height = 'auto';
      bodyEl.style.opacity = '1';
      return;
    }
    bodyEl.style.height = `${fromH}px`;
    bodyEl.style.opacity = `${fromOp}`;
    hCtrl = animate(
      bodyEl,
      { height: [`${fromH}px`, `${targetH}px`] },
      { type: 'spring', stiffness: 420, damping: 34, mass: 0.76 }
    );
    opCtrl = animate(bodyEl, { opacity: [fromOp, 1] }, { duration: 0.18, ease: 'easeOut' });
    void opCtrl.finished.catch(() => {}).then(() => {
      if (mySeq === seq && open && bodyEl) bodyEl.style.opacity = '1';
    });
    void hCtrl.finished.catch(() => {}).then(() => {
      if (mySeq === seq && open && bodyEl) bodyEl.style.height = 'auto';
    });
  }

  async function animateClose() {
    const mySeq = ++seq;
    disconnectRo();
    hCtrl?.stop();
    opCtrl?.stop();
    if (!rendered) return;
    if (prefersReducedMotion() || !bodyEl) {
      rendered = false;
      lastTargetH = 0;
      return;
    }
    const fromH = bodyEl.getBoundingClientRect().height;
    const fromOp = Number(getComputedStyle(bodyEl).opacity);
    lastTargetH = 0;
    bodyEl.style.height = `${fromH}px`;
    hCtrl = animate(
      bodyEl,
      { height: [`${fromH}px`, '0px'] },
      { type: 'spring', stiffness: 460, damping: 38, mass: 0.74 }
    );
    opCtrl = animate(
      bodyEl,
      { opacity: [Number.isFinite(fromOp) ? fromOp : 1, 0] },
      { duration: 0.14, ease: 'easeIn' }
    );
    await hCtrl.finished.catch(() => {});
    if (mySeq === seq && !open) rendered = false;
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
    disconnectRo();
    hCtrl?.stop();
    opCtrl?.stop();
  });
</script>

<div class="space-y-1">
  {#if thinking}
    <button
      type="button"
      class="inline-flex items-center gap-1.5 px-1 py-0.5 rounded-[8px] bg-transparent border-0 cursor-pointer text-[13.5px] font-medium text-[var(--text-muted)] transition-colors duration-150 hover:text-[var(--text-primary)]"
      aria-expanded={open}
      onclick={() => (open = !open)}
    >
      {#if active}
        <LoaderCircle size={15} strokeWidth={2.1} class="animate-spin shrink-0 text-[var(--info)]" />
      {/if}
      <span>{label}</span>
      <ChevronRight
        size={15}
        strokeWidth={2}
        class="shrink-0 transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)] {open ? 'rotate-90' : ''}"
      />
    </button>
    {#if rendered}
      <div
        bind:this={bodyEl}
        style="height: 0px; opacity: 0;"
        class="overflow-hidden will-change-[height,opacity]"
      >
        <div
          bind:this={innerEl}
          class="pl-3 border-l-2 border-[var(--border)] text-[13.5px] leading-relaxed text-[var(--text-secondary)] whitespace-pre-wrap break-words max-h-60 overflow-y-auto"
        >
          {thinking}
        </div>
      </div>
    {/if}
  {:else if active}
    <div class="inline-flex items-center gap-2 px-1 py-0.5 text-[13.5px] font-medium text-[var(--text-muted)]">
      <LoaderCircle size={15} strokeWidth={2.1} class="animate-spin shrink-0" />
      <span>{label}</span>
    </div>
  {/if}
</div>
