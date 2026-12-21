<script lang="ts">
  import { animate } from 'motion';
  import { onDestroy } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';

  interface Props {
    text: string;
    streaming?: boolean;
  }

  let { text, streaming = false }: Props = $props();

  let revealedLen = $state(0);
  let rafId = 0;
  let lastTailLen = 0;
  let wasStreaming = false;
  let tailEl = $state<HTMLElement | null>(null);
  let tailCtrl: ReturnType<typeof animate> | null = null;

  function stopRaf() {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
  }

  function pulseTail() {
    if (!tailEl || prefersReducedMotion()) return;
    tailCtrl?.stop();
    tailCtrl = animate(
      tailEl,
      { opacity: [0.3, 1] },
      { duration: 0.16, ease: 'easeOut' }
    );
  }

  function stepReveal() {
    rafId = 0;
    const target = text.length;
    if (!streaming || prefersReducedMotion()) {
      revealedLen = target;
      return;
    }
    const remaining = target - revealedLen;
    if (remaining <= 0) return;

    // Adaptive step: token-sized deltas appear right away; large blocks (e.g. Codex) type briskly.
    const step =
      remaining > 180
        ? Math.ceil(remaining * 0.22)
        : remaining > 60
          ? 10
          : remaining > 20
            ? 5
            : remaining > 6
              ? 3
              : remaining;
    revealedLen = Math.min(target, revealedLen + step);
    pulseTail();

    if (revealedLen < target) {
      rafId = requestAnimationFrame(stepReveal);
    }
  }

  $effect(() => {
    const len = text.length;
    const live = streaming;
    if (!live || prefersReducedMotion()) {
      stopRaf();
      revealedLen = len;
      lastTailLen = len;
      wasStreaming = false;
      return;
    }
    if (!wasStreaming) {
      wasStreaming = true;
      // Newly mounted live prose segment starts typing from 0 cleanly.
      if (len > 0 && revealedLen === 0) {
        lastTailLen = 0;
      }
    }
    if (len < revealedLen) {
      revealedLen = len;
      lastTailLen = len;
      return;
    }
    if (len > revealedLen && !rafId) {
      lastTailLen = revealedLen;
      rafId = requestAnimationFrame(stepReveal);
    }
  });

  onDestroy(() => {
    stopRaf();
    tailCtrl?.stop();
  });

  const visibleText = $derived(
    streaming && !prefersReducedMotion() ? text.slice(0, revealedLen) : text
  );

  // Split out the very newest tail slice while streaming so motion softly fades in fresh text.
  const stableText = $derived(
    streaming && revealedLen > lastTailLen ? visibleText.slice(0, lastTailLen) : visibleText
  );
  const freshTail = $derived(
    streaming && revealedLen > lastTailLen ? visibleText.slice(lastTailLen) : ''
  );

  interface TextPart {
    kind: 'plain' | 'code';
    value: string;
  }

  function parseInlineCode(input: string): TextPart[] {
    const out: TextPart[] = [];
    const regex = /`([^`\n]+)`/g;
    let last = 0;
    let match: RegExpExecArray | null;
    while ((match = regex.exec(input)) !== null) {
      if (match.index > last) {
        out.push({ kind: 'plain', value: input.slice(last, match.index) });
      }
      out.push({ kind: 'code', value: match[1] ?? '' });
      last = match.index + match[0].length;
    }
    if (last < input.length) {
      out.push({ kind: 'plain', value: input.slice(last) });
    }
    return out;
  }

  const stableParts = $derived(parseInlineCode(stableText));
</script>

<div class="text-[15.5px] leading-relaxed text-[var(--text-primary)] whitespace-pre-wrap break-words py-0.5">
  {#each stableParts as p, i (`${i}-${p.kind}`)}
    {#if p.kind === 'code'}
      <code class="mono text-[13.5px] px-1.5 py-0.5 rounded-[6px] bg-[var(--accent-soft)] border border-[var(--border)] text-[var(--text-primary)]">{p.value}</code>
    {:else}
      {p.value}
    {/if}
  {/each}{#if freshTail}<span bind:this={tailEl} class="will-change-[opacity]">{freshTail}</span>{/if}{#if streaming}<span class="chat-caret inline-block w-[2px] h-[1em] ml-0.5 align-[-0.14em] rounded-full bg-[var(--text-primary)]" aria-hidden="true"></span>{/if}
</div>

<style>
  .chat-caret {
    animation: chat-caret-blink 0.9s cubic-bezier(0.4, 0, 0.2, 1) infinite;
  }
  @keyframes chat-caret-blink {
    0%, 45% { opacity: 0.9; }
    60%, 100% { opacity: 0.15; }
  }
  @media (prefers-reduced-motion: reduce) {
    .chat-caret {
      animation: none;
      opacity: 0.7;
    }
  }
</style>
