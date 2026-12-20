<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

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
    if (open) {
      void closeMenu();
    } else {
      void openMenu();
    }
  }

  function pick(val: string) {
    onchange(val);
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
  <!-- Mobile (< 768px): genuine native OS select picker -->
  <select
    class="md:hidden h-[var(--h-control)] px-4 w-full min-w-0 mono truncate"
    aria-label={ariaLabel}
    {value}
    onchange={(e) => onchange((e.currentTarget as HTMLSelectElement).value)}
  >
    {#each options as opt (opt.value)}
      <option value={opt.value}>{opt.label}</option>
    {/each}
  </select>

  <!-- Desktop & tablet (>= 768px): custom Cissos concentric dropdown with motion springs -->
  <button
    type="button"
    class="hidden md:flex items-center justify-between gap-2.5 h-[var(--h-control)] px-4 w-full min-w-0 rounded-full border border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:border-[var(--accent)] transition-colors cursor-pointer"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-label={ariaLabel}
    onclick={toggle}
  >
    <span class="mono text-[14px] truncate text-left">{selectedLabel}</span>
    <svg
      class="w-4 h-4 shrink-0 opacity-65 transition-transform duration-150 {open ? 'rotate-180' : ''}"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2.2"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="m6 9 6 6 6-6" />
    </svg>
  </button>

  {#if rendered}
    <div
      bind:this={menuEl}
      role="listbox"
      aria-label={ariaLabel}
      class="hidden md:block theme-menu absolute left-0 right-0 mt-2 max-w-[min(36rem,calc(100vw-24px))] max-h-72 overflow-y-auto p-1.5 z-50"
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
            class="theme-menu-item w-full flex items-center justify-between gap-3 px-3 py-2.5 rounded-[14px] text-left transition-colors"
            data-active={active}
            onclick={() => pick(opt.value)}
          >
            <div class="min-w-0 flex-1">
              <div class="mono text-[13px] font-semibold truncate text-[var(--text-primary)]">{opt.label}</div>
              {#if opt.sublabel}
                <div class="mono text-[11px] truncate text-[var(--text-muted)] mt-0.5">{opt.sublabel}</div>
              {/if}
            </div>
            {#if active}
              <svg
                class="w-4 h-4 shrink-0"
                style="color: var(--accent);"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2.6"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M20 6 9 17l-5-5" />
              </svg>
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</div>
