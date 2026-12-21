<script lang="ts">
  import { Info } from '@lucide/svelte';
  import HelpTopicSheet from './HelpTopicSheet.svelte';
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
  <HelpTopicSheet {open} {topic} onClose={() => (open = false)} />
{/if}
