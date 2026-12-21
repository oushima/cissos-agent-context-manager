<script lang="ts">
  const base = import.meta.env.BASE_URL;

  interface Props {
    sizeClass?: string;
    radiusClass?: string;
    alt?: string;
    px?: number;
    border?: boolean;
  }

  let {
    sizeClass = 'w-8 h-8',
    radiusClass = 'rounded-[9px]',
    alt = 'Cissos',
    px = 32,
    border = true,
  }: Props = $props();
</script>

<img
  src="{base}cissos-icon-192.png"
  {alt}
  class="brand-icon-light {sizeClass} {radiusClass} shrink-0 {border ? 'border border-[var(--border)]' : ''} bg-white"
  width={px}
  height={px}
/>
<img
  src="{base}cissos-icon-dark-192.png"
  {alt}
  class="brand-icon-dark {sizeClass} {radiusClass} shrink-0 {border ? 'border border-[var(--border)]' : ''} bg-[#111113]"
  width={px}
  height={px}
/>
