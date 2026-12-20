<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    profiles: string[];
    value: string;
    onchange: (profile: string) => void;
  }

  let { profiles, value, onchange }: Props = $props();
  let open = $state(false);
  let rendered = $state(false);
  let closing = false;
  let rootEl = $state<HTMLElement | null>(null);
  let menuEl = $state<HTMLElement | null>(null);

  function formatLabel(id: string): string {
    return id
      .split(/[-_]/g)
      .filter(Boolean)
      .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
      .join(' ');
  }

  const normalizedProfiles = $derived(
    profiles.length > 0 ? profiles : [value || 'personal']
  );

  const currentLabel = $derived(formatLabel(value || 'personal'));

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

  function pick(profile: string) {
    onchange(profile);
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

<div class="relative shrink-0 hidden lg:block" bind:this={rootEl}>
  <button
    type="button"
    class="btn !h-[var(--h-pill)] !min-w-0 !px-3 gap-1.5 text-[13px] font-medium"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label="Rule profile"
    title="Choose which rule profile is used for Plan and Apply"
    onclick={toggle}
  >
    <span>{currentLabel}</span>
    <svg
      class="w-3.5 h-3.5 opacity-65 transition-transform duration-150 {open ? 'rotate-180' : ''}"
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
      role="menu"
      aria-label="Rule profiles"
      class="theme-menu absolute left-0 mt-2 w-60 max-w-[calc(100vw-24px)] p-1.5 z-50"
      style="transform-origin: top left;"
    >
      {#each normalizedProfiles as prof (prof)}
        {@const active = prof === value}
        <button
          type="button"
          role="menuitemradio"
          aria-checked={active}
          class="theme-menu-item w-full flex items-center justify-between gap-3 px-3 py-2 rounded-[14px] text-left transition-colors"
          data-active={active}
          onclick={() => pick(prof)}
        >
          <div class="min-w-0 flex-1">
            <div class="text-[14px] font-semibold text-[var(--text-primary)] truncate">{formatLabel(prof)}</div>
            <div class="text-[12px] text-[var(--text-muted)] truncate">
              {prof === 'personal' ? 'Default ruleset profile' : 'Custom ruleset profile'}
            </div>
          </div>
          {#if active}
            <svg class="w-4 h-4 shrink-0" style="color: var(--accent);" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M20 6 9 17l-5-5" />
            </svg>
          {/if}
        </button>
      {/each}

      {#if normalizedProfiles.length <= 1}
        <div class="mt-1 pt-2 border-t border-[var(--border)] px-3 pb-1.5 text-[12px] text-[var(--text-muted)] leading-snug">
          Profiles let you maintain separate rulesets (e.g. work vs personal). Add
          <span class="mono">[profiles.work]</span> in <span class="mono">manifest.toml</span> to add another.
        </div>
      {/if}
    </div>
  {/if}
</div>
