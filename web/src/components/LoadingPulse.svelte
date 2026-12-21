<script lang="ts">
  import { animate, stagger } from 'motion';
  import { onMount } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    label?: string;
    size?: 'sm' | 'md';
    className?: string;
  }

  let { label = '', size = 'md', className = '' }: Props = $props();
  let dotsWrap = $state<HTMLElement | null>(null);

  onMount(() => {
    if (!dotsWrap || prefersReducedMotion()) return;
    const dots = dotsWrap.querySelectorAll<HTMLElement>('.cissos-pulse-dot');
    if (dots.length === 0) return;

    const ctrl = animate(
      dots,
      {
        opacity: [0.4, 1, 0.4],
        transform: [
          'translateY(0px) scale(0.84)',
          'translateY(-3.5px) scale(1.12)',
          'translateY(0px) scale(0.84)',
        ],
      },
      {
        duration: 1.25,
        repeat: Infinity,
        delay: stagger(0.16),
        ease: [0.45, 0.05, 0.55, 0.95],
      }
    );

    return () => {
      ctrl.stop();
    };
  });
</script>

<span
  class="inline-flex items-center gap-2.5 select-none {size === 'sm' ? 'text-[13px]' : 'text-[14px]'} font-medium text-[var(--text-secondary)] {className}"
  role="status"
  aria-live="polite"
>
  <span bind:this={dotsWrap} class="inline-flex items-center gap-1.5" aria-hidden="true">
    <span class="cissos-pulse-dot w-2 h-2 rounded-full" style="background: var(--claude);"></span>
    <span class="cissos-pulse-dot w-2 h-2 rounded-full" style="background: var(--codex);"></span>
    <span class="cissos-pulse-dot w-2 h-2 rounded-full" style="background: var(--antigravity);"></span>
  </span>
  {#if label}
    <span>{label}</span>
  {/if}
</span>
