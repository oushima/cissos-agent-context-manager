<script lang="ts">
  import { animate } from 'motion';
  import { Check, ChevronDown, FolderGit2 } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';
  import ChatMobileSheet from './ChatMobileSheet.svelte';

  export interface SelectOption {
    value: string;
    label: string;
    sublabel?: string;
  }

  interface Props {
    options: SelectOption[];
    value: string;
    onchange: (value: string) => void;
    ariaLabel: string;
    placeholder?: string;
  }

  let { options, value, onchange, ariaLabel, placeholder = 'Select option' }: Props = $props();
  let open = $state(false);
  let mobileOpen = $state(false);
  let rendered = $state(false);
  let closing = false;
  let rootEl = $state<HTMLElement | null>(null);
  let menuEl = $state<HTMLElement | null>(null);

  const selectedLabel = $derived(
    options.find((o) => o.value === value)?.label ?? placeholder
  );

  async function openMenu() {
    closing = false;
    open = true;
    rendered = true;
    await tick();
    if (menuEl && !prefersReducedMotion()) {
      animate(
        menuEl,
        { opacity: [0, 1], transform: ['translateY(-6px) scale(0.97)', 'translateY(0px) scale(1)'] },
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
      { opacity: [1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-6px) scale(0.97)'] },
      { type: 'spring', visualDuration: 0.16, bounce: 0 }
    );
    await ctrl.finished.catch(() => {});
    if (closing) {
      rendered = false;
      closing = false;
    }
  }

  function toggle() {
    if (window.innerWidth < 768) {
      mobileOpen = !mobileOpen;
      return;
    }
    if (open) {
      void closeMenu();
    } else {
      void openMenu();
    }
  }

  function pick(val: string) {
    onchange(val);
    mobileOpen = false;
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

<div class="relative w-full min-w-0" bind:this={rootEl}>
  <!-- Shared trigger button: opens spring bottom sheet on mobile (<768px) and concentric popover on desktop -->
  <button
    type="button"
    class="flex items-center justify-between gap-2.5 h-[var(--h-control)] px-4 w-full min-w-0 rounded-full border bg-[var(--bg-surface)] text-[var(--text-primary)] cursor-pointer transition-[background-color,border-color,box-shadow] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)] {open || mobileOpen
      ? 'border-[var(--accent)] shadow-[0_0_0_3px_var(--accent-soft)]'
      : 'border-[var(--border-strong)] hover:bg-[var(--bg-card-tint)] hover:border-[var(--text-muted)]'}"
    aria-haspopup="listbox"
    aria-expanded={open || mobileOpen}
    aria-label={ariaLabel}
    onclick={toggle}
  >
    <span class="flex items-center gap-2 min-w-0">
      <FolderGit2 size={17} strokeWidth={1.9} class="shrink-0 opacity-70" />
      <span class="text-[15px] truncate text-left">{selectedLabel}</span>
    </span>
    <ChevronDown size={16} strokeWidth={1.9} class="shrink-0 opacity-65 transition-transform duration-150 {open || mobileOpen ? 'rotate-180' : ''}" />
  </button>

  <!-- Mobile (<768px): custom spring bottom sheet (never native <select>) -->
  <ChatMobileSheet
    open={mobileOpen}
    title={ariaLabel}
    breakpoint="md"
    onclose={() => (mobileOpen = false)}
  >
    <div class="p-3 space-y-1.5" role="listbox" aria-label={ariaLabel}>
      {#if options.length === 0}
        <div class="px-3.5 py-4 text-center text-[14px] text-[var(--text-muted)]">No projects found</div>
      {:else}
        {#each options as opt (opt.value)}
          {@const active = opt.value === value}
          <button
            type="button"
            role="option"
            aria-selected={active}
            class="w-full min-h-[52px] flex items-center justify-between gap-3 px-3.5 py-3 rounded-[14px] text-left cursor-pointer border transition-colors duration-150 {active
              ? 'bg-[var(--accent-soft)] border-[var(--border-strong)] text-[var(--text-primary)]'
              : 'bg-transparent border-transparent text-[var(--text-primary)] hover:bg-[var(--bg-card-tint)]'}"
            onclick={() => pick(opt.value)}
          >
            <span class="min-w-0 flex-1 flex items-start gap-2.5">
              <FolderGit2 size={17} strokeWidth={1.9} class="shrink-0 mt-0.5 text-[var(--text-muted)]" />
              <span class="min-w-0 flex-1 block">
                <span class="block text-[15px] font-semibold truncate text-[var(--text-primary)]">{opt.label}</span>
                {#if opt.sublabel}
                  <span class="block mono text-[12.5px] truncate text-[var(--text-muted)] mt-0.5">{opt.sublabel}</span>
                {/if}
              </span>
            </span>
            {#if active}
              <Check size={17} strokeWidth={2.2} style="color: var(--accent);" class="shrink-0" />
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  </ChatMobileSheet>

  {#if rendered}
    <div
      bind:this={menuEl}
      role="listbox"
      aria-label={ariaLabel}
      class="hidden md:block theme-menu absolute left-0 right-0 mt-2 max-w-[min(36rem,calc(100vw-24px))] max-h-72 overflow-y-auto p-1.5 space-y-1 z-50"
      style="transform-origin: top center;"
    >
      {#if options.length === 0}
        <div class="px-3 py-2.5 text-[13px] text-[var(--text-muted)]">No projects found</div>
      {:else}
        {#each options as opt (opt.value)}
          {@const active = opt.value === value}
          <button
            type="button"
            role="option"
            aria-selected={active}
            class="theme-menu-item w-full flex items-center justify-between gap-3 px-3 py-2.5 text-left transition-colors"
            data-active={active}
            onclick={() => pick(opt.value)}
          >
            <div class="min-w-0 flex-1">
              <div class="text-[15px] font-semibold truncate text-[var(--text-primary)]">{opt.label}</div>
              {#if opt.sublabel}
                <div class="mono text-[13px] truncate text-[var(--text-muted)] mt-0.5">{opt.sublabel}</div>
              {/if}
            </div>
            {#if active}
              <Check size={17} strokeWidth={2.2} style="color: var(--accent);" class="shrink-0" />
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</div>
