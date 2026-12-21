<script lang="ts">
  import { animate } from 'motion';
  import {
    BookOpen,
    Check,
    Cloud,
    CloudAlert,
    FileText,
    HardDrive,
    Layers,
    Monitor,
    Moon,
    Plus,
    ShieldCheck,
    Sun,
    Trash2,
    X,
  } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import FlagIcon from './FlagIcon.svelte';
  import { prefersReducedMotion, syncDisplayLabel } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { DocPageId, LocalePreference, SyncStatus, ThemeMode } from '../lib/types';

  interface Props {
    open: boolean;
    profiles: string[];
    activeProfile: string;
    language: LocalePreference;
    theme: ThemeMode;
    syncStatus: SyncStatus | null;
    isInstalled: boolean;
    onClose: () => void;
    onSelectProfile: (profile: string) => void;
    onCreateProfile: () => void;
    onSelectLanguage: (next: LocalePreference) => void;
    onSelectTheme: (next: ThemeMode) => void;
    onOpenSync: () => void;
    onInstall: () => void;
    onOpenDoc: (doc: DocPageId) => void;
  }

  let {
    open,
    profiles,
    activeProfile,
    language,
    theme,
    syncStatus,
    isInstalled,
    onClose,
    onSelectProfile,
    onCreateProfile,
    onSelectLanguage,
    onSelectTheme,
    onOpenSync,
    onInstall,
    onOpenDoc,
  }: Props = $props();

  let rendered = $state(false);
  let closing = false;
  let backdropEl = $state<HTMLElement | null>(null);
  let panelEl = $state<HTMLElement | null>(null);

  const normalizedProfiles = $derived(profiles.length > 0 ? profiles : [activeProfile || 'personal']);

  const languages = $derived<Array<{ id: LocalePreference; label: string }>>([
    { id: 'auto', label: t('lang.auto') },
    { id: 'en-US', label: 'English (US)' },
    { id: 'nl', label: 'Nederlands' },
    { id: 'ja', label: '日本語' },
  ]);

  const themes = $derived<Array<{ id: ThemeMode; label: string; icon: typeof Monitor }>>([
    { id: 'auto', label: t('theme.auto'), icon: Monitor },
    { id: 'light', label: t('theme.light'), icon: Sun },
    { id: 'dark', label: t('theme.dark'), icon: Moon },
  ]);

  const docs: Array<{
    id: DocPageId;
    labelKey: 'footer.manual' | 'footer.uninstall' | 'footer.privacy' | 'footer.terms';
    icon: typeof BookOpen;
  }> = [
    { id: 'manual', labelKey: 'footer.manual', icon: BookOpen },
    { id: 'uninstall', labelKey: 'footer.uninstall', icon: Trash2 },
    { id: 'privacy', labelKey: 'footer.privacy', icon: ShieldCheck },
    { id: 'terms', labelKey: 'footer.terms', icon: FileText },
  ];

  function formatProfile(id: string): string {
    return id
      .split(/[-_]/g)
      .filter(Boolean)
      .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
      .join(' ');
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  async function runEnter() {
    closing = false;
    rendered = true;
    await tick();
    if (prefersReducedMotion()) return;
    if (backdropEl) {
      animate(backdropEl, { opacity: [0, 1] }, { duration: 0.2, ease: 'easeOut' });
    }
    if (panelEl) {
      animate(
        panelEl,
        { opacity: [0.85, 1], transform: ['translateX(100%)', 'translateX(0%)'] },
        { type: 'spring', stiffness: 400, damping: 40, mass: 0.95 }
      );
    }
  }

  async function runExit() {
    if (!rendered || closing) return;
    if (prefersReducedMotion() || (!panelEl && !backdropEl)) {
      rendered = false;
      return;
    }
    closing = true;
    const jobs: Promise<unknown>[] = [];
    if (backdropEl) {
      jobs.push(
        animate(backdropEl, { opacity: [1, 0] }, { duration: 0.16, ease: 'easeOut' }).finished.catch(() => {})
      );
    }
    if (panelEl) {
      jobs.push(
        animate(
          panelEl,
          { opacity: [1, 0.75], transform: ['translateX(0%)', 'translateX(100%)'] },
          { type: 'spring', visualDuration: 0.2, bounce: 0 }
        ).finished.catch(() => {})
      );
    }
    await Promise.all(jobs);
    if (closing) {
      rendered = false;
      closing = false;
    }
  }

  $effect(() => {
    if (open) void runEnter();
    else if (rendered) void runExit();
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (open && e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  });
</script>

{#if rendered}
  <div
    use:portal
    bind:this={backdropEl}
    class="sm:hidden fixed inset-0 z-[105] flex justify-end"
    style="background: rgba(10, 10, 11, 0.52); backdrop-filter: blur(8px); -webkit-backdrop-filter: blur(8px);"
    role="dialog"
    aria-modal="true"
    aria-label={t('nav.menu')}
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <aside
      bind:this={panelEl}
      class="w-[min(320px,88vw)] h-full bg-[var(--bg-surface)] border-l border-[var(--border-strong)] flex flex-col overflow-hidden"
      style="padding-top: calc(env(safe-area-inset-top, 0px) + min(env(safe-area-inset-top, 0px) * 0.3, 18px)); padding-bottom: env(safe-area-inset-bottom, 0px); padding-right: env(safe-area-inset-right, 0px); --r-inner: 16px;"
    >
      <div class="px-4 py-3.5 border-b border-[var(--border)] flex items-center justify-between gap-3 shrink-0">
        <div class="flex items-center gap-2.5 min-w-0">
          <img
            src="/cissos-icon-192.png"
            alt="Cissos"
            class="w-7 h-7 rounded-[8px] shrink-0 block border border-[var(--border)] bg-white"
            width="28"
            height="28"
          />
          <span class="font-display font-bold text-[19px] tracking-tight truncate">Cissos</span>
        </div>
        <button type="button" class="btn !h-9 !min-w-0 !px-3.5 shrink-0" onclick={onClose}>
          <X size={16} strokeWidth={2} />
          {t('common.close')}
        </button>
      </div>

      <div class="flex-1 overflow-y-auto p-4 space-y-5">
        <!-- Quick Actions: Install & Sync -->
        {#if !isInstalled || syncStatus}
          <div class="space-y-2">
            {#if !isInstalled}
              <button
                type="button"
                class="btn btn-primary w-full justify-center gap-2.5"
                onclick={() => {
                  onClose();
                  onInstall();
                }}
              >
                <img
                  src="/cissos-icon-192.png"
                  alt=""
                  class="w-6 h-6 rounded-[7px] shrink-0 block bg-white shadow-sm"
                  width="24"
                  height="24"
                />
                {t('pwa.installAria')}
              </button>
            {/if}
            {#if syncStatus}
              <button
                type="button"
                class="btn w-full justify-between !px-4"
                onclick={() => {
                  onClose();
                  onOpenSync();
                }}
              >
                <span class="flex items-center gap-2 min-w-0">
                  {#if syncStatus.label === 'synced'}
                    <Cloud size={17} strokeWidth={1.9} style="color: var(--ok);" />
                  {:else if syncStatus.label === 'conflict'}
                    <CloudAlert size={17} strokeWidth={1.9} style="color: var(--err);" />
                  {:else}
                    <HardDrive size={17} strokeWidth={1.9} class="opacity-70" />
                  {/if}
                  <span>{t('nav.sync')}</span>
                </span>
                <span class="text-[13px] text-[var(--text-muted)] font-medium">{syncDisplayLabel(syncStatus.label)}</span>
              </button>
            {/if}
          </div>
        {/if}

        <!-- Appearance -->
        <section class="space-y-2">
          <div class="print-label px-1">{t('theme.aria')}</div>
          <div class="grid grid-cols-3 gap-1.5">
            {#each themes as item (item.id)}
              {@const Icon = item.icon}
              {@const active = theme === item.id}
              <button
                type="button"
                class="h-10 px-2 rounded-full border text-[13px] font-semibold flex items-center justify-center gap-1.5 cursor-pointer transition-colors {active
                  ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent-strong)]'
                  : 'bg-[var(--bg-subtle)] border-[var(--border)] text-[var(--text-secondary)]'}"
                onclick={() => onSelectTheme(item.id)}
              >
                <Icon size={15} strokeWidth={1.9} class="shrink-0" />
                <span class="truncate">{item.label}</span>
              </button>
            {/each}
          </div>
        </section>

        <!-- Language -->
        <section class="space-y-2">
          <div class="print-label px-1">{t('lang.aria')}</div>
          <div class="grid grid-cols-2 gap-1.5">
            {#each languages as item (item.id)}
              {@const active = language === item.id}
              <button
                type="button"
                class="h-10 px-3 rounded-full border text-[13.5px] font-semibold flex items-center justify-between gap-2 cursor-pointer transition-colors {active
                  ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent-strong)]'
                  : 'bg-[var(--bg-subtle)] border-[var(--border)] text-[var(--text-primary)]'}"
                onclick={() => onSelectLanguage(item.id)}
              >
                <span class="flex items-center gap-2 min-w-0">
                  <FlagIcon locale={item.id} size={18} />
                  <span class="truncate">{item.label}</span>
                </span>
                {#if active}
                  <Check size={15} strokeWidth={2.2} class="shrink-0" />
                {/if}
              </button>
            {/each}
          </div>
        </section>

        <!-- Profiles -->
        <section class="space-y-2">
          <div class="flex items-center justify-between px-1">
            <span class="print-label flex items-center gap-1.5">
              <Layers size={15} strokeWidth={1.9} class="opacity-70" />
              {t('profile.aria')}
            </span>
            <button
              type="button"
              class="text-[13px] font-semibold flex items-center gap-1 border-0 bg-transparent cursor-pointer p-0"
              style="color: var(--accent);"
              onclick={() => {
                onClose();
                onCreateProfile();
              }}
            >
              <Plus size={15} strokeWidth={2.2} />
              {t('profile.new')}
            </button>
          </div>
          <div class="space-y-1.5">
            {#each normalizedProfiles as prof (prof)}
              {@const active = prof === activeProfile}
              <button
                type="button"
                class="w-full h-11 px-4 rounded-full border text-[14.5px] font-semibold flex items-center justify-between gap-2 cursor-pointer transition-colors {active
                  ? 'bg-[var(--accent-soft)] border-[var(--accent)] text-[var(--accent-strong)]'
                  : 'bg-[var(--bg-subtle)] border-[var(--border)] text-[var(--text-primary)]'}"
                onclick={() => {
                  onSelectProfile(prof);
                  onClose();
                }}
              >
                <span class="truncate">{formatProfile(prof)}</span>
                {#if active}
                  <Check size={16} strokeWidth={2.2} class="shrink-0" />
                {/if}
              </button>
            {/each}
          </div>
        </section>

        <!-- Docs & Legal -->
        <section class="space-y-1.5 pt-2 border-t border-[var(--border)]">
          {#each docs as item (item.id)}
            {@const Icon = item.icon}
            <button
              type="button"
              class="w-full h-11 px-3.5 rounded-full border border-transparent hover:bg-[var(--bg-subtle)] text-[14.5px] font-medium text-[var(--text-secondary)] flex items-center gap-2.5 cursor-pointer bg-transparent transition-colors"
              onclick={() => {
                onClose();
                onOpenDoc(item.id);
              }}
            >
              <Icon size={17} strokeWidth={1.9} class="shrink-0 opacity-80" />
              <span>{t(item.labelKey)}</span>
            </button>
          {/each}
        </section>
      </div>
    </aside>
  </div>
{/if}
