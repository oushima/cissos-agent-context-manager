<script lang="ts">
  import { Check } from '@lucide/svelte';
  import { animate } from 'motion';
  import type { Snippet } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    checked: boolean;
    label: string;
    disabled?: boolean;
    className?: string;
    leading?: Snippet;
    onchange?: (checked: boolean) => void;
  }

  let {
    checked,
    label,
    disabled = false,
    className = '',
    leading,
    onchange,
  }: Props = $props();

  let boxEl = $state<HTMLSpanElement | null>(null);

  function handleClick() {
    if (disabled) return;
    const next = !checked;
    if (boxEl && !prefersReducedMotion()) {
      animate(
        boxEl,
        { transform: ['scale(0.84)', 'scale(1)'] },
        { type: 'spring', stiffness: 520, damping: 28, mass: 0.7 }
      );
    }
    onchange?.(next);
  }
</script>

<button
  type="button"
  role="checkbox"
  aria-checked={checked}
  {disabled}
  class="inline-flex items-center gap-2 h-[var(--h-control-sm)] pl-2.5 pr-3.5 rounded-full border text-[13.5px] font-medium whitespace-nowrap select-none cursor-pointer transition-[border-color,background-color,color] duration-150 bg-[var(--bg-surface)] text-[var(--text-primary)] disabled:opacity-45 disabled:cursor-not-allowed {checked
    ? 'border-[var(--border-strong)] hover:bg-[var(--bg-card-tint)]'
    : 'border-[var(--border)] text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:bg-[var(--bg-card-tint)]'} {className}"
  onclick={handleClick}
>
  <span
    bind:this={boxEl}
    class="w-[17px] h-[17px] rounded-[5px] border shrink-0 flex items-center justify-center transition-[border-color,background-color] duration-150 {checked
      ? 'bg-[var(--accent)] border-[var(--accent)] text-[var(--accent-text)]'
      : 'bg-[var(--bg-subtle)] border-[var(--border-strong)]'}"
    aria-hidden="true"
  >
    {#if checked}
      <Check size={12} strokeWidth={3} />
    {/if}
  </span>
  {#if leading}
    {@render leading()}
  {/if}
  <span>{label}</span>
</button>
