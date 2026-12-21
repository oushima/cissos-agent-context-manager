<script lang="ts">
  import { Globe } from '@lucide/svelte';
  import type { LocalePreference } from '../lib/types';

  interface Props {
    locale: LocalePreference;
    size?: number;
    className?: string;
  }

  let { locale, size = 20, className = '' }: Props = $props();
  const h = $derived(Math.round(size * 0.72));
</script>

{#if locale === 'nl'}
  <!-- Crisp Netherlands tricolor vector flag -->
  <svg
    width={size}
    height={h}
    viewBox="0 0 28 20"
    class="shrink-0 block rounded-[3.5px] ring-1 ring-black/12 dark:ring-white/15 {className}"
    aria-hidden="true"
  >
    <rect width="28" height="20" fill="#FFFFFF" />
    <rect width="28" height="6.67" y="0" fill="#AE1C28" />
    <rect width="28" height="6.67" y="13.33" fill="#21468B" />
  </svg>
{:else if locale === 'en-US'}
  <!-- Crisp United States vector flag -->
  <svg
    width={size}
    height={h}
    viewBox="0 0 28 20"
    class="shrink-0 block rounded-[3.5px] ring-1 ring-black/12 dark:ring-white/15 {className}"
    aria-hidden="true"
  >
    <rect width="28" height="20" fill="#FFFFFF" />
    <rect width="28" height="1.54" y="0" fill="#B22234" />
    <rect width="28" height="1.54" y="3.08" fill="#B22234" />
    <rect width="28" height="1.54" y="6.15" fill="#B22234" />
    <rect width="28" height="1.54" y="9.23" fill="#B22234" />
    <rect width="28" height="1.54" y="12.31" fill="#B22234" />
    <rect width="28" height="1.54" y="15.38" fill="#B22234" />
    <rect width="28" height="1.54" y="18.46" fill="#B22234" />
    <rect width="12.2" height="10.77" fill="#3C3B6E" />
    <g fill="#FFFFFF">
      <circle cx="2.1" cy="2.0" r="0.62" /><circle cx="4.8" cy="2.0" r="0.62" /><circle cx="7.5" cy="2.0" r="0.62" /><circle cx="10.2" cy="2.0" r="0.62" />
      <circle cx="3.45" cy="3.75" r="0.62" /><circle cx="6.15" cy="3.75" r="0.62" /><circle cx="8.85" cy="3.75" r="0.62" />
      <circle cx="2.1" cy="5.5" r="0.62" /><circle cx="4.8" cy="5.5" r="0.62" /><circle cx="7.5" cy="5.5" r="0.62" /><circle cx="10.2" cy="5.5" r="0.62" />
      <circle cx="3.45" cy="7.25" r="0.62" /><circle cx="6.15" cy="7.25" r="0.62" /><circle cx="8.85" cy="7.25" r="0.62" />
      <circle cx="2.1" cy="9.0" r="0.62" /><circle cx="4.8" cy="9.0" r="0.62" /><circle cx="7.5" cy="9.0" r="0.62" /><circle cx="10.2" cy="9.0" r="0.62" />
    </g>
  </svg>
{:else if locale === 'ja'}
  <!-- Crisp Japan Hinomaru vector flag -->
  <svg
    width={size}
    height={h}
    viewBox="0 0 28 20"
    class="shrink-0 block rounded-[3.5px] ring-1 ring-black/12 dark:ring-white/15 {className}"
    aria-hidden="true"
  >
    <rect width="28" height="20" fill="#FFFFFF" />
    <circle cx="14" cy="10" r="5.5" fill="#BC002D" />
  </svg>
{:else}
  <Globe size={Math.max(16, size - 2)} strokeWidth={1.9} class="shrink-0 {className}" />
{/if}
