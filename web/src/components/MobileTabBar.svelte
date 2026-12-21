<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { FileCode2, GitCompareArrows, Network, Workflow } from '@lucide/svelte';
  import { createPillGlide } from '../lib/pillGlide';
  import { t } from '../lib/i18n.svelte';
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

  const tabs = $derived<{ id: ViewId; label: string }[]>([
    { id: 'flow', label: t('nav.flowShort') },
    { id: 'parity', label: t('nav.parityShort') },
    { id: 'editor', label: t('nav.editorShort') },
    { id: 'graph', label: t('nav.graphShort') },
  ]);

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
    void tabs.map((t) => `${t.id}:${t.label}`).join('|');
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
            <Workflow size={21} strokeWidth={1.9} />
          {:else if tab.id === 'parity'}
            <GitCompareArrows size={21} strokeWidth={1.9} />
            {#if errorCount > 0 && !active}
              <span
                class="absolute -top-0.5 -right-1 w-2 h-2 rounded-full"
                style="background: var(--ht-pink);"
                aria-hidden="true"
              ></span>
            {/if}
          {:else if tab.id === 'editor'}
            <FileCode2 size={21} strokeWidth={1.9} />
          {:else}
            <Network size={21} strokeWidth={1.9} />
          {/if}
        </span>
        <span class="text-[12px] font-semibold leading-none pointer-events-none">{tab.label}</span>
      </button>
    {/each}
  </div>
</nav>
