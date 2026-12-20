<script lang="ts">
  interface Props {
    agent: string;
    size?: number;
    className?: string;
    /** Kept for call-site compatibility; official full-color icons are always used. */
    colored?: boolean;
  }

  let { agent, size = 16, className = '' }: Props = $props();

  // Optical scale factors measured from rendered bounding boxes and filled ink area:
  // claude (100% squircle, 95.6% ink) -> 0.78
  // codex (cropped viewBox, ~66% ink) -> 0.88
  // antigravity (thin arch, 29.6% ink) -> 1.04
  const ICONS: Record<string, { src: string; scale: number }> = {
    claude: { src: '/icons/claude.svg', scale: 0.78 },
    codex: { src: '/icons/codex.svg', scale: 0.88 },
    antigravity: { src: '/icons/antigravity.svg', scale: 1.04 },
  };

  const icon = $derived(ICONS[agent]);
</script>

{#if icon}
  <span
    class="inline-flex items-center justify-center shrink-0 select-none {className}"
    style="width: {size}px; height: {size}px;"
    aria-hidden="true"
  >
    <img
      src={icon.src}
      alt=""
      width={size}
      height={size}
      class="block object-contain pointer-events-none"
      style="width: {size}px; height: {size}px; transform: scale({icon.scale}); transform-origin: center;"
      draggable="false"
    />
  </span>
{:else}
  <span
    class="inline-block rounded-full shrink-0 {className}"
    style="width: {Math.max(8, Math.round(size * 0.55))}px; height: {Math.max(8, Math.round(size * 0.55))}px; background: currentColor;"
    aria-hidden="true"
  ></span>
{/if}
