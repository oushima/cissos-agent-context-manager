<script lang="ts">
  import { animate } from 'motion';
  import { Check, ChevronDown } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import FlagIcon from './FlagIcon.svelte';
  import { prefersReducedMotion } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { LocalePreference } from '../lib/types';

  interface Props {
    value: LocalePreference;
    onchange: (next: LocalePreference) => void;
  }

  let { value, onchange }: Props = $props();
  let open = $state(false);
  let rendered = $state(false);
  let mobileSheetOpen = $state(false);
  let closing = false;
  let rootEl = $state<HTMLElement | null>(null);
  let menuEl = $state<HTMLElement | null>(null);

  const items = $derived<Array<{ id: LocalePreference; label: string; desc?: string }>>([
    { id: 'auto', label: t('lang.auto'), desc: t('lang.autoDesc') },
    { id: 'en-US', label: 'English (US)' },
    { id: 'nl', label: 'Nederlands' },
    { id: 'ja', label: '日本語' },
  ]);

  const currentShort = $derived(
    value === 'nl' ? 'NL' : value === 'ja' ? 'JA' : value === 'en-US' ? 'US' : t('lang.auto')
  );
  const currentLabel = $derived(items.find((i) => i.id === value)?.label ?? t('lang.auto'));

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
    if (window.innerWidth < 768) {
      mobileSheetOpen = true;
      return;
    }
    if (open) void closeMenu();
    else void openMenu();
  }

  function pick(next: LocalePreference) {
    onchange(next);
    mobileSheetOpen = false;
    void closeMenu();
  }

  onMount(() => {
    const onDocClick = (e: MouseEvent) => {
      if (open && rootEl && !rootEl.contains(e.target as Node)) void closeMenu();
    };
    const onKey = (e: KeyboardEvent) => {
      if (open && e.key === 'Escape') void closeMenu();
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
    class="btn !h-9 !min-w-0 !px-2.5 sm:!px-3.5 md:!h-[var(--h-control)] md:!px-4 gap-1.5 sm:gap-2"
    aria-haspopup="menu"
    aria-expanded={open || mobileSheetOpen}
    aria-label={t('lang.aria')}
    title={currentLabel}
    onclick={toggle}
  >
    <FlagIcon locale={value} size={20} />
    <span class="hidden sm:inline lg:hidden">{currentShort}</span>
    <span class="hidden lg:inline">{currentLabel}</span>
    <ChevronDown size={16} strokeWidth={1.9} class="opacity-65 transition-transform duration-150 shrink-0 {open || mobileSheetOpen ? 'rotate-180' : ''}" />
  </button>

  {#if rendered}
    <div
      bind:this={menuEl}
      role="menu"
      aria-label={t('lang.aria')}
      class="hidden md:block theme-menu absolute right-0 mt-2 w-60 max-w-[calc(100vw-24px)] p-1.5 space-y-1 z-50"
      style="transform-origin: top right;"
    >
      {#each items as item (item.id)}
        {@const active = item.id === value}
        <button
          type="button"
          role="menuitemradio"
          aria-checked={active}
          class="theme-menu-item w-full flex items-center justify-between gap-3 p-2 text-left transition-colors"
          data-active={active}
          onclick={() => pick(item.id)}
        >
          <div class="flex items-center gap-2.5 min-w-0">
            <span class="theme-menu-icon w-8 h-8 flex items-center justify-center shrink-0" style="background: {active ? 'var(--accent-soft)' : 'var(--bg-subtle)'}; color: {active ? 'var(--accent)' : 'var(--text-secondary)'};">
              <FlagIcon locale={item.id} size={20} />
            </span>
            <div class="min-w-0">
              <div class="text-[15px] font-semibold leading-tight text-[var(--text-primary)] truncate">{item.label}</div>
              {#if item.desc}
                <div class="text-[13px] text-[var(--text-muted)] leading-tight mt-0.5 truncate">{item.desc}</div>
              {/if}
            </div>
          </div>
          {#if active}
            <Check size={17} strokeWidth={2.2} style="color: var(--accent);" class="shrink-0" />
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<ActionSheet
  open={mobileSheetOpen}
  title={t('lang.aria')}
  subtitle={t('lang.autoDesc')}
  onClose={() => (mobileSheetOpen = false)}
>
  <div class="space-y-2">
    {#each items as item (item.id)}
      {@const active = item.id === value}
      <button
        type="button"
        class="w-full flex items-center justify-between gap-3 px-4 py-3 rounded-[var(--r-inner)] border text-left transition-colors {active
          ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
          : 'bg-[var(--bg-subtle)] border-[var(--border)]'}"
        onclick={() => pick(item.id)}
      >
        <div class="flex items-center gap-3 min-w-0 flex-1">
          <FlagIcon locale={item.id} size={24} />
          <div class="min-w-0">
            <div class="text-[15px] font-semibold truncate">{item.label}</div>
            {#if item.desc}
              <div class="text-[13px] text-[var(--text-muted)] truncate">{item.desc}</div>
            {/if}
          </div>
        </div>
        {#if active}
          <Check size={17} strokeWidth={2.2} style="color: var(--accent);" class="shrink-0" />
        {/if}
      </button>
    {/each}
  </div>
</ActionSheet>
