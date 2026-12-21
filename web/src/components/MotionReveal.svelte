<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick, type Snippet } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    loading: boolean;
    /** Optional key that triggers a subtle content swap when it changes while not loading. */
    contentKey?: string | number | null;
    className?: string;
    onReveal?: (contentEl: HTMLElement) => void;
    skeleton: Snippet;
    children: Snippet;
  }

  let {
    loading,
    contentKey = null,
    className = '',
    onReveal,
    skeleton,
    children,
  }: Props = $props();

  // Which layer(s) are currently mounted in the DOM.
  let showSkeleton = $state(false);
  let showContent = $state(false);
  let transitioning = $state(false);
  let exitingLayer = $state<'skeleton' | 'content' | null>(null);

  let outerEl = $state<HTMLElement | null>(null);
  let skeletonEl = $state<HTMLElement | null>(null);
  let contentEl = $state<HTMLElement | null>(null);

  let prevLoading: boolean | null = null;
  let prevKey: string | number | null = null;
  let seq = 0;
  let activeAnims: Array<ReturnType<typeof animate>> = [];

  function stopAnims() {
    for (const a of activeAnims) a.stop();
    activeAnims = [];
  }

  function clearOuterSize() {
    if (!outerEl) return;
    outerEl.style.height = '';
    outerEl.style.overflow = '';
  }

  function resetLayerStyles(el: HTMLElement | null) {
    if (!el) return;
    el.style.opacity = '';
    el.style.transform = '';
    el.style.willChange = '';
  }

  async function runSwap(toLoading: boolean) {
    const mySeq = ++seq;
    stopAnims();

    if (prefersReducedMotion()) {
      transitioning = false;
      exitingLayer = null;
      showSkeleton = toLoading;
      showContent = !toLoading;
      clearOuterSize();
      await tick();
      if (mySeq !== seq) return;
      resetLayerStyles(skeletonEl);
      resetLayerStyles(contentEl);
      if (!toLoading && contentEl) onReveal?.(contentEl);
      return;
    }

    // Measure current container height before swapping so we can spring-morph smoothly.
    const fromEl = toLoading ? contentEl : skeletonEl;
    const fromH = fromEl?.offsetHeight ?? outerEl?.offsetHeight ?? 0;

    // Lock outer height and mount both layers temporarily so there is zero layout jump.
    if (outerEl && fromH > 0) {
      outerEl.style.height = `${fromH}px`;
      outerEl.style.overflow = 'hidden';
    }

    exitingLayer = toLoading ? 'content' : 'skeleton';
    transitioning = true;
    showSkeleton = true;
    showContent = true;
    await tick();
    if (mySeq !== seq) return;

    const exitEl = toLoading ? contentEl : skeletonEl;
    const enterEl = toLoading ? skeletonEl : contentEl;

    if (exitEl) {
      exitEl.style.willChange = 'opacity, transform';
      activeAnims.push(
        animate(
          exitEl,
          {
            opacity: [1, 0],
            transform: toLoading
              ? ['translateY(0px) scale(1)', 'translateY(4px) scale(0.996)']
              : ['translateY(0px) scale(1)', 'translateY(-8px) scale(0.992)'],
          },
          { duration: toLoading ? 0.16 : 0.24, ease: [0.22, 1, 0.36, 1] }
        )
      );
    }

    if (enterEl) {
      enterEl.style.opacity = '0';
      enterEl.style.willChange = 'opacity, transform';
      activeAnims.push(
        animate(
          enterEl,
          {
            opacity: [0, 1],
            transform: toLoading
              ? ['translateY(6px) scale(0.996)', 'translateY(0px) scale(1)']
              : ['translateY(12px) scale(0.992)', 'translateY(0px) scale(1)'],
          },
          toLoading
            ? { duration: 0.2, ease: [0.22, 1, 0.36, 1] }
            : { type: 'spring', stiffness: 360, damping: 34, mass: 0.9, delay: 0.04 }
        )
      );
    }

    if (!toLoading && enterEl) {
      onReveal?.(enterEl);
    }

    const toH = enterEl?.offsetHeight ?? fromH;
    let heightCtrl: ReturnType<typeof animate> | null = null;
    if (outerEl && fromH > 0 && toH > 0 && Math.abs(toH - fromH) > 2) {
      heightCtrl = animate(
        outerEl,
        { height: [`${fromH}px`, `${toH}px`] },
        { type: 'spring', stiffness: 340, damping: 36, mass: 0.92 }
      );
      activeAnims.push(heightCtrl);
    } else if (outerEl) {
      clearOuterSize();
    }

    const settledAnims = [...activeAnims];
    await Promise.all(settledAnims.map((a) => a.finished.catch(() => {})));
    if (mySeq !== seq) return;

    showSkeleton = toLoading;
    showContent = !toLoading;
    exitingLayer = null;
    transitioning = false;
    clearOuterSize();
    await tick();
    if (mySeq !== seq) return;
    resetLayerStyles(skeletonEl);
    resetLayerStyles(contentEl);
  }

  async function runKeyRefresh() {
    const mySeq = ++seq;
    if (!contentEl || prefersReducedMotion()) {
      if (contentEl) onReveal?.(contentEl);
      return;
    }
    stopAnims();
    contentEl.style.willChange = 'opacity, transform';
    const ctrl = animate(
      contentEl,
      { opacity: [0.65, 1], transform: ['translateY(6px) scale(0.996)', 'translateY(0px) scale(1)'] },
      { type: 'spring', stiffness: 400, damping: 36, mass: 0.85 }
    );
    activeAnims.push(ctrl);
    onReveal?.(contentEl);
    await ctrl.finished.catch(() => {});
    if (mySeq === seq) resetLayerStyles(contentEl);
  }

  $effect(() => {
    const isLoading = loading;
    const key = contentKey;

    if (prevLoading === null) {
      prevLoading = isLoading;
      prevKey = key;
      showSkeleton = isLoading;
      showContent = !isLoading;
      if (!isLoading) {
        void tick().then(() => {
          if (contentEl && !prefersReducedMotion()) {
            onReveal?.(contentEl);
          }
        });
      }
      return;
    }

    if (isLoading !== prevLoading) {
      prevLoading = isLoading;
      prevKey = key;
      void runSwap(isLoading);
      return;
    }

    if (!isLoading && key !== prevKey) {
      prevKey = key;
      void runKeyRefresh();
    }
  });

  onMount(() => {
    return () => {
      seq += 1;
      stopAnims();
    };
  });
</script>

<div bind:this={outerEl} class="relative w-full min-w-0 {className}">
  {#if showSkeleton}
    <div
      bind:this={skeletonEl}
      class="w-full min-w-0 {transitioning && exitingLayer === 'skeleton' ? 'absolute inset-x-0 top-0 z-10 pointer-events-none' : ''}"
      aria-hidden={!loading}
    >
      {@render skeleton()}
    </div>
  {/if}

  {#if showContent}
    <div
      bind:this={contentEl}
      class="w-full min-w-0 {transitioning && exitingLayer === 'content' ? 'absolute inset-x-0 top-0 z-10 pointer-events-none' : ''}"
      aria-hidden={loading}
    >
      {@render children()}
    </div>
  {/if}
</div>
