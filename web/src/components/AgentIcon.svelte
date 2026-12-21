<script lang="ts">
  interface Props {
    agent: string;
    size?: number;
    className?: string;
    /** Kept for call-site compatibility; official full-color icons are always used. */
    colored?: boolean;
  }

  let { agent, size = 16, className = '' }: Props = $props();

  // Optical scale factors measured from rendered bounding boxes and filled ink area
  // (0.5 * bbox_height + 0.5 * sqrt_ink normalized to ~0.78 across all three marks):
  // claude symbol (100%x100%, 39.7% ink, blend 0.815) -> 0.96
  // codex cropped (98.4%x98.4%, 66.8% ink, blend 0.901) -> 0.87
  // antigravity arch (100%x92.2%, 29.6% ink, blend 0.733) -> 1.06
  const base = import.meta.env.BASE_URL;
  const ICONS: Record<string, { src: string; scale: number }> = {
    claude: { src: `${base}icons/claude.svg`, scale: 0.96 },
    codex: { src: `${base}icons/codex.svg`, scale: 0.87 },
    antigravity: { src: `${base}icons/antigravity.svg`, scale: 1.06 },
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
