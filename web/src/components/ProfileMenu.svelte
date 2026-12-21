<script lang="ts">
  import { animate } from 'motion';
  import { Check, ChevronDown, Layers, Plus } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import ActionSheet from './ActionSheet.svelte';
  import { postCreateProfile, prefersReducedMotion } from '../lib/api';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    profiles: string[];
    value: string;
    onChange: (profile: string, updatedList?: string[]) => void;
  }

  let { profiles, value, onChange }: Props = $props();
  let open = $state(false);
  let rendered = $state(false);
  let mobileSheetOpen = $state(false);
  let createOpen = $state(false);
  let newName = $state('');
  let creating = $state(false);
  let formError = $state<string | null>(null);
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

  function toggleTrigger() {
    if (window.innerWidth < 768) {
      mobileSheetOpen = true;
      return;
    }
    if (open) void closeMenu();
    else void openMenu();
  }

  function pick(profile: string) {
    onChange(profile);
    mobileSheetOpen = false;
    void closeMenu();
  }

  function openCreate() {
    mobileSheetOpen = false;
    void closeMenu();
    newName = '';
    formError = null;
    createOpen = true;
  }

  async function submitCreate() {
    const cleaned = newName.trim().toLowerCase();
    if (!cleaned) {
      formError = 'Enter a short profile name such as work or client.';
      return;
    }
    creating = true;
    formError = null;
    try {
      const res = await postCreateProfile(cleaned);
      onChange(res.active_profile, res.profiles);
      createOpen = false;
      newName = '';
    } catch (e) {
      formError = e instanceof Error ? e.message : 'Could not create profile.';
    } finally {
      creating = false;
    }
  }

  onMount(() => {
    const onDocClick = (e: MouseEvent) => {
      if (open && rootEl && !rootEl.contains(e.target as Node)) {
        void closeMenu();
      }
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
    class="btn !h-9 !min-w-0 !px-3.5 md:!h-[var(--h-control)] md:!px-4 gap-2"
    aria-haspopup="menu"
    aria-expanded={open || mobileSheetOpen}
    aria-label="Rule profile"
    title="Switch or create rule profiles"
    onclick={toggleTrigger}
  >
    <Layers size={17} strokeWidth={1.9} class="opacity-70 shrink-0" />
    <span class="truncate max-w-[92px] sm:max-w-none">{currentLabel}</span>
    <ChevronDown size={16} strokeWidth={1.9} class="opacity-65 transition-transform duration-150 shrink-0 {open || mobileSheetOpen ? 'rotate-180' : ''}" />
  </button>

  <!-- Tablet & Desktop custom animated dropdown -->
  {#if rendered}
    <div
      bind:this={menuEl}
      role="menu"
      aria-label="Rule profiles"
      class="hidden md:block theme-menu absolute left-0 mt-2 w-60 max-w-[calc(100vw-24px)] p-1.5 space-y-1 z-50"
      style="transform-origin: top left;"
    >
      {#each normalizedProfiles as prof (prof)}
        {@const active = prof === value}
        <button
          type="button"
          role="menuitemradio"
          aria-checked={active}
          class="theme-menu-item w-full flex items-center justify-between gap-3 px-3 py-2 text-left transition-colors"
          data-active={active}
          onclick={() => pick(prof)}
        >
          <div class="min-w-0 flex-1">
            <div class="text-[15px] font-semibold text-[var(--text-primary)] truncate">{formatLabel(prof)}</div>
            <div class="text-[13px] text-[var(--text-muted)] truncate">
              {prof === 'personal' ? t('profile.defaultDesc') : t('profile.customDesc')}
            </div>
          </div>
          {#if active}
            <Check size={17} strokeWidth={2.2} style="color: var(--accent);" class="shrink-0" />
          {/if}
        </button>
      {/each}

      <div class="mt-1 pt-1 border-t border-[var(--border)]">
        <button
          type="button"
          role="menuitem"
          class="theme-menu-item w-full flex items-center gap-2.5 px-3 py-2 text-left text-[14px] font-semibold"
          style="color: var(--accent);"
          onclick={openCreate}
        >
          <span class="w-6 h-6 rounded-full flex items-center justify-center shrink-0" style="background: var(--accent-soft);">
            <Plus size={15} strokeWidth={2.3} />
          </span>
          {t('profile.new')}
        </button>
      </div>
    </div>
  {/if}
</div>

<!-- Mobile native slide-up profile picker -->
<ActionSheet
  open={mobileSheetOpen}
  title={t('profile.title')}
  subtitle={t('profile.subtitle')}
  onClose={() => (mobileSheetOpen = false)}
>
  <div class="space-y-2">
    {#each normalizedProfiles as prof (prof)}
      {@const active = prof === value}
      <button
        type="button"
        class="w-full flex items-center justify-between gap-3 px-4 py-3 rounded-[var(--r-inner)] border text-left transition-colors {active
          ? 'bg-[var(--accent-soft)] border-[var(--accent)]'
          : 'bg-[var(--bg-subtle)] border-[var(--border)]'}"
        onclick={() => pick(prof)}
      >
        <div class="min-w-0 flex-1">
          <div class="text-[15px] font-semibold truncate">{formatLabel(prof)}</div>
          <div class="text-[13px] text-[var(--text-muted)]">
            {prof === 'personal' ? t('profile.defaultDesc') : t('profile.customDesc')}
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
  {#snippet footer()}
    <button type="button" class="btn btn-primary w-full" onclick={openCreate}>{t('profile.new')}</button>
  {/snippet}
</ActionSheet>

<!-- Cross-device Create Profile modal/sheet -->
<ActionSheet
  open={createOpen}
  title={t('profile.newTitle')}
  subtitle={t('profile.newSubtitle')}
  onClose={() => (createOpen = false)}
>
  <form
    class="space-y-3"
    onsubmit={(e) => {
      e.preventDefault();
      void submitCreate();
    }}
  >
    <label class="block space-y-1.5">
      <span class="print-label">{t('profile.nameLabel')}</span>
      <input
        type="text"
        class="h-[var(--h-control)] px-4 w-full"
        placeholder="work"
        bind:value={newName}
        aria-label={t('profile.nameLabel')}
      />
    </label>
    {#if formError}
      <div class="text-[14px] text-[var(--err)] font-medium">{formError}</div>
    {/if}
  </form>
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (createOpen = false)}>{t('common.cancel')}</button>
    <button type="button" class="btn btn-primary" disabled={creating} onclick={() => void submitCreate()}>
      {creating ? t('profile.creating') : t('profile.create')}
    </button>
  {/snippet}
</ActionSheet>
