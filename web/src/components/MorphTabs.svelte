<script lang="ts">
  import { onMount, tick, type Component } from 'svelte';
  import AgentIcon from './AgentIcon.svelte';
  import { createPillGlide } from '../lib/pillGlide';

  export interface MorphOption {
    id: string;
    label: string;
    agent?: string;
    icon?: Component<{ size?: number; strokeWidth?: number; class?: string }>;
    dotColor?: string;
    count?: number;
  }

  interface Props {
    options: MorphOption[];
    value: string;
    onchange: (id: string) => void;
    variant?: 'accent' | 'surface';
    ariaLabel: string;
  }

  let { options, value, onchange, variant = 'accent', ariaLabel }: Props = $props();
  let trackEl = $state<HTMLElement | null>(null);
  let indicatorEl = $state<HTMLElement | null>(null);
  let btnEls: Record<string, HTMLButtonElement | undefined> = {};
  let dragging = $state(false);
  let hoverId = $state<string | null>(null);
  let pendingId = $state<string | null>(null);
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

  function updateScrollFades() {
    if (!trackEl) {
      canScrollLeft = false;
      canScrollRight = false;
      return;
    }
    const max = trackEl.scrollWidth - trackEl.clientWidth;
    canScrollLeft = max > 2 && trackEl.scrollLeft > 2;
    canScrollRight = max > 2 && trackEl.scrollLeft < max - 2;
  }

  const visualActive = $derived(dragging && hoverId ? hoverId : (pendingId ?? value));

  const glide = createPillGlide({
    getTrack: () => trackEl,
    getPill: () => indicatorEl,
    getButton: (id) => btnEls[id],
    getIds: () => options.map((o) => o.id),
    getValue: () => value,
    onCommit: onchange,
    onVisualChange: (s) => {
      dragging = s.dragging;
      hoverId = s.hoverId;
      pendingId = s.pendingId;
    },
  });

  $effect(() => {
    void options.map((o) => `${o.id}:${o.label}:${o.count ?? ''}`).join('|');
    glide.onParentValueChange(value);
    void tick().then(updateScrollFades);
  });

  onMount(() => {
    let cleanup: (() => void) | undefined;
    let ro: ResizeObserver | undefined;
    const onScroll = () => updateScrollFades();
    void (async () => {
      await tick();
      cleanup = glide.mount();
      if (trackEl) {
        updateScrollFades();
        trackEl.addEventListener('scroll', onScroll, { passive: true });
        if (typeof ResizeObserver !== 'undefined') {
          ro = new ResizeObserver(() => updateScrollFades());
          ro.observe(trackEl);
        }
      }
    })();
    return () => {
      trackEl?.removeEventListener('scroll', onScroll);
      ro?.disconnect();
      cleanup?.();
    };
  });
</script>

<!-- Shared compositor-locked morph pill tabs (tap, click, OR glide-scrub across desktop & mobile) -->
<div class="relative inline-flex max-w-full min-w-0">
  <div
    class="morph-track select-none"
    role="tablist"
    tabindex="-1"
    aria-label={ariaLabel}
    bind:this={trackEl}
    onpointerdown={glide.onPointerDown}
    onpointermove={glide.onPointerMove}
    onpointerup={glide.onPointerUp}
    onpointercancel={glide.onPointerCancel}
  >
    <span
      bind:this={indicatorEl}
      class="morph-indicator will-change-transform {variant === 'surface' ? 'morph-indicator-surface' : ''}"
      style="opacity: 0;"
      aria-hidden="true"
    ></span>
    {#each options as opt (opt.id)}
      {@const active = opt.id === visualActive}
      <button
        bind:this={btnEls[opt.id]}
        type="button"
        role="tab"
        aria-selected={active}
        data-active={active}
        class="morph-btn {variant === 'surface' ? 'morph-btn-surface' : ''}"
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            glide.snap(opt.id, true);
            onchange(opt.id);
          }
        }}
      >
        {#if opt.agent}
          <AgentIcon
            agent={opt.agent}
            size={18}
            colored={!(active && variant === 'accent')}
            className="pointer-events-none"
          />
        {:else if opt.icon}
          {@const TabIcon = opt.icon}
          <TabIcon size={17} strokeWidth={1.9} class="shrink-0 opacity-85 pointer-events-none" />
        {:else if opt.dotColor}
          <span
            class="swatch-dot pointer-events-none"
            style="background: {active && variant === 'accent' ? 'var(--accent-text)' : opt.dotColor};"
          ></span>
        {/if}
        <span class="pointer-events-none">{opt.label}</span>
        {#if opt.count !== undefined}
          <span class="text-[13px] num opacity-70 pointer-events-none">{opt.count}</span>
        {/if}
      </button>
    {/each}
  </div>
  <!-- Subtle scroll-fade edge affordance when tabs overflow horizontally -->
  <span
    aria-hidden="true"
    class="pointer-events-none absolute inset-y-[1px] left-[1px] w-7 rounded-l-full z-10 transition-opacity duration-150 {canScrollLeft ? 'opacity-100' : 'opacity-0'}"
    style="background: linear-gradient(to right, var(--bg-subtle) 18%, transparent);"
  ></span>
  <span
    aria-hidden="true"
    class="pointer-events-none absolute inset-y-[1px] right-[1px] w-8 rounded-r-full z-10 transition-opacity duration-150 {canScrollRight ? 'opacity-100' : 'opacity-0'}"
    style="background: linear-gradient(to left, var(--bg-subtle) 18%, transparent);"
  ></span>
</div>
