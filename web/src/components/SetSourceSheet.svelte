<script lang="ts">
  import { LoaderCircle, Package, Puzzle, RotateCcw, ShieldAlert, User } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import CheckboxPill from './CheckboxPill.svelte';
  import CopyPromptButton from './CopyPromptButton.svelte';
  import { buildIdentifySourcePrompt } from '../lib/agentPrompts';
  import { postSetEntrySource } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { PublisherKind } from '../lib/types';

  export interface SourceTargetEntry {
    path: string;
    label: string;
    publisher: PublisherKind;
    publisherName?: string;
  }

  interface Props {
    open: boolean;
    project: string;
    entry: SourceTargetEntry | null;
    onClose: () => void;
    onSaved: () => void;
  }

  let { open, project, entry, onClose, onSaved }: Props = $props();

  let selected = $state<PublisherKind>('custom');
  let customName = $state('');
  let saving = $state(false);
  let errorMsg = $state<string | null>(null);

  const options: PublisherKind[] = [
    'custom',
    'third_party',
    'apple',
    'anthropic',
    'openai',
    'google',
    'plugin',
  ];

  function optionLabel(opt: PublisherKind): string {
    switch (opt) {
      case 'custom':
        return t('pub.custom');
      case 'apple':
        return t('pub.apple');
      case 'anthropic':
        return t('pub.anthropic');
      case 'openai':
        return t('pub.openai');
      case 'google':
        return t('pub.google');
      case 'plugin':
        return t('pub.filter.plugin');
      case 'third_party':
        return t('pub.filter.thirdParty');
      default:
        return t('pub.local');
    }
  }

  $effect(() => {
    if (open && entry) {
      selected = entry.publisher === 'local' ? 'custom' : entry.publisher;
      customName = entry.publisherName ?? '';
      errorMsg = null;
    }
  });

  const identifyPrompt = $derived(
    entry ? buildIdentifySourcePrompt(entry, project) : ''
  );

  async function save(pub: PublisherKind | null) {
    if (!entry || !project || saving) return;
    saving = true;
    errorMsg = null;
    try {
      await postSetEntrySource(
        project,
        entry.path,
        pub,
        pub === 'third_party' || pub === 'plugin' ? customName : null
      );
      onSaved();
      onClose();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : 'Failed to save source';
    } finally {
      saving = false;
    }
  }
</script>

<ActionSheet
  {open}
  title={t('src.title')}
  subtitle={t('src.subtitle')}
  maxWidthClass="md:max-w-[38rem]"
  {onClose}
>
  {#if errorMsg}
    <div class="surface-soft p-3.5 border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)] text-[14px] flex items-center gap-2.5">
      <ShieldAlert size={16} strokeWidth={2} class="shrink-0" />
      <span>{errorMsg}</span>
    </div>
  {/if}

  {#if entry}
    <div class="surface-soft p-3.5 flex flex-col sm:flex-row sm:flex-wrap sm:items-center sm:justify-between gap-2.5">
      <div class="min-w-0 flex-1">
        <div class="mono text-[14px] font-semibold truncate">{entry.label}</div>
        <div class="mono text-[12px] text-[var(--text-muted)] truncate mt-0.5">{entry.path}</div>
      </div>
      <div class="w-full sm:w-auto">
        <CopyPromptButton prompt={identifyPrompt} label={t('src.askAgent')} size="sm" mobileGrid={true} />
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2" role="radiogroup" aria-label={t('src.title')}>
      {#each options as opt (opt)}
        <CheckboxPill
          checked={selected === opt}
          label={optionLabel(opt)}
          onchange={() => (selected = opt)}
        >
          {#snippet leading()}
            {#if opt === 'anthropic'}
              <AgentIcon agent="claude" size={15} />
            {:else if opt === 'openai'}
              <AgentIcon agent="codex" size={15} />
            {:else if opt === 'google'}
              <AgentIcon agent="antigravity" size={15} />
            {:else if opt === 'apple'}
              <svg
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="currentColor"
                aria-hidden="true"
                class="shrink-0 text-[var(--text-primary)] -mt-[1px]"
              >
                <path
                  d="M18.71 19.5C17.88 20.74 17 21.95 15.66 21.97C14.32 22 13.89 21.18 12.37 21.18C10.84 21.18 10.37 21.95 9.09997 22C7.78997 22.05 6.79997 20.68 5.95997 19.47C4.24997 17 2.93997 12.45 4.69997 9.39C5.56997 7.87 7.12997 6.91 8.81997 6.88C10.1 6.86 11.32 7.75 12.11 7.75C12.89 7.75 14.37 6.68 15.92 6.84C16.57 6.87 18.39 7.1 19.56 8.82C19.47 8.88 17.39 10.1 17.41 12.63C17.44 15.65 20.06 16.66 20.09 16.67C20.06 16.74 19.67 18.11 18.71 19.5ZM13 3.5C13.73 2.67 14.94 2.04 15.94 2C16.07 3.17 15.6 4.35 14.9 5.19C14.21 6.04 13.07 6.7 11.95 6.61C11.8 5.46 12.36 4.26 13 3.5Z"
                />
              </svg>
            {:else if opt === 'plugin'}
              <Puzzle size={15} strokeWidth={1.9} class="shrink-0 opacity-80" />
            {:else if opt === 'third_party'}
              <Package size={15} strokeWidth={1.9} class="shrink-0 opacity-80" />
            {:else}
              <User size={15} strokeWidth={1.9} class="shrink-0 opacity-80" />
            {/if}
          {/snippet}
        </CheckboxPill>
      {/each}
    </div>

    {#if selected === 'third_party' || selected === 'plugin'}
      <div class="space-y-1.5">
        <input
          type="text"
          class="h-[var(--h-control)] w-full px-3.5"
          placeholder={selected === 'plugin' ? t('src.pluginPlaceholder') : t('src.namePlaceholder')}
          bind:value={customName}
        />
      </div>
    {/if}
  {/if}

  {#snippet footer()}
    <button
      type="button"
      class="btn !px-3.5 mr-auto"
      disabled={saving}
      onclick={() => void save(null)}
    >
      <RotateCcw size={16} strokeWidth={1.9} />
      {t('src.reset')}
    </button>
    <button type="button" class="btn !px-4" onclick={onClose} disabled={saving}>
      {t('del.cancel')}
    </button>
    <button
      type="button"
      class="btn btn-primary !px-5"
      disabled={saving}
      onclick={() => void save(selected)}
    >
      {#if saving}
        <LoaderCircle size={16} strokeWidth={2} class="animate-spin" />
        {t('src.saving')}
      {:else}
        {t('src.save')}
      {/if}
    </button>
  {/snippet}
</ActionSheet>
