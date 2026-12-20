<script lang="ts">
  import { animate, type AnimationPlaybackControls } from 'motion';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';
  import type { ViewId } from '../lib/types';

  interface Props {
    value: ViewId;
    onchange: (id: ViewId) => void;
    errorCount?: number;
  }

  let { value, onchange, errorCount = 0 }: Props = $props();
  let trackEl = $state<HTMLElement | null>(null);
  let pillEl = $state<HTMLElement | null>(null);
  let btnEls: Record<string, HTMLButtonElement | undefined> = {};
  let ready = false;
  let dragging = $state(false);
  let hoverId = $state<ViewId | null>(null);
  let pendingId = $state<ViewId | null>(null);
  let activePointerId: number | null = null;
  let activeAnim: AnimationPlaybackControls | null = null;
  let handledByPointer = false;
  let grabOffset = 0;
  let lastSnappedId: ViewId | null = null;

  const tabs: { id: ViewId; label: string }[] = [
    { id: 'flow', label: 'Flow' },
    { id: 'parity', label: 'Parity' },
    { id: 'editor', label: 'Editor' },
    { id: 'graph', label: 'Graph' },
  ];

  // Keep visual selection locked on target across release until parent `value` catches up (zero flash).
  const visualActive = $derived(dragging && hoverId ? hoverId : (pendingId ?? value));

  function cancelAnim() {
    if (activeAnim) {
      activeAnim.stop();
      activeAnim = null;
    }
  }

  function metricsFor(clientX: number): { id: ViewId; x: number; w: number } | null {
    if (!trackEl) return null;
    const rect = trackEl.getBoundingClientRect();
    const first = btnEls[tabs[0].id];
    const last = btnEls[tabs[tabs.length - 1].id];
    if (!first || !last) return null;

    const minX = first.offsetLeft;
    const maxX = last.offsetLeft;
    const w = first.offsetWidth;
    const localX = clientX - rect.left - grabOffset;
    const x = Math.max(minX, Math.min(maxX, localX));

    // Select whichever tab center the pill center is closest to.
    const pillCenter = x + w / 2;
    let bestId = tabs[0].id;
    let bestDist = Infinity;
    for (const tab of tabs) {
      const btn = btnEls[tab.id];
      if (!btn) continue;
      const center = btn.offsetLeft + btn.offsetWidth / 2;
      const dist = Math.abs(pillCenter - center);
      if (dist < bestDist) {
        bestDist = dist;
        bestId = tab.id;
      }
    }
    return { id: bestId, x, w };
  }

  function snapPill(targetId: ViewId, immediate = false) {
    const active = btnEls[targetId];
    if (!active || !pillEl || !trackEl) return;
    cancelAnim();
    lastSnappedId = targetId;
    const x = active.offsetLeft;
    const w = active.offsetWidth;
    pillEl.style.width = `${w}px`;
    pillEl.style.opacity = '1';
    if (immediate || prefersReducedMotion()) {
      pillEl.style.transform = `translate3d(${x}px, 0, 0)`;
      return;
    }
    activeAnim = animate(
      pillEl,
      { transform: `translate3d(${x}px, 0, 0)` },
      { type: 'spring', stiffness: 440, damping: 44, mass: 1 }
    );
  }

  async function syncPillImmediate() {
    await tick();
    snapPill(pendingId ?? value, true);
  }

  function onPointerDown(e: PointerEvent) {
    if (!trackEl || !pillEl) return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;

    // Stop any in-flight spring so motion never fights the finger!
    cancelAnim();

    activePointerId = e.pointerId;
    handledByPointer = true;
    dragging = true;
    hoverId = value;
    trackEl.setPointerCapture?.(e.pointerId);

    const rect = trackEl.getBoundingClientRect();
    const activeBtn = btnEls[value];
    const currentLeft = activeBtn ? activeBtn.offsetLeft : 6;
    const btnW = activeBtn ? activeBtn.offsetWidth : (rect.width - 12) / tabs.length;
    const fingerLocalX = e.clientX - rect.left;

    // If finger pressed ON the active pill, grab it naturally; otherwise snap pill center under finger.
    if (fingerLocalX >= currentLeft && fingerLocalX <= currentLeft + btnW) {
      grabOffset = fingerLocalX - currentLeft;
    } else {
      grabOffset = btnW / 2;
      const hit = metricsFor(e.clientX);
      if (hit) {
        hoverId = hit.id;
        pillEl.style.width = `${hit.w}px`;
        pillEl.style.opacity = '1';
        pillEl.style.transform = `translate3d(${hit.x}px, 0, 0)`;
      }
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragging || activePointerId !== e.pointerId || !pillEl) return;
    const hit = metricsFor(e.clientX);
    if (!hit) return;
    pillEl.style.width = `${hit.w}px`;
    pillEl.style.transform = `translate3d(${hit.x}px, 0, 0)`;
    if (hit.id !== hoverId) {
      hoverId = hit.id;
    }
  }

  function finishDrag(e: PointerEvent, commit: boolean) {
    if (activePointerId !== e.pointerId) return;
    trackEl?.releasePointerCapture?.(e.pointerId);
    const hit = metricsFor(e.clientX);
    const target = commit ? (hit?.id ?? hoverId ?? value) : value;
    // Lock visualActive to `target` BEFORE clearing dragging so text/icon color never flashes back.
    pendingId = target !== value ? target : null;
    activePointerId = null;
    dragging = false;
    hoverId = null;
    setTimeout(() => {
      handledByPointer = false;
    }, 0);
    // Start the single snap spring synchronously in the same frame — zero tick delay, zero double-fire.
    snapPill(target, false);
    if (commit && target !== value) {
      onchange(target);
    }
  }

  $effect(() => {
    const current = value;
    if (pendingId === current) {
      pendingId = null;
    }
    if (ready && !dragging && current !== lastSnappedId && pendingId === null) {
      snapPill(current, false);
    }
  });

  onMount(() => {
    ready = true;
    void syncPillImmediate();
    const ro = new ResizeObserver(() => {
      if (!dragging) snapPill(pendingId ?? value, true);
    });
    if (trackEl) ro.observe(trackEl);
    return () => {
      cancelAnim();
      ro.disconnect();
    };
  });
