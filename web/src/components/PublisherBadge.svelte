<script lang="ts">
  import { HardDrive, Package, Puzzle, User } from '@lucide/svelte';
  import AgentIcon from './AgentIcon.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { PublisherKind } from '../lib/types';

  interface Props {
    publisher?: PublisherKind;
    publisherName?: string;
    showLocal?: boolean;
    compact?: boolean;
  }

  let { publisher = 'local', publisherName, showLocal = false, compact = false }: Props = $props();

  const shouldRender = $derived(publisher !== 'local' || showLocal);
  const isOfficial = $derived(
    publisher === 'anthropic' ||
      publisher === 'openai' ||
      publisher === 'google' ||
      publisher === 'apple'
  );
  const label = $derived(
    publisher === 'anthropic'
      ? t('pub.anthropic')
      : publisher === 'openai'
        ? t('pub.openai')
        : publisher === 'google'
          ? t('pub.google')
          : publisher === 'apple'
            ? t('pub.apple')
            : publisher === 'plugin'
              ? t('pub.plugin', { name: publisherName || 'plugin' })
              : publisher === 'third_party'
                ? t('pub.thirdParty', { name: publisherName || 'external' })
                : publisher === 'custom'
                  ? t('pub.custom')
                  : t('pub.local')
  );
  const pillClass = $derived(
    isOfficial
      ? 'pill-info'
      : publisher === 'plugin'
        ? 'pill-accent'
        : publisher === 'third_party'
          ? 'pill-warn'
          : publisher === 'custom'
            ? 'pill-ok'
            : 'pill-neutral'
  );
  const iconAgent = $derived(
    publisher === 'anthropic'
      ? 'claude'
      : publisher === 'openai'
        ? 'codex'
        : publisher === 'google'
          ? 'antigravity'
          : null
  );
  const tooltip = $derived(
    publisher === 'anthropic'
      ? t('pub.tip.anthropic')
      : publisher === 'openai'
        ? t('pub.tip.openai')
        : publisher === 'google'
          ? t('pub.tip.google')
          : publisher === 'apple'
            ? t('pub.tip.apple')
            : publisher === 'plugin'
              ? t('pub.tip.plugin', { name: publisherName || 'plugin' })
              : publisher === 'third_party'
                ? t('pub.tip.thirdParty', { name: publisherName || 'external' })
                : publisher === 'custom'
                  ? t('pub.tip.custom')
                  : t('pub.tip.local')
  );
</script>

{#if shouldRender}
  <span
    class="pill {pillClass} max-w-full min-w-0 {compact ? '!px-2.5 !text-[12px]' : ''}"
    title={tooltip}
  >
    {#if iconAgent}
      <AgentIcon agent={iconAgent} size={15} />
    {:else if publisher === 'apple'}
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
    {:else if publisher === 'plugin'}
      <Puzzle size={15} strokeWidth={1.9} class="shrink-0" />
    {:else if publisher === 'third_party'}
      <Package size={15} strokeWidth={1.9} class="shrink-0" />
    {:else if publisher === 'custom'}
      <User size={15} strokeWidth={1.9} class="shrink-0" />
    {:else}
      <HardDrive size={15} strokeWidth={1.9} class="shrink-0 opacity-75" />
    {/if}
    <span class="truncate">{label}</span>
  </span>
{/if}
