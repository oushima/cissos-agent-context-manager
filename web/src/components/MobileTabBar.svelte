<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { createPillGlide } from '../lib/pillGlide';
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
  let dragging = $state(false);
  let hoverId = $state<string | null>(null);
  let pendingId = $state<string | null>(null);

  const tabs: { id: ViewId; label: string }[] = [
    { id: 'flow', label: 'Flow' },
    { id: 'parity', label: 'Parity' },
    { id: 'editor', label: 'Editor' },
    { id: 'graph', label: 'Graph' },
  ];

  const visualActive = $derived(dragging && hoverId ? hoverId : (pendingId ?? value));

  const glide = createPillGlide({
    getTrack: () => trackEl,
    getPill: () => pillEl,
    getButton: (id) => btnEls[id],
    getIds: () => tabs.map((t) => t.id),
    getValue: () => value,
    onCommit: (id) => onchange(id as ViewId),
    onVisualChange: (s) => {
      dragging = s.dragging;
      hoverId = s.hoverId;
      pendingId = s.pendingId;
    },
  });

  $effect(() => {
    glide.onParentValueChange(value);
  });

  onMount(() => {
    let cleanup: (() => void) | undefined;
    void (async () => {
      await tick();
      cleanup = glide.mount();
    })();
    return () => cleanup?.();
  });
</script>

<!-- Native mobile-only bottom floating tab bar using shared compositor-locked pill glide -->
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
    onpointerdown={glide.onPointerDown}
    onpointermove={glide.onPointerMove}
    onpointerup={glide.onPointerUp}
    onpointercancel={glide.onPointerCancel}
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
            glide.snap(tab.id, true);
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
        <span class="text-[12px] font-semibold leading-none pointer-events-none">{tab.label}</span>
      </button>
    {/each}
  </div>
</nav>