</script>

<!-- Native mobile-only bottom floating tab bar with butter-smooth 1:1 finger-glide scrubbing -->
<nav
  class="md:hidden fixed inset-x-0 bottom-0 z-40 px-3 pointer-events-none"
  style="padding-bottom: max(10px, env(safe-area-inset-bottom, 0px)); padding-left: max(12px, env(safe-area-inset-left, 0px)); padding-right: max(12px, env(safe-area-inset-right, 0px));"
  aria-label="Primary navigation"
>
  <div
    bind:this={trackEl}
    role="tablist"
    tabindex="-1"
    class="mobile-tab-bar pointer-events-auto relative mx-auto max-w-[420px] grid grid-cols-4 items-center p-1.5 select-none"
    style="touch-action: none;"
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={(e) => finishDrag(e, true)}
    onpointercancel={(e) => finishDrag(e, false)}
  >
    <span
      bind:this={pillEl}
      class="absolute top-1.5 bottom-1.5 left-0 rounded-full pointer-events-none will-change-transform"
      style="background: var(--ht-cyan); opacity: 0; z-index: 0;"
      aria-hidden="true"
    ></span>

    {#each tabs as tab (tab.id)}
      {@const active = tab.id === visualActive}
      <button
        bind:this={btnEls[tab.id]}
        type="button"
        role="tab"
        aria-selected={active}
        class="mobile-tab-btn relative z-10 flex flex-col items-center justify-center gap-0.5 rounded-full pointer-events-auto"
        style="touch-action: none;"
        data-active={active}
        aria-current={active ? 'page' : undefined}
        onclick={() => {
          if (!handledByPointer) onchange(tab.id);
        }}
      >
        <span class="relative inline-flex items-center justify-center pointer-events-none">
          {#if tab.id === 'flow'}
            <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="6" cy="6" r="3" />
              <circle cx="18" cy="12" r="3" />
              <circle cx="6" cy="18" r="3" />
              <path d="M9 6h2a4 4 0 0 1 4 4v0M9 18h2a4 4 0 0 0 4-4v0" />
            </svg>
          {:else if tab.id === 'parity'}
            <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <rect x="4" y="4" width="6" height="16" rx="2" />
              <rect x="14" y="4" width="6" height="16" rx="2" />
            </svg>
            {#if errorCount > 0 && !active}
              <span
                class="absolute -top-0.5 -right-1 w-2 h-2 rounded-full"
                style="background: var(--ht-pink);"
                aria-hidden="true"
              ></span>
            {/if}
          {:else if tab.id === 'editor'}
            <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 20h9" />
              <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" />
            </svg>
          {:else}
            <svg class="w-[18px] h-[18px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <circle cx="12" cy="12" r="3" />
              <circle cx="5" cy="6" r="2" />
              <circle cx="19" cy="6" r="2" />
              <circle cx="12" cy="20" r="2" />
              <path d="m7 7 3 3m7-3-3 3m-2 5v3" />
            </svg>
          {/if}
        </span>
        <span class="text-[11px] font-semibold leading-none pointer-events-none">{tab.label}</span>
      </button>
    {/each}
  </div>
</nav>
