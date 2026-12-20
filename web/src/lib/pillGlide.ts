import { prefersReducedMotion } from './api';

export interface PillGlideOptions {
  /** Return the track container element (positioned ancestor of pill & buttons). */
  getTrack: () => HTMLElement | null;
  /** Return the sliding indicator pill element. */
  getPill: () => HTMLElement | null;
  /** Return the button element for a given tab ID. */
  getButton: (id: string) => HTMLButtonElement | undefined;
  /** Return ordered list of tab IDs currently mounted inside the track. */
  getIds: () => string[];
  /** Return the currently committed tab ID from parent state. */
  getValue: () => string;
  /** Notify parent state when a drag/tap commits a new tab ID. */
  onCommit: (id: string) => void;
  /** Notify UI state when visual preview / drag state changes (keeps active text locked with zero flash). */
  onVisualChange: (state: { dragging: boolean; hoverId: string | null; pendingId: string | null }) => void;
}

export interface PillGlideController {
  snap: (targetId: string, animateSnap: boolean) => void;
  onPointerDown: (e: PointerEvent) => void;
  onPointerMove: (e: PointerEvent) => void;
  onPointerUp: (e: PointerEvent) => void;
  onPointerCancel: (e: PointerEvent) => void;
  onParentValueChange: (current: string) => void;
  mount: () => () => void;
}

const SNAP_EASE = '260ms cubic-bezier(0.22, 1, 0.36, 1)';
const WIDTH_EASE = '180ms cubic-bezier(0.22, 1, 0.36, 1)';
const DRAG_THRESHOLD_PX = 5;

/**
 * Shared compositor-locked pill-glide & pointer-scrub controller.
 * - On normal click/tap: NEVER swaps active text color before the pill moves; slides smoothly in one frame.
 * - On drag (> 5px): freezes the pill at its exact on-screen pixel and tracks 1:1 with finger/cursor.
 */
