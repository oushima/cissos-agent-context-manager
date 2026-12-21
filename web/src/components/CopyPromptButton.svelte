<script lang="ts">
  import { Check, MessageSquarePlus } from '@lucide/svelte';
  import { onDestroy } from 'svelte';
  import { copyPromptText } from '../lib/agentPrompts';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    prompt: string;
    label?: string;
    size?: 'sm' | 'md';
    fullWidth?: boolean;
    className?: string;
    iconOnly?: boolean;
  }

  let {
    prompt,
    label,
    size = 'sm',
    fullWidth = false,
    className = '',
    iconOnly = false,
  }: Props = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  const textLabel = $derived(copied ? t('prompt.copied') : label ?? t('prompt.askAgent'));

  async function handleCopy(e: MouseEvent) {
    e.stopPropagation();
    const ok = await copyPromptText(prompt);
    if (!ok) return;
    copied = true;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      copied = false;
    }, 1800);
  }

  onDestroy(() => {
    if (timer) clearTimeout(timer);
  });
</script>

<button
  type="button"
  class="btn shrink-0 !min-w-0 {size === 'sm' ? 'btn-sm !px-3' : '!px-4'} {fullWidth ? 'w-full' : ''} {copied ? '!bg-[var(--ok-soft)] !border-[var(--ok)] !text-[var(--ok)]' : ''} {className}"
  title={t('prompt.tooltip')}
  aria-label={iconOnly ? textLabel : undefined}
  onclick={(e) => void handleCopy(e)}
>
  {#if copied}
    <Check size={size === 'sm' ? 15 : 17} strokeWidth={2.2} />
  {:else}
    <MessageSquarePlus size={size === 'sm' ? 15 : 17} strokeWidth={1.9} />
  {/if}
  {#if !iconOnly}
    <span>{textLabel}</span>
  {/if}
</button>
