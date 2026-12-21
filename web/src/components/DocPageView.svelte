<script lang="ts">
  import {
    ArrowLeft,
    BookOpen,
    Check,
    Copy,
    FileText,
    Info,
    Lightbulb,
    ShieldCheck,
    Trash2,
  } from '@lucide/svelte';
  import { DOC_ORDER, DOC_PAGES } from '../lib/docsContent';
  import { localeState, t } from '../lib/i18n.svelte';
  import type { DocPageId } from '../lib/types';

  interface Props {
    docId: DocPageId;
    onBack: () => void;
    onSelectDoc: (doc: DocPageId) => void;
  }

  let { docId, onBack, onSelectDoc }: Props = $props();

  let copiedUrl = $state<string | null>(null);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  const page = $derived(DOC_PAGES[localeState.resolved][docId]);

  const metaByDoc: Record<
    DocPageId,
    {
      icon: typeof BookOpen;
      labelKey: 'footer.why' | 'footer.manual' | 'footer.uninstall' | 'footer.privacy' | 'footer.terms';
    }
  > = {
    why: { icon: Lightbulb, labelKey: 'footer.why' },
    manual: { icon: BookOpen, labelKey: 'footer.manual' },
    uninstall: { icon: Trash2, labelKey: 'footer.uninstall' },
    privacy: { icon: ShieldCheck, labelKey: 'footer.privacy' },
    terms: { icon: FileText, labelKey: 'footer.terms' },
  };

  const ActiveIcon = $derived(metaByDoc[docId].icon);
  const relatedDocs = $derived(DOC_ORDER.filter((id) => id !== docId));

  async function copyUrl(url: string) {
    try {
      await navigator.clipboard.writeText(url);
    } catch {
      const area = document.createElement('textarea');
      area.value = url;
      area.style.position = 'fixed';
      area.style.opacity = '0';
      document.body.appendChild(area);
      area.select();
      document.execCommand('copy');
      area.remove();
    }
    copiedUrl = url;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copiedUrl = null;
    }, 1800);
  }

  function jumpToSection(id: string) {
    const el = document.getElementById(`doc-sec-${id}`);
    if (el) {
      el.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  }
</script>

<div class="space-y-4 md:space-y-5">
  <!-- Top navigation bar with Back button -->
  <div class="surface-pill-card p-[var(--card-pad)] flex flex-col gap-3 md:flex-row md:flex-wrap md:items-center md:justify-between">
    <button type="button" class="btn w-full md:w-auto justify-center !min-w-0 !px-4" onclick={onBack}>
      <ArrowLeft size={17} strokeWidth={2} class="shrink-0" />
      {t('docs.back')}
    </button>

    <div class="md:hidden h-px w-full bg-[var(--border)]" aria-hidden="true"></div>

    <div class="grid grid-cols-2 gap-2 w-full md:w-auto md:flex md:flex-wrap md:items-center md:gap-2">
      {#each DOC_ORDER as id, idx (id)}
        {@const Icon = metaByDoc[id].icon}
        {@const active = id === docId}
        <button
          type="button"
          class="btn btn-sm w-full md:w-auto justify-center whitespace-nowrap !min-w-0 !px-3 md:!px-3.5 !text-[13.5px] md:!text-[length:var(--text-meta)] {idx === DOC_ORDER.length - 1 ? 'col-span-2 md:col-span-1' : ''} {active ? '!bg-[var(--accent-soft)] !border-[var(--accent)] !text-[var(--accent-strong)]' : ''}"
          aria-current={active ? 'page' : undefined}
          onclick={() => onSelectDoc(id)}
        >
          <Icon size={16} strokeWidth={1.9} class="shrink-0" />
          <span class="truncate">{t(metaByDoc[id].labelKey)}</span>
        </button>
      {/each}
    </div>
  </div>

  <!-- Main page layout: optional sticky TOC on desktop + readable document sheet -->
  <div class="grid gap-4 md:gap-5 lg:grid-cols-[260px_minmax(0,1fr)] items-start min-w-0">
    <aside class="hidden lg:block surface-pill-card p-[var(--card-pad)] sticky top-[78px] space-y-3">
      <div class="print-label px-3.5">{t('docs.contents')}</div>
      <nav class="space-y-1" aria-label={t('docs.contents')}>
        {#each page.sections as sec (sec.id)}
          <button
            type="button"
            class="w-full text-left px-3.5 py-2 rounded-full text-[14px] text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] border-0 bg-transparent cursor-pointer transition-colors leading-snug"
            onclick={() => jumpToSection(sec.id)}
          >
            {sec.heading}
          </button>
        {/each}
      </nav>
    </aside>

    <article class="surface-pill-card p-5 sm:p-7 md:p-9 space-y-7 min-w-0">
      <header class="space-y-3 pb-6 border-b border-[var(--border)]">
        <div class="flex flex-wrap items-center gap-2.5">
          <span class="w-11 h-11 rounded-[var(--r-inner)] bg-[var(--accent-soft)] text-[var(--accent)] flex items-center justify-center shrink-0">
            <ActiveIcon size={21} strokeWidth={1.9} />
          </span>
          <span class="pill pill-neutral">
            {t('docs.updated')}: {page.updated}
          </span>
        </div>
        <h1 class="font-display text-[28px] sm:text-[34px] font-bold tracking-tight leading-tight m-0 text-[var(--text-primary)]">
          {page.title}
        </h1>
        <p class="text-[16px] text-[var(--text-secondary)] leading-relaxed m-0 max-w-[65ch]">
          {page.subtitle}
        </p>

        {#if docId === 'uninstall'}
          <div class="surface-soft p-4 flex items-center gap-3 border-[var(--info)] bg-[var(--info-soft)] mt-2">
            <Info size={21} strokeWidth={2} style="color: var(--info);" class="shrink-0" />
            <p class="text-[14px] text-[var(--text-primary)] leading-relaxed m-0">
              {t('docs.copyHint')}
            </p>
          </div>
        {/if}
      </header>

      <div class="space-y-6">
        {#each page.sections as sec (sec.id)}
          <section id="doc-sec-{sec.id}" class="scroll-mt-24 space-y-3">
            <h2 class="font-display text-[20px] sm:text-[22px] font-bold tracking-tight m-0 text-[var(--text-primary)]">
              {sec.heading}
            </h2>

            {#if sec.paragraphs}
              {#each sec.paragraphs as p}
                <p class="text-[15.5px] text-[var(--text-secondary)] leading-relaxed m-0 max-w-[68ch]">
                  {p}
                </p>
              {/each}
            {/if}

            {#if sec.bullets}
              <ul class="m-0 pl-5 space-y-2 text-[15.5px] text-[var(--text-secondary)] leading-relaxed max-w-[68ch]">
                {#each sec.bullets as b}
                  <li>{b}</li>
                {/each}
              </ul>
            {/if}

            {#if sec.steps}
              <ol class="m-0 pl-5 space-y-2 text-[15.5px] text-[var(--text-secondary)] leading-relaxed max-w-[68ch]">
                {#each sec.steps as s}
                  <li>{s}</li>
                {/each}
              </ol>
            {/if}

            {#if sec.urls && sec.urls.length > 0}
              <div class="grid gap-2.5 sm:grid-cols-2 pt-1">
                {#each sec.urls as u (u.url)}
                  {@const isCopied = copiedUrl === u.url}
                  <div class="surface-soft p-3 pl-4 flex items-center justify-between gap-2.5 min-w-0">
                    <div class="min-w-0">
                      <div class="text-[12.5px] font-semibold text-[var(--text-secondary)]">{u.label}</div>
                      <code class="mono text-[13.5px] text-[var(--text-primary)] block truncate">{u.url}</code>
                    </div>
                    <button
                      type="button"
                      class="btn btn-sm !min-w-0 !px-3.5 shrink-0 {isCopied ? '!bg-[var(--ok-soft)] !border-[var(--ok)] !text-[var(--ok)]' : ''}"
                      onclick={() => void copyUrl(u.url)}
                    >
                      {#if isCopied}
                        <Check size={15} strokeWidth={2.2} />
                        {t('docs.copied')}
                      {:else}
                        <Copy size={15} strokeWidth={1.9} />
                        {t('docs.copyUrl')}
                      {/if}
                    </button>
                  </div>
                {/each}
              </div>
            {/if}

            {#if sec.note}
              <div class="surface-soft px-4 py-3 text-[14px] text-[var(--text-secondary)] leading-relaxed flex items-center gap-3">
                <Info size={21} strokeWidth={2} style="color: var(--info);" class="shrink-0" />
                <span>{sec.note}</span>
              </div>
            {/if}
          </section>
        {/each}
      </div>

      <footer class="pt-6 border-t border-[var(--border)] space-y-5">
        <div class="space-y-3">
          <div class="print-label">{t('docs.related')}</div>
          <div class="grid grid-cols-2 gap-2 sm:flex sm:flex-wrap sm:items-center">
            {#each relatedDocs as id (id)}
              {@const Icon = metaByDoc[id].icon}
              <button
                type="button"
                class="btn btn-sm w-full sm:w-auto justify-center whitespace-nowrap !min-w-0 !px-3 sm:!px-3.5 !text-[13.5px] sm:!text-[length:var(--text-meta)]"
                onclick={() => onSelectDoc(id)}
              >
                <Icon size={16} strokeWidth={1.9} class="shrink-0" />
                <span class="truncate">{t(metaByDoc[id].labelKey)}</span>
              </button>
            {/each}
          </div>
        </div>

        <div class="pt-4 border-t border-[var(--border)] flex">
          <button
            type="button"
            class="btn w-full sm:w-auto justify-center !min-w-0 !px-4"
            onclick={onBack}
          >
            <ArrowLeft size={16} strokeWidth={2} class="shrink-0" />
            {t('docs.back')}
          </button>
        </div>
      </footer>
    </article>
  </div>
</div>
