<script lang="ts">
  import { animate } from 'motion';
  import { AlertCircle, CheckCircle2, ChevronRight, LoaderCircle, Wrench } from '@lucide/svelte';
  import { onDestroy, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  export interface ToolCallRow {
    id: string;
    name: string;
    summary: string;
    done: boolean;
    ok: boolean;
  }

  interface Props {
    tools: ToolCallRow[];
    label: string;
    open?: boolean;
  }

  let { tools, label, open = $bindable(false) }: Props = $props();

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

  function revealRow(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { transform: ['translateY(4px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 460, damping: 32, mass: 0.7 }
      );
    }
    return {};
  }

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
        bodyEl.style.height = `${targetH}px`;
        return;
      }
      hCtrl = animate(
        bodyEl,
        { height: [`${fromH}px`, `${targetH}px`] },
        { type: 'spring', stiffness: 440, damping: 34, mass: 0.72 }
      );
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
    opCtrl = animate(
      bodyEl,
      { opacity: [fromOp, 1] },
      { duration: 0.2, ease: 'easeOut' }
    );
    void opCtrl.finished.catch(() => {}).then(() => {
      if (mySeq === seq && open && bodyEl) {
        bodyEl.style.opacity = '1';
      }
    });
    void hCtrl.finished.catch(() => {}).then(() => {
      if (mySeq === seq && open && bodyEl) {
        bodyEl.style.height = 'auto';
      }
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
    disconnectRo();
    hCtrl?.stop();
    opCtrl?.stop();
  });
</script>

<div class="surface-soft overflow-hidden">
  <button
    type="button"
    class="w-full px-3.5 py-2.5 flex items-center justify-between gap-2 text-left bg-transparent border-0 cursor-pointer text-[13px] font-medium text-[var(--text-secondary)] transition-colors duration-150 hover:bg-[var(--accent-soft)] hover:text-[var(--text-primary)]"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <span class="flex items-center gap-2">
      <Wrench size={15} strokeWidth={1.9} />
      <span>{label}</span>
    </span>
    <ChevronRight
      size={16}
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
      <div bind:this={innerEl} class="border-t border-[var(--border)] divide-y divide-[var(--border)]">
        {#each tools as tc (tc.id)}
          <div use:revealRow class="px-3.5 py-2.5 text-[12.5px] flex items-start gap-2">
            {#if !tc.done}
              <LoaderCircle size={15} strokeWidth={2} class="animate-spin shrink-0 mt-0.5 text-[var(--info)]" />
            {:else if tc.ok}
              <CheckCircle2 size={15} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--ok)]" />
            {:else}
              <AlertCircle size={15} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--err)]" />
            {/if}
            <div class="min-w-0">
              <div class="mono font-semibold text-[var(--text-primary)] truncate">{tc.name}</div>
              {#if tc.summary}
                <div class="mono text-[11.5px] text-[var(--text-muted)] break-all line-clamp-2 mt-0.5">{tc.summary}</div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>
