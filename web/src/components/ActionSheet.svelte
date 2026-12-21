<script lang="ts">
  import { animate } from 'motion';
  import { X } from '@lucide/svelte';
  import { onMount, tick, type Snippet } from 'svelte';
  import { prefersReducedMotion } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { createSheetDrag } from '../lib/sheetDrag';

  interface Props {
    open: boolean;
    title: string;
    subtitle?: string;
    maxWidthClass?: string;
    onClose: () => void;
    headerActions?: Snippet;
    children: Snippet;
    footer?: Snippet;
  }

  let {
    open,
    title,
    subtitle,
    maxWidthClass = 'md:max-w-[28rem]',
    onClose,
    headerActions,
    children,
    footer,
  }: Props = $props();

  let rendered = $state(false);
  let closing = false;
  let backdropEl = $state<HTMLElement | null>(null);
  let panelEl = $state<HTMLElement | null>(null);
  let headerEl = $state<HTMLElement | null>(null);
  let footerEl = $state<HTMLElement | null>(null);
  let bodyScrollEl = $state<HTMLElement | null>(null);
  let bodyInnerEl = $state<HTMLElement | null>(null);
  let heightAnim: ReturnType<typeof animate> | null = null;
  let lastBodyHeight = 0;
  let currentHeight = 0;
  let heightObserver: ResizeObserver | null = null;
  let allowHeightAnim = false;

  function stopHeightAnim() {
    if (heightAnim) {
      heightAnim.stop();
      heightAnim = null;
    }
  }

  function clampedBodyHeight(natural: number): number {
    const headerH = headerEl?.offsetHeight ?? 0;
    const footerH = footerEl?.offsetHeight ?? 0;
    const maxPanel = window.innerHeight * 0.86;
    return Math.max(0, Math.min(natural, Math.floor(maxPanel - headerH - footerH)));
  }

  function detachHeightObserver() {
    heightObserver?.disconnect();
    heightObserver = null;
    stopHeightAnim();
    if (bodyScrollEl) {
      bodyScrollEl.style.height = '';
      bodyScrollEl.style.overflowY = '';
    }
    lastBodyHeight = 0;
    currentHeight = 0;
    allowHeightAnim = false;
  }

  function attachHeightObserver() {
    detachHeightObserver();
    if (!bodyScrollEl || !bodyInnerEl || typeof ResizeObserver === 'undefined') return;
    const initial = clampedBodyHeight(bodyInnerEl.offsetHeight);
    lastBodyHeight = initial;
    currentHeight = initial;
    heightObserver = new ResizeObserver(() => {
      if (!bodyScrollEl || !bodyInnerEl || closing || !allowHeightAnim) return;
      const target = clampedBodyHeight(bodyInnerEl.offsetHeight);
      if (Math.abs(target - lastBodyHeight) < 2) return;
      if (prefersReducedMotion()) {
        lastBodyHeight = target;
        currentHeight = target;
        bodyScrollEl.style.height = '';
        bodyScrollEl.style.overflowY = '';
        return;
      }
      // Animate from the tracked previous/in-flight unscaled height (never post-layout rect).
      const inlineH = parseFloat(bodyScrollEl.style.height);
      const from = Number.isFinite(inlineH) && inlineH > 0 ? inlineH : currentHeight;
      lastBodyHeight = target;
      currentHeight = from;
      stopHeightAnim();
      bodyScrollEl.style.height = `${from}px`;
      bodyScrollEl.style.overflowY = 'hidden';
      const ctrl = animate(
        bodyScrollEl,
        { height: [`${from}px`, `${target}px`] },
        { type: 'spring', stiffness: 360, damping: 36, mass: 0.9 }
      );
      heightAnim = ctrl;
      ctrl.finished
        .then(() => {
          if (heightAnim === ctrl && bodyScrollEl) {
            currentHeight = target;
            bodyScrollEl.style.height = '';
            bodyScrollEl.style.overflowY = '';
            heightAnim = null;
          }
        })
        .catch(() => {});
    });
    heightObserver.observe(bodyInnerEl);
    allowHeightAnim = true;
  }

  const sheetDrag = createSheetDrag({
    getPanel: () => panelEl,
    getBackdrop: () => backdropEl,
    onDismiss: () => onClose(),
  });

  async function runEnter() {
    closing = false;
    rendered = true;
    await tick();
    attachHeightObserver();
    if (prefersReducedMotion()) return;
    const mobile = window.innerWidth < 768;
    if (backdropEl) {
      animate(backdropEl, { opacity: [0, 1] }, { duration: 0.18, ease: 'easeOut' });
    }
    if (panelEl) {
      animate(
        panelEl,
        mobile
          ? { opacity: [0.65, 1], transform: ['translateY(100%)', 'translateY(0%)'] }
          : { opacity: [0, 1], transform: ['scale(0.95) translateY(10px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 400, damping: 40, mass: 1 }
      );
    }
  }

  async function runExit() {
    if (!rendered || closing) return;
    detachHeightObserver();
    if (prefersReducedMotion() || (!panelEl && !backdropEl)) {
      rendered = false;
      return;
    }
    closing = true;
    const mobile = window.innerWidth < 768;
    const jobs: Promise<unknown>[] = [];
    if (backdropEl) {
      jobs.push(
        animate(backdropEl, { opacity: [1, 0] }, { duration: 0.16, ease: 'easeOut' }).finished.catch(() => {})
      );
    }
    if (panelEl) {
      const startTransform = mobile
        ? panelEl.style.transform && panelEl.style.transform !== 'none'
          ? panelEl.style.transform
          : 'translateY(0%)'
        : 'scale(1) translateY(0px)';
      jobs.push(
        animate(
          panelEl,
          mobile
            ? { opacity: [1, 0.5], transform: [startTransform, 'translateY(100%)'] }
            : { opacity: [1, 0], transform: [startTransform, 'scale(0.95) translateY(8px)'] },
          { type: 'spring', visualDuration: 0.18, bounce: 0 }
        ).finished.catch(() => {})
      );
    }
    await Promise.all(jobs);
    if (closing) {
      rendered = false;
      closing = false;
    }
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  $effect(() => {
    if (open) {
      void runEnter();
    } else if (rendered) {
      void runExit();
    }
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (open && e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => {
      detachHeightObserver();
      document.removeEventListener('keydown', onKey);
    };
  });
</script>

{#if rendered}
  <!-- Mobile: native slide-up bottom sheet; Tablet & Desktop: centered rounded modal with motion enter & exit -->
  <div
    use:portal
    bind:this={backdropEl}
    class="fixed inset-0 z-[100] flex items-end md:items-center justify-center md:p-4"
    style="background: rgba(10, 10, 11, 0.54); backdrop-filter: blur(8px); -webkit-backdrop-filter: blur(8px);"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape') onClose();
    }}
  >
    <div
      bind:this={panelEl}
      class="action-sheet-panel relative w-full {maxWidthClass} max-h-[86vh] flex flex-col overflow-hidden"
      style="padding-bottom: env(safe-area-inset-bottom, 0px);"
    >
      <div class="md:hidden sheet-handle absolute top-1.5 left-1/2 -translate-x-1/2 !m-0 pointer-events-none" aria-hidden="true"></div>
      <div
        bind:this={headerEl}
        class="p-[var(--sheet-pad)] border-b border-[var(--border)] space-y-2 touch-none md:touch-auto select-none md:select-auto"
        onpointerdown={sheetDrag.onPointerDown}
        onpointermove={sheetDrag.onPointerMove}
        onpointerup={sheetDrag.onPointerUp}
        onpointercancel={sheetDrag.onPointerCancel}
      >
        <div class="flex items-center justify-between gap-3">
          <h3 class="text-[20px] font-bold tracking-tight m-0 leading-tight min-w-0 truncate pl-3">{title}</h3>
          <div class="flex items-center gap-2 shrink-0">
            {#if headerActions}
              {@render headerActions()}
            {/if}
            <button type="button" class="btn !min-w-0 !px-4 shrink-0" onclick={onClose}>
              <X size={17} strokeWidth={2} />
              {t('common.close')}
            </button>
          </div>
        </div>
        {#if subtitle}
          <p class="text-[14px] text-[var(--text-secondary)] m-0 leading-relaxed pl-3">{subtitle}</p>
        {/if}
      </div>

      <div bind:this={bodyScrollEl} class="overflow-y-auto min-h-0">
        <div bind:this={bodyInnerEl} class="p-[var(--sheet-pad)] space-y-4">
          {@render children()}
        </div>
      </div>

      {#if footer}
        <div bind:this={footerEl} class="p-[var(--sheet-pad)] border-t border-[var(--border)] bg-[var(--bg-card-tint)] flex items-center justify-end gap-2">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}
