<script lang="ts">
  import { BookOpen, FileText, HardDrive, Lightbulb, ShieldCheck, Trash2 } from '@lucide/svelte';
  import BrandIcon from './BrandIcon.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { DocPageId } from '../lib/types';

  interface Props {
    activeDoc?: DocPageId | null;
    onOpenDoc: (doc: DocPageId) => void;
  }

  let { activeDoc = null, onOpenDoc }: Props = $props();

  const links: Array<{
    id: DocPageId;
    labelKey: 'footer.why' | 'footer.manual' | 'footer.uninstall' | 'footer.privacy' | 'footer.terms';
    icon: typeof BookOpen;
  }> = [
    { id: 'why', labelKey: 'footer.why', icon: Lightbulb },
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
  class="surface-pill-card p-[var(--card-pad)] flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between"
  aria-label="Footer"
>
  <div class="flex flex-col items-center text-center gap-2.5 sm:flex-row sm:items-center sm:text-left sm:gap-3 min-w-0 flex-1">
    <div class="flex items-center gap-2.5 sm:contents">
      <BrandIcon sizeClass="w-10 h-10 sm:w-[var(--h-control)] sm:h-[var(--h-control)]" radiusClass="rounded-[12px]" px={42} />
      <span class="sm:hidden font-display font-bold text-[17px] tracking-tight text-[var(--text-primary)]">Cissos</span>
    </div>
    <div class="min-w-0 flex flex-col items-center sm:items-start gap-1">
      <div class="flex flex-wrap items-center justify-center sm:justify-start gap-2">
        <span class="hidden sm:inline font-display font-bold text-[16px] tracking-tight text-[var(--text-primary)]">Cissos</span>
        <span class="pill pill-neutral !text-[12px] whitespace-nowrap">
          <HardDrive size={15} strokeWidth={1.9} class="shrink-0 opacity-75" />
          {t('footer.localBadge')}
        </span>
      </div>
      <p class="text-[13px] sm:text-[13.5px] text-[var(--text-secondary)] m-0 leading-snug [text-wrap:balance]">
        {t('footer.tagline')} · © 2026 Dennis Juman · GNU AGPL v3.0
      </p>
    </div>
  </div>

  <nav
    class="grid grid-cols-2 sm:flex sm:flex-wrap items-center gap-2 w-full sm:w-auto lg:flex-nowrap lg:justify-end lg:shrink-0"
    aria-label="Documentation and legal"
  >
    {#each links as item, idx (item.id)}
      {@const Icon = item.icon}
      {@const active = activeDoc === item.id}
      <a
        href="/{item.id}"
        class="btn !min-w-0 !px-3.5 !text-[14px] w-full sm:w-auto justify-center whitespace-nowrap no-underline {idx === links.length - 1 ? 'col-span-2 sm:col-span-1' : ''} {active ? '!bg-[var(--accent-soft)] !border-[var(--accent)] !text-[var(--accent-strong)]' : ''}"
        aria-current={active ? 'page' : undefined}
        onclick={(e) => handleNav(e, item.id)}
      >
        <Icon size={16} strokeWidth={1.9} class="shrink-0" />
        {t(item.labelKey)}
      </a>
    {/each}
  </nav>
</footer>