export function createPillGlide(opts: PillGlideOptions): PillGlideController {
  let ready = false;
  let pointerDown = false;
  let isScrubbing = false;
  let startClientX = 0;
  let hoverId: string | null = null;
  let pendingId: string | null = null;
  let activePointerId: number | null = null;
  let grabOffset = 0;
  let currentX = 0;
  let currentW = 0;

  function emit() {
    opts.onVisualChange({ dragging: isScrubbing, hoverId, pendingId });
  }

  function applyTransform(x: number, w: number, mode: 'instant' | 'drag' | 'snap') {
    const pill = opts.getPill();
    if (!pill) return;
    currentX = x;
    currentW = w;
    pill.style.width = `${w}px`;
    pill.style.opacity = '1';

    if (mode === 'instant' || prefersReducedMotion()) {
      pill.style.transition = 'none';
    } else if (mode === 'drag') {
      pill.style.transition = `width ${WIDTH_EASE}`;
    } else {
      pill.style.transition = `transform ${SNAP_EASE}, width ${SNAP_EASE}`;
    }
    pill.style.transform = `translate3d(${x}px, 0, 0)`;
  }

  function snap(targetId: string, animateSnap: boolean) {
    const btn = opts.getButton(targetId);
    if (!btn) return;
    applyTransform(btn.offsetLeft, btn.offsetWidth, animateSnap ? 'snap' : 'instant');
  }

  function measureHit(clientX: number): { id: string; x: number; w: number } | null {
    const track = opts.getTrack();
    const ids = opts.getIds();
    if (!track || ids.length === 0) return null;

    const first = opts.getButton(ids[0]);
    const last = opts.getButton(ids[ids.length - 1]);
    if (!first || !last) return null;

    const trackRect = track.getBoundingClientRect();
    const borderL = track.clientLeft || 0;
    const minX = first.offsetLeft;
    const maxRight = last.offsetLeft + last.offsetWidth;
    const pointerLocal = clientX - trackRect.left - borderL + track.scrollLeft;

    let bestId = ids[0];
    let bestBtn = first;
    let bestDist = Infinity;
    for (const id of ids) {
      const btn = opts.getButton(id);
      if (!btn) continue;
      if (pointerLocal >= btn.offsetLeft && pointerLocal <= btn.offsetLeft + btn.offsetWidth) {
        bestId = id;
        bestBtn = btn;
        break;
      }
      const dist = Math.abs(pointerLocal - (btn.offsetLeft + btn.offsetWidth / 2));
      if (dist < bestDist) {
        bestDist = dist;
        bestId = id;
        bestBtn = btn;
      }
    }

    const w = bestBtn.offsetWidth;
    const clampedX = Math.max(minX, Math.min(maxRight - w, pointerLocal - grabOffset));
    return { id: bestId, x: clampedX, w };
  }

  function beginScrub(e: PointerEvent) {
    const track = opts.getTrack();
    const pill = opts.getPill();
    if (!track || !pill) return;

    const trackRect = track.getBoundingClientRect();
    const pillRect = pill.getBoundingClientRect();
    const borderL = track.clientLeft || 0;
    const frozenX = pillRect.left - trackRect.left - borderL + track.scrollLeft;
    const activeBtn = opts.getButton(opts.getValue());
    const frozenW = pillRect.width || activeBtn?.offsetWidth || currentW;

    applyTransform(frozenX, frozenW, 'instant');
    isScrubbing = true;
    pendingId = null;
    hoverId = opts.getValue();

    const startLocal = startClientX - trackRect.left - borderL + track.scrollLeft;
    if (startLocal >= frozenX && startLocal <= frozenX + frozenW) {
      grabOffset = startLocal - frozenX;
    } else {
      grabOffset = frozenW / 2;
    }
    emit();
  }

  function onPointerDown(e: PointerEvent) {
    const track = opts.getTrack();
    if (!track) return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;

    // Allow natural horizontal touch scrolling when the track actually overflows.
    if (e.pointerType === 'touch' && track.scrollWidth > track.clientWidth + 1) {
      return;
    }

    pointerDown = true;
    isScrubbing = false;
    startClientX = e.clientX;
    activePointerId = e.pointerId;
    track.setPointerCapture?.(e.pointerId);
    // Intentionally DO NOT change hoverId or pill transform on pointerdown — zero premature flash!
  }

  function onPointerMove(e: PointerEvent) {
    if (!pointerDown || activePointerId !== e.pointerId) return;
    if (!isScrubbing) {
      if (Math.abs(e.clientX - startClientX) < DRAG_THRESHOLD_PX) return;
      beginScrub(e);
    }
    const hit = measureHit(e.clientX);
    if (!hit) return;
    applyTransform(hit.x, hit.w, 'drag');
    if (hit.id !== hoverId) {
      hoverId = hit.id;
      emit();
    }
  }

  function finish(e: PointerEvent, commit: boolean) {
    if (!pointerDown || activePointerId !== e.pointerId) return;
    const track = opts.getTrack();
    const pill = opts.getPill();
    track?.releasePointerCapture?.(e.pointerId);

    const value = opts.getValue();
    const wasScrubbing = isScrubbing;
    const hit = measureHit(e.clientX);
    const target = commit ? (hit?.id ?? hoverId ?? value) : value;

    pointerDown = false;
    activePointerId = null;
    isScrubbing = false;
    hoverId = null;
    pendingId = target !== value ? target : null;
    emit();

    if (wasScrubbing && pill) {
      // Flush exact drag-release pixel before starting compositor snap transition.
      pill.style.transition = 'none';
      pill.style.transform = `translate3d(${currentX}px, 0, 0)`;
      pill.style.width = `${currentW}px`;
      void pill.offsetWidth;
    }

    // Single smooth compositor glide straight to target (zero reflow on normal clicks!).
    snap(target, true);

    if (commit && target !== value) {
      opts.onCommit(target);
    }
  }

  function onParentValueChange(current: string) {
    if (pendingId === current) {
      pendingId = null;
      emit();
      return;
    }
    if (ready && !isScrubbing && pendingId === null) {
      snap(current, true);
    }
  }

  function mount() {
    ready = true;
    snap(pendingId ?? opts.getValue(), false);
    const track = opts.getTrack();
    const ro = new ResizeObserver(() => {
      if (!isScrubbing) snap(pendingId ?? opts.getValue(), false);
    });
    if (track) ro.observe(track);
    return () => ro.disconnect();
  }

  return {
    snap,
    onPointerDown,
    onPointerMove,
    onPointerUp: (e) => finish(e, true),
    onPointerCancel: (e) => finish(e, false),
    onParentValueChange,
    mount,
  };
}
