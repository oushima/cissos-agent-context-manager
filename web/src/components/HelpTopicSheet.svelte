<script lang="ts">
  import { Check, Info } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import HelpItemIcon from './HelpItemIcon.svelte';
  import { HELP_TOPICS, type HelpTopicId } from '../lib/helpTopics';
  import { localeState, t } from '../lib/i18n.svelte';

  interface Props {
    open: boolean;
    topic: HelpTopicId;
    onClose: () => void;
  }

  let { open, topic, onClose }: Props = $props();
  const content = $derived(HELP_TOPICS[localeState.resolved][topic]);
</script>

<ActionSheet
  {open}
  title={content.title}
  subtitle={content.subtitle}
  maxWidthClass="md:max-w-[32rem]"
  {onClose}
>
  <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
    {content.summary}
  </p>

  <div class="space-y-2">
    {#each content.items as item (item.term)}
      <div class="surface-soft px-4 py-3 flex items-start gap-3">
        <HelpItemIcon name={item.icon} size={17} />
        <div class="space-y-1 min-w-0">
          <div class="text-[14.5px] font-semibold text-[var(--text-primary)] leading-snug">
            {item.term}
          </div>
          <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
            {item.meaning}
          </p>
        </div>
      </div>
    {/each}
  </div>

  {#if content.tip}
    <div class="surface-soft px-4 py-3 flex items-start gap-3">
      <Info size={17} strokeWidth={1.9} class="shrink-0 text-[var(--text-secondary)] mt-0.5" />
      <div class="space-y-1 min-w-0">
        <div class="text-[14.5px] font-semibold text-[var(--text-primary)] leading-snug">
          {t('help.tip')}
        </div>
        <p class="text-[14px] text-[var(--text-secondary)] leading-relaxed m-0">
          {content.tip}
        </p>
      </div>
    </div>
  {/if}

  {#snippet footer()}
    <button type="button" class="btn btn-primary" onclick={onClose}>
      <Check size={17} strokeWidth={2} />
      {t('help.gotIt')}
    </button>
  {/snippet}
</ActionSheet>
