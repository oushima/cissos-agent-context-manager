<script lang="ts">
  import { animate } from 'motion';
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

  const tabs: { id: ViewId; label: string }[] = [
    { id: 'flow', label: 'Flow' },
    { id: 'parity', label: 'Parity' },
    { id: 'editor', label: 'Editor' },
    { id: 'graph', label: 'Graph' },
  ];

  async function syncPill(immediate = false) {
    await tick();
    const active = btnEls[value];
    if (!active || !pillEl || !trackEl) return;
    const x = active.offsetLeft;
    const w = active.offsetWidth;
    if (immediate || prefersReducedMotion()) {
      pillEl.style.transform = `translateX(${x}px)`;
      pillEl.style.width = `${w}px`;
      pillEl.style.opacity = '1';
      return;
    }
    pillEl.style.opacity = '1';
    animate(
      pillEl,
      { transform: `translateX(${x}px)`, width: `${w}px` },
      { type: 'spring', stiffness: 400, damping: 40, mass: 1 }
    );
  }

  $effect(() => {
    void value;
    if (ready) void syncPill(false);
  });

  onMount(() => {
    ready = true;
    void syncPill(true);
    const ro = new ResizeObserver(() => void syncPill(true));
    if (trackEl) ro.observe(trackEl);
    return () => ro.disconnect();
  });
</script>

<!-- Native mobile-only bottom floating tab bar (hidden on md+ tablet/desktop) -->
<nav
  class="md:hidden fixed inset-x-0 bottom-0 z-40 px-3 pointer-events-none"
  style="padding-bottom: max(10px, env(safe-area-inset-bottom, 0px)); padding-left: max(12px, env(safe-area-inset-left, 0px)); padding-right: max(12px, env(safe-area-inset-right, 0px));"
  aria-label="Primary navigation"
>
  <div
    bind:this={trackEl}
    class="mobile-tab-bar pointer-events-auto relative mx-auto max-w-[420px] grid grid-cols-4 items-center p-1.5"
  >
    <span
      bind:this={pillEl}
      class="absolute top-1.5 bottom-1.5 left-0 rounded-full pointer-events-none"
      style="background: var(--ht-cyan); opacity: 0; z-index: 0;"
      aria-hidden="true"
    ></span>

    {#each tabs as tab (tab.id)}
      {@const active = tab.id === value}
      <button
        bind:this={btnEls[tab.id]}
        type="button"
        class="mobile-tab-btn relative z-10 flex flex-col items-center justify-center gap-0.5 rounded-full"
        data-active={active}
        aria-current={active ? 'page' : undefined}
        onclick={() => onchange(tab.id)}
      >
        <span class="relative inline-flex items-center justify-center">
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
                class="absolute -top-1 -right-1.5 w-2 h-2 rounded-full"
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
        <span class="text-[11px] font-semibold leading-none">{tab.label}</span>
      </button>
    {/each}
  </div>
</nav>
