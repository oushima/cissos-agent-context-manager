<script lang="ts">
  import { AGENT_SVG_SPECS } from '../lib/agentIcons';

  interface Props {
    agent: string;
    size?: number;
    className?: string;
    /** Use agent brand color or inherit `currentColor`. */
    colored?: boolean;
  }

  let { agent, size = 16, className = '', colored = true }: Props = $props();

  const spec = $derived(AGENT_SVG_SPECS[agent]);

  const color = $derived.by(() => {
    if (!colored) return 'currentColor';
    if (agent === 'claude') return 'var(--claude)';
    if (agent === 'codex') return 'var(--codex)';
    if (agent === 'antigravity') return 'var(--antigravity)';
    return 'currentColor';
  });
</script>

{#if spec}
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill={color}
    fill-rule={spec.fillRule}
    class="shrink-0 {className}"
    aria-hidden="true"
  >
    <path d={spec.path} clip-rule={spec.clipRule} />
  </svg>
{:else}
  <span
    class="inline-block rounded-full shrink-0 {className}"
    style="width: {Math.max(8, Math.round(size * 0.55))}px; height: {Math.max(8, Math.round(size * 0.55))}px; background: {color};"
    aria-hidden="true"
  ></span>
{/if}
