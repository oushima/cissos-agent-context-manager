<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  export interface MorphOption {
    id: string;
    label: string;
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
  let ready = false;

  async function syncIndicator(immediate = false) {
    await tick();
    const active = btnEls[value];
    if (!active || !indicatorEl || !trackEl) return;
    const x = active.offsetLeft;
    const width = active.offsetWidth;
    if (immediate || prefersReducedMotion()) {
      indicatorEl.style.transform = `translateX(${x}px)`;
      indicatorEl.style.width = `${width}px`;
      indicatorEl.style.opacity = '1';
      return;
    }
    indicatorEl.style.opacity = '1';
    animate(
      indicatorEl,
      { transform: `translateX(${x}px)`, width: `${width}px` },
      { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
    );
  }

  $effect(() => {
    void value;
    void options.length;
    if (ready) {
      void syncIndicator(false);
    }
  });

  onMount(() => {
    ready = true;
    void syncIndicator(true);
    const ro = new ResizeObserver(() => void syncIndicator(true));
    if (trackEl) ro.observe(trackEl);
    return () => ro.disconnect();
  });
</script>

<div class="morph-track" role="tablist" aria-label={ariaLabel} bind:this={trackEl}>
  <span
    bind:this={indicatorEl}
    class="morph-indicator {variant === 'surface' ? 'morph-indicator-surface' : ''}"
    style="opacity: 0;"
    aria-hidden="true"
  ></span>
  {#each options as opt (opt.id)}
    {@const active = opt.id === value}
    <button
      bind:this={btnEls[opt.id]}
      role="tab"
      aria-selected={active}
      data-active={active}
      class="morph-btn {variant === 'surface' ? 'morph-btn-surface' : ''}"
      onclick={() => onchange(opt.id)}
    >
      {#if opt.dotColor}
        <span
          class="swatch-dot"
          style="background: {active && variant === 'accent' ? 'var(--accent-text)' : opt.dotColor};"
        ></span>
      {/if}
      <span>{opt.label}</span>
      {#if opt.count !== undefined}
        <span
          class="text-[12px] mono opacity-75"
        >{opt.count}</span>
      {/if}
    </button>
  {/each}
</div>
