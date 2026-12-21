<script lang="ts">
  import { BookOpen, FileText, HardDrive, ShieldCheck, Trash2 } from '@lucide/svelte';
  import { t } from '../lib/i18n.svelte';
  import type { DocPageId } from '../lib/types';

  interface Props {
    activeDoc?: DocPageId | null;
    onOpenDoc: (doc: DocPageId) => void;
  }

  let { activeDoc = null, onOpenDoc }: Props = $props();

  const links: Array<{ id: DocPageId; labelKey: 'footer.manual' | 'footer.uninstall' | 'footer.privacy' | 'footer.terms'; icon: typeof BookOpen }> = [
    { id: 'manual', labelKey: 'footer.manual', icon: BookOpen },
    { id: 'uninstall', labelKey: 'footer.uninstall', icon: Trash2 },
    { id: 'privacy', labelKey: 'footer.privacy', icon: ShieldCheck },
    { id: 'terms', labelKey: 'footer.terms', icon: FileText },
  ];

  function handleNav(e: MouseEvent, id: DocPageId) {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    e.preventDefault();
    onOpenDoc(id);
  }
</script>

<footer
  class="surface-pill-card p-[var(--card-pad)] flex flex-col gap-4 md:flex-row md:items-center md:justify-between"
  aria-label="Footer"
>
  <div class="flex flex-wrap items-center gap-3 min-w-0">
    <img
      src="/cissos-icon-192.png"
      alt="Cissos"
      class="w-8 h-8 rounded-[9px] shrink-0 block border border-[var(--border)] bg-white"
      width="32"
      height="32"
    />
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2">
        <span class="font-display font-bold text-[16px] tracking-tight text-[var(--text-primary)]">Cissos</span>
        <span class="pill pill-neutral !text-[12px]">
          <HardDrive size={15} strokeWidth={1.9} class="shrink-0 opacity-75" />
          {t('footer.localBadge')}
        </span>
      </div>
      <p class="text-[13.5px] text-[var(--text-secondary)] m-0 mt-0.5 leading-snug">
        {t('footer.tagline')} · © 2026 Dennis Juman · GNU AGPL v3.0
      </p>
    </div>
  </div>

  <nav class="flex flex-wrap items-center gap-2" aria-label="Documentation and legal">
    {#each links as item (item.id)}
      {@const Icon = item.icon}
      {@const active = activeDoc === item.id}
      <a
        href="/{item.id}"
        class="btn btn-sm !min-w-0 !px-3.5 no-underline {active ? '!bg-[var(--accent-soft)] !border-[var(--accent)] !text-[var(--accent-strong)]' : ''}"
        aria-current={active ? 'page' : undefined}
        onclick={(e) => handleNav(e, item.id)}
      >
        <Icon size={16} strokeWidth={1.9} />
        {t(item.labelKey)}
      </a>
    {/each}
  </nav>
</footer>
