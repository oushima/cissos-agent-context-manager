<script lang="ts">
  import { HardDrive, Puzzle } from '@lucide/svelte';
  import AgentIcon from './AgentIcon.svelte';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    publisher?: 'anthropic' | 'openai' | 'google' | 'plugin' | 'local';
    publisherName?: string;
    showLocal?: boolean;
    compact?: boolean;
  }

  let { publisher = 'local', publisherName, showLocal = false, compact = false }: Props = $props();

  const shouldRender = $derived(publisher !== 'local' || showLocal);
  const label = $derived(
    publisher === 'anthropic'
      ? t('pub.anthropic')
      : publisher === 'openai'
        ? t('pub.openai')
        : publisher === 'google'
          ? t('pub.google')
          : publisher === 'plugin'
            ? t('pub.plugin', { name: publisherName || 'plugin' })
            : t('pub.local')
  );
  const pillClass = $derived(
    publisher === 'anthropic' || publisher === 'openai' || publisher === 'google'
      ? 'pill-info'
      : publisher === 'plugin'
        ? 'pill-accent'
        : 'pill-neutral'
  );
  const iconAgent = $derived(
    publisher === 'anthropic' ? 'claude' : publisher === 'openai' ? 'codex' : publisher === 'google' ? 'antigravity' : null
  );
</script>

{#if shouldRender}
  <span
    class="pill {pillClass} {compact ? '!px-2.5 !text-[12px]' : ''}"
    title={publisher === 'local'
      ? 'No official vendor marker found on disk'
      : `Detected on disk: ${publisher}${publisherName ? ` (${publisherName})` : ''}`}
  >
    {#if iconAgent}
      <AgentIcon agent={iconAgent} size={15} />
    {:else if publisher === 'plugin'}
      <Puzzle size={15} strokeWidth={1.9} class="shrink-0" />
    {:else}
      <HardDrive size={15} strokeWidth={1.9} class="shrink-0 opacity-75" />
    {/if}
    <span>{label}</span>
  </span>
{/if}
