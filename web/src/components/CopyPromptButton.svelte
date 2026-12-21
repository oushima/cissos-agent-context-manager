<script lang="ts">
  import { Check, MessageSquare, MessageSquarePlus } from '@lucide/svelte';
  import { animate } from 'motion';
  import { onDestroy } from 'svelte';
  import { copyPromptText } from '../lib/agentPrompts';
  import { prefersReducedMotion } from '../lib/api';
  import { openChatWithPrompt } from '../lib/chatStore.svelte';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    prompt: string;
    label?: string;
    size?: 'sm' | 'md';
    fullWidth?: boolean;
    mobileGrid?: boolean;
    className?: string;
    iconOnly?: boolean;
  }

  let {
    prompt,
    label,
    size = 'sm',
    fullWidth = false,
    mobileGrid = false,
    className = '',
    iconOnly = false,
  }: Props = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | null = null;
  let btnEl = $state<HTMLButtonElement | null>(null);
  let idleEl = $state<HTMLSpanElement | null>(null);
  let doneEl = $state<HTMLSpanElement | null>(null);
  let anims: Array<ReturnType<typeof animate>> = [];

  const idleLabel = $derived(label ?? t('prompt.askAgent'));
  const doneLabel = $derived(t('prompt.copied'));
  const ariaText = $derived(copied ? doneLabel : idleLabel);
  const iconSize = $derived(size === 'sm' ? 15 : 17);

  function stopAnims() {
    for (const ctrl of anims) ctrl.stop();
    anims = [];
  }

  function animateState(nextCopied: boolean) {
    stopAnims();
    if (prefersReducedMotion()) return;
    if (btnEl) {
      anims.push(
        animate(
          btnEl,
          { transform: ['scale(0.95)', 'scale(1)'] },
          { type: 'spring', stiffness: 460, damping: 28, mass: 0.7 }
        )
      );
    }
    const incoming = nextCopied ? doneEl : idleEl;
    const outgoing = nextCopied ? idleEl : doneEl;
    if (outgoing) {
      anims.push(
        animate(
          outgoing,
          { opacity: [1, 0], transform: ['translateY(0px) scale(1)', 'translateY(-6px) scale(0.96)'] },
          { duration: 0.14, ease: 'easeIn' }
        )
      );
    }
    if (incoming) {
      anims.push(
        animate(
          incoming,
          { opacity: [0, 1], transform: ['translateY(6px) scale(0.96)', 'translateY(0px) scale(1)'] },
          { type: 'spring', stiffness: 420, damping: 30, mass: 0.8 }
        )
      );
    }
  }

  async function handleCopy(e: MouseEvent) {
    e.stopPropagation();
    const ok = await copyPromptText(prompt);
    if (!ok) return;
    const wasCopied = copied;
    copied = true;
    if (!wasCopied) {
      animateState(true);
    } else if (btnEl && !prefersReducedMotion()) {
      stopAnims();
      if (doneEl) {
        doneEl.style.opacity = '1';
        doneEl.style.transform = '';
      }
      if (idleEl) {
        idleEl.style.opacity = '0';
        idleEl.style.transform = '';
      }
      anims.push(
        animate(
          btnEl,
          { transform: ['scale(0.95)', 'scale(1)'] },
          { type: 'spring', stiffness: 460, damping: 28, mass: 0.7 }
        )
      );
    }
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      copied = false;
      animateState(false);
    }, 1800);
  }

  onDestroy(() => {
    if (timer) clearTimeout(timer);
    stopAnims();
  });
</script>

<span class="{mobileGrid ? 'flex flex-col gap-2 w-full sm:inline-flex sm:flex-row sm:w-auto sm:items-center sm:gap-1.5' : `inline-flex items-center gap-1.5 ${fullWidth ? 'w-full' : ''}`}">
  <button
    type="button"
    class="btn btn-primary shrink-0 !min-w-0 {mobileGrid ? 'w-full sm:w-auto justify-center' : ''} {size === 'sm' ? 'btn-sm !px-3' : '!px-3.5'}"
    aria-label={t('chat.runInChat')}
    title={t('chat.runInChat')}
    onclick={(e) => {
      e.stopPropagation();
      openChatWithPrompt(prompt, true);
    }}
  >
    <MessageSquare size={iconSize} strokeWidth={2} />
    {#if !iconOnly}
      <span>{t('chat.runInChat')}</span>
    {/if}
  </button>
  <button
    bind:this={btnEl}
    type="button"
    class="btn shrink-0 !min-w-0 overflow-hidden {mobileGrid ? 'w-full sm:w-auto justify-center' : ''} {size === 'sm' ? 'btn-sm !px-3' : '!px-4'} {fullWidth ? 'flex-1' : ''} {copied ? '!bg-[var(--ok-soft)] !border-[var(--ok)] !text-[var(--ok)]' : ''} {className}"
  title={t('prompt.tooltip')}
  aria-label={iconOnly ? ariaText : undefined}
  onclick={(e) => void handleCopy(e)}
>
  <span class="grid place-items-center">
    <span
      bind:this={idleEl}
      class="col-start-1 row-start-1 inline-flex items-center justify-center gap-1.5 whitespace-nowrap {copied ? 'opacity-0 pointer-events-none' : 'opacity-100'}"
      aria-hidden={copied}
    >
      <MessageSquarePlus size={iconSize} strokeWidth={1.9} />
      {#if !iconOnly}
        <span>{idleLabel}</span>
      {/if}
    </span>
    <span
      bind:this={doneEl}
      class="col-start-1 row-start-1 inline-flex items-center justify-center gap-1.5 whitespace-nowrap {copied ? 'opacity-100' : 'opacity-0 pointer-events-none'}"
      aria-hidden={!copied}
    >
      <Check size={iconSize} strokeWidth={2.2} />
      {#if !iconOnly}
        <span>{doneLabel}</span>
      {/if}
    </span>
  </span>
</button>
</span>
