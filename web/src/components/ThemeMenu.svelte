<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';
  import type { ThemeMode } from '../lib/types';

  interface Props {
    value: ThemeMode;
    onchange: (mode: ThemeMode) => void;
  }

  let { value, onchange }: Props = $props();
  let open = $state(false);
  let rendered = $state(false);
  let closing = false;
  let rootEl = $state<HTMLElement | null>(null);
  let menuEl = $state<HTMLElement | null>(null);

  const items: { id: ThemeMode; label: string; desc: string }[] = [
    { id: 'auto', label: 'Auto', desc: 'Match system' },
    { id: 'light', label: 'Light', desc: 'Off-white canvas' },
    { id: 'dark', label: 'Dark', desc: 'Neutral obsidian' },
  ];

  const currentLabel = $derived(items.find((i) => i.id === value)?.label ?? 'Auto');

  async function openMenu() {
    closing = false;
    open = true;
    rendered = true;
    await tick();
    if (menuEl && !prefersReducedMotion()) {
      animate(
        menuEl,
        { opacity: [0, 1], transform: ['translateY(-6px) scale(0.96)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 400, damping: 40, mass: 1 }
      );
    }
  }

  async function closeMenu() {
    if (!rendered || closing) return;
    open = false;
    if (!menuEl || prefersReducedMotion()) {
      rendered = false;
      return;
    }
    closing = true;
    const ctrl = animate(
      menuEl,
      { opacity: [1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-6px) scale(0.96)'] },
      { type: 'spring', visualDuration: 0.16, bounce: 0 }
    );
    await ctrl.finished.catch(() => {});
    if (closing) {
      rendered = false;
      closing = false;
    }
  }

  function toggle() {
    if (open) {
      void closeMenu();
    } else {
      void openMenu();
    }
  }

  function pick(mode: ThemeMode) {
    onchange(mode);
    void closeMenu();
  }

  onMount(() => {
    const onDocClick = (e: MouseEvent) => {
      if (open && rootEl && !rootEl.contains(e.target as Node)) {
        void closeMenu();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (open && e.key === 'Escape') {
        void closeMenu();
      }
    };
    document.addEventListener('click', onDocClick);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('click', onDocClick);
      document.removeEventListener('keydown', onKey);
    };
  });
</script>

<div class="relative shrink-0" bind:this={rootEl}>
  <button
    type="button"
    class="btn !h-9 !min-w-0 !px-3.5 md:!h-[var(--h-control)] md:!px-4 gap-2"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label="Theme menu"
    onclick={() => void toggle()}
  >
    {#if value === 'light'}
      <svg class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="4" />
        <path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
      </svg>
    {:else if value === 'dark'}
      <svg class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79Z" />
      </svg>
    {:else}
      <svg class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <rect x="2" y="3" width="20" height="14" rx="2" />
        <path d="M8 21h8m-4-4v4" />
      </svg>
    {/if}
    <span class="hidden sm:inline">Theme: {currentLabel}</span>
    <span class="sm:hidden">{currentLabel}</span>
    <svg class="w-3.5 h-3.5 opacity-65 transition-transform duration-150 {open ? 'rotate-180' : ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <path d="m6 9 6 6 6-6" />
    </svg>
  </button>

  {#if rendered}
    <div
      bind:this={menuEl}
      role="menu"
      aria-label="Choose color theme"
      class="theme-menu absolute right-0 mt-2 w-52 max-w-[calc(100vw-24px)] p-1.5 z-50"
      style="transform-origin: top right;"
    >
      {#each items as item (item.id)}
        {@const active = item.id === value}
        <button
          type="button"
          role="menuitemradio"
          aria-checked={active}
          class="theme-menu-item w-full flex items-center justify-between gap-3 px-2.5 py-2 rounded-[14px] text-left transition-colors"
          data-active={active}
          onclick={() => pick(item.id)}
        >
          <div class="flex items-center gap-2.5 min-w-0">
            <span class="w-8 h-8 rounded-[8px] flex items-center justify-center shrink-0" style="background: {active ? 'var(--accent-soft)' : 'var(--bg-subtle)'}; color: {active ? 'var(--accent)' : 'var(--text-secondary)'};">
              {#if item.id === 'light'}
                <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <circle cx="12" cy="12" r="4" />
                  <path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
                </svg>
              {:else if item.id === 'dark'}
                <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79Z" />
                </svg>
              {:else}
                <svg class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <rect x="2" y="3" width="20" height="14" rx="2" />
                  <path d="M8 21h8m-4-4v4" />
                </svg>
              {/if}
            </span>
            <div class="min-w-0">
              <div class="text-[14px] font-semibold leading-tight text-[var(--text-primary)]">{item.label}</div>
              <div class="text-[12px] text-[var(--text-muted)] leading-tight mt-0.5">{item.desc}</div>
            </div>
          </div>
          {#if active}
            <svg class="w-4 h-4 shrink-0" style="color: var(--accent);" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M20 6 9 17l-5-5" />
            </svg>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
