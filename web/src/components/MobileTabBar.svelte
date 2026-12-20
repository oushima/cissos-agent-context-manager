<script lang="ts">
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
  let grabOffset = 0;
  let currentX = 0;
  let pillWidth = 0;

  const tabs: { id: ViewId; label: string }[] = [
    { id: 'flow', label: 'Flow' },
    { id: 'parity', label: 'Parity' },
    { id: 'editor', label: 'Editor' },
    { id: 'graph', label: 'Graph' },
  ];

  const visualActive = $derived(dragging && hoverId ? hoverId : (pendingId ?? value));

  function setPillTransform(x: number, w: number, animateSnap: boolean) {
    if (!pillEl) return;
    currentX = x;
    pillWidth = w;
    pillEl.style.width = `${w}px`;
    pillEl.style.opacity = '1';
    if (!animateSnap || prefersReducedMotion()) {
      pillEl.style.transition = 'none';
      pillEl.style.transform = `translate3d(${x}px, 0, 0)`;
      return;
    }
    // Pure compositor transition from the EXACT current pixel — never resets to 0px.
    pillEl.style.transition = 'transform 260ms cubic-bezier(0.22, 1, 0.36, 1)';
    pillEl.style.transform = `translate3d(${x}px, 0, 0)`;
  }

  function snapToTab(targetId: ViewId, animateSnap: boolean) {
    const btn = btnEls[targetId];
    if (!btn) return;
    setPillTransform(btn.offsetLeft, btn.offsetWidth, animateSnap);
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
    const x = Math.max(minX, Math.min(maxX, clientX - rect.left - grabOffset));
    const pillCenter = x + w / 2;

    let bestId = tabs[0].id;
    let bestDist = Infinity;
    for (const tab of tabs) {
      const btn = btnEls[tab.id];
      if (!btn) continue;
      const dist = Math.abs(pillCenter - (btn.offsetLeft + btn.offsetWidth / 2));
      if (dist < bestDist) {
        bestDist = dist;
        bestId = tab.id;
      }
    }
    return { id: bestId, x, w };
  }

  function onPointerDown(e: PointerEvent) {
    if (!trackEl || !pillEl) return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;

    // Freeze pill at its exact padding-box visual pixel on touch start (accounting for border width).
    const trackRect = trackEl.getBoundingClientRect();
    const pillRect = pillEl.getBoundingClientRect();
    const borderL = trackEl.clientLeft || 0;
    const frozenX = pillRect.left - trackRect.left - borderL;
    const frozenW = pillRect.width || btnEls[value]?.offsetWidth || pillWidth;
    setPillTransform(frozenX, frozenW, false);

    activePointerId = e.pointerId;
    dragging = true;
    pendingId = null;
    hoverId = value;
    trackEl.setPointerCapture?.(e.pointerId);

    const fingerLocalX = e.clientX - trackRect.left - borderL;
    if (fingerLocalX >= frozenX && fingerLocalX <= frozenX + frozenW) {
      grabOffset = fingerLocalX - frozenX;
    } else {
      grabOffset = frozenW / 2;
      const hit = metricsFor(e.clientX);
      if (hit) {
        hoverId = hit.id;
        // Glide immediately from frozenX to tapped spot on release if they just tap.
        setPillTransform(frozenX, hit.w, false);
      }
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragging || activePointerId !== e.pointerId) return;
    const hit = metricsFor(e.clientX);
    if (!hit) return;
    setPillTransform(hit.x, hit.w, false);
    if (hit.id !== hoverId) {
      hoverId = hit.id;
    }
  }

  function finishDrag(e: PointerEvent, commit: boolean) {
    if (activePointerId !== e.pointerId) return;
    trackEl?.releasePointerCapture?.(e.pointerId);
    const hit = metricsFor(e.clientX);
    const target = commit ? (hit?.id ?? hoverId ?? value) : value;

    // Lock visual state onto target synchronously so icon/label never flashes back.
    pendingId = target !== value ? target : null;
    activePointerId = null;
    dragging = false;
    hoverId = null;

    // Force a single style flush from currentX so the compositor transitions cleanly from exact release pixel.
    if (pillEl) {
      pillEl.style.transition = 'none';
      pillEl.style.transform = `translate3d(${currentX}px, 0, 0)`;
      void pillEl.offsetWidth;
    }
    snapToTab(target, true);

    if (commit && target !== value) {
      onchange(target);
    }
  }

  $effect(() => {
    const current = value;
    if (pendingId === current) {
      pendingId = null;
      return;
    }
    if (ready && !dragging && pendingId === null) {
      snapToTab(current, true);
    }
  });

  onMount(() => {
    void (async () => {
      await tick();
      ready = true;
      snapToTab(value, false);
    })();
    const ro = new ResizeObserver(() => {
      if (!dragging) snapToTab(pendingId ?? value, false);
    });
    if (trackEl) ro.observe(trackEl);
    return () => ro.disconnect();
  });
</script>

<!-- Native mobile-only bottom floating tab bar with compositor-locked 1:1 finger-glide scrubbing -->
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
        class="mobile-tab-btn relative z-10 flex flex-col items-center justify-center gap-0.5 rounded-full"
        style="touch-action: none;"
        data-active={active}
        aria-current={active ? 'page' : undefined}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            pendingId = tab.id !== value ? tab.id : null;
            snapToTab(tab.id, true);
            onchange(tab.id);
          }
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
