import { animate } from 'motion';
import { prefersReducedMotion } from './api';

export interface SheetDragOptions {
  getPanel: () => HTMLElement | null;
  getBackdrop: () => HTMLElement | null;
  onDismiss: () => void;
}

/**
 * Mobile bottom-sheet drag-to-dismiss gesture.
 * Attached to the sheet's top grab zone (handle + header) and active below 768px.
 */
export function createSheetDrag(opts: SheetDragOptions) {
  let activePointerId: number | null = null;
  let startY = 0;
  let lastY = 0;
  let lastT = 0;
  let velocity = 0;
  let dragging = false;

  function onPointerDown(e: PointerEvent) {
    if (window.innerWidth >= 768) return;
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, a, input, select, textarea, [role="tab"]')) return;

    const panel = opts.getPanel();
    if (!panel) return;

    activePointerId = e.pointerId;
    startY = e.clientY;
    lastY = e.clientY;
    lastT = performance.now();
    velocity = 0;
    dragging = false;
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      // Ignore synthetic pointer events.
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (activePointerId !== e.pointerId) return;
    const dy = e.clientY - startY;
    if (!dragging) {
      if (Math.abs(dy) < 5) return;
      dragging = true;
    }

    const now = performance.now();
    const dt = Math.max(1, now - lastT);
    velocity = (e.clientY - lastY) / dt;
    lastY = e.clientY;
    lastT = now;

    const panel = opts.getPanel();
    const backdrop = opts.getBackdrop();
    if (!panel) return;

    const offset = dy >= 0 ? dy : -Math.min(18, Math.pow(-dy, 0.72));
    panel.style.transform = `translate3d(0, ${offset}px, 0)`;
    if (backdrop && dy >= 0) {
      const progress = Math.min(1, dy / Math.max(260, panel.offsetHeight * 0.7));
      backdrop.style.opacity = String(1 - progress * 0.7);
    }
  }

  function finish(e: PointerEvent) {
    if (activePointerId !== e.pointerId) return;
    const wasDragging = dragging;
    const dy = e.clientY - startY;
    const vy = velocity;
    activePointerId = null;
    dragging = false;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // Ignore if already released.
    }
    if (!wasDragging) return;

    const panel = opts.getPanel();
    const backdrop = opts.getBackdrop();
    if (!panel) return;

    const threshold = Math.min(130, panel.offsetHeight * 0.24);
    if (dy > threshold || (dy > 48 && vy > 0.55)) {
      opts.onDismiss();
      return;
    }

    if (prefersReducedMotion()) {
      panel.style.transform = 'translate3d(0, 0, 0)';
      if (backdrop) backdrop.style.opacity = '1';
      return;
    }
    animate(
      panel,
      { transform: [`translate3d(0, ${Math.max(-18, dy)}px, 0)`, 'translate3d(0, 0, 0)'] },
      { type: 'spring', stiffness: 420, damping: 38, mass: 1 }
    );
    if (backdrop) {
      animate(backdrop, { opacity: [Number(backdrop.style.opacity || 1), 1] }, { duration: 0.18, ease: 'easeOut' });
    }
  }

  return {
    onPointerDown,
    onPointerMove,
    onPointerUp: finish,
    onPointerCancel: finish,
  };
}
