// Keep the companion's click/hold rule aligned with the main pet.
const DRAG_DISTANCE = 6;
const HOLD_MS = 320;

export function bindCompanionGesture(surface: HTMLElement, actions: {
  canStart: (x: number, y: number) => boolean;
  canContinue: () => boolean;
  tap: (x: number, y: number) => void;
  drag: () => void;
}): () => void {
  let pending: { id: number; x: number; y: number; time: number; timer: number } | null = null;
  const take = () => {
    const p = pending;
    pending = null;
    if (p) {
      window.clearTimeout(p.timer);
      if (surface.hasPointerCapture(p.id)) surface.releasePointerCapture(p.id);
    }
    return p;
  };
  const cancel = () => { take(); };
  const beginDrag = () => {
    if (take() && actions.canContinue()) actions.drag();
  };
  surface.addEventListener('pointerdown', (e) => {
    if (pending || !e.isPrimary || e.button !== 0 || !actions.canStart(e.clientX, e.clientY)) return;
    e.preventDefault();
    surface.setPointerCapture(e.pointerId);
    pending = {
      id: e.pointerId, x: e.clientX, y: e.clientY, time: performance.now(),
      timer: window.setTimeout(beginDrag, HOLD_MS),
    };
  });
  surface.addEventListener('pointermove', (e) => {
    const p = pending;
    if (!p || e.pointerId !== p.id) return;
    if ((e.buttons & 1) === 0) cancel();
    else if (Math.hypot(e.clientX - p.x, e.clientY - p.y) >= DRAG_DISTANCE) beginDrag();
  });
  surface.addEventListener('pointerup', (e) => {
    if (pending?.id !== e.pointerId || e.button !== 0) return;
    const p = take();
    if (p && actions.canContinue() && performance.now() - p.time <= HOLD_MS &&
        Math.hypot(e.clientX - p.x, e.clientY - p.y) < DRAG_DISTANCE) actions.tap(p.x, p.y);
  });
  for (const event of ['pointercancel', 'lostpointercapture'] as const) {
    surface.addEventListener(event, (e) => {
      if (pending?.id === e.pointerId) cancel();
    });
  }
  window.addEventListener('blur', cancel);
  return cancel;
}
