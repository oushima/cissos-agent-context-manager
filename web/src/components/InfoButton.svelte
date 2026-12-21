<script lang="ts">
  import { Info } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import { HELP_TOPICS, type HelpTopicId } from '../lib/helpTopics';
  import { localeState, t } from '../lib/i18n.svelte';

  interface Props {
    topic: HelpTopicId;
    /** Match sibling controls: 'btn' next to action buttons, 'subtle' next to neutral pills/tabs. */
    variant?: 'btn' | 'subtle';
    /** Optional custom click handler (e.g. inline toggle inside another ActionSheet). */
    onToggle?: () => void;
    expanded?: boolean;
  }

  let { topic, variant = 'btn', onToggle, expanded = false }: Props = $props();
  let open = $state(false);

  const content = $derived(HELP_TOPICS[localeState.resolved][topic]);

  function handleClick(e: MouseEvent) {
    e.stopPropagation();
    if (onToggle) {
      onToggle();
    } else {
      open = true;
    }
  }
</script>

<button
  type="button"
  class="btn !w-[var(--h-control)] !h-[var(--h-control)] !min-w-0 !p-0 shrink-0 {expanded || open
    ? '!bg-[var(--accent-soft)] !border-[var(--accent)] !text-[var(--accent-strong)]'
    : variant === 'subtle'
      ? '!bg-[var(--bg-subtle)] !border-[var(--border)] !text-[var(--text-secondary)] hover:!border-[var(--border-strong)] hover:!text-[var(--text-primary)]'
      : ''}"
  aria-label="{t('help.explain')}: {content.title}"
  aria-expanded={onToggle ? expanded : open}
  title="{t('help.explain')}: {content.title}"
  onclick={handleClick}
>
  <Info size={18} strokeWidth={1.9} />
</button>

{#if !onToggle}
  <ActionSheet
    {open}
    title={content.title}
    subtitle={content.subtitle}
    maxWidthClass="md:max-w-[32rem]"
    onClose={() => (open = false)}
  >
    <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
      {content.summary}
    </p>

    <div class="space-y-2">
      {#each content.items as item (item.term)}
        <div class="surface-soft px-4 py-3 space-y-1">
          <div class="text-[14.5px] font-semibold text-[var(--text-primary)] leading-snug">
            {item.term}
          </div>
          <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
            {item.meaning}
          </p>
        </div>
      {/each}
    </div>

    {#if content.tip}
      <div class="surface-soft px-4 py-3 text-[13.5px] text-[var(--text-secondary)] leading-relaxed flex items-start gap-2.5">
        <Info size={16} strokeWidth={1.9} style="color: var(--info);" class="shrink-0 mt-0.5" />
        <span>{content.tip}</span>
      </div>
    {/if}

    {#snippet footer()}
      <button type="button" class="btn btn-primary" onclick={() => (open = false)}>
        {t('help.gotIt')}
      </button>
    {/snippet}
  </ActionSheet>
{/if}
