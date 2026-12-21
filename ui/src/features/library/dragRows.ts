/**
 * Drag selected papers onto a sidebar collection (issue §3): pointer-captured,
 * 1:1 tracking with the grab offset, a small ghost card, the hovered collection
 * row lights up (`projectNav.dropTarget`). Dropping on a collection "absorbs"
 * the ghost into the row (scale/opacity spring) and pulses the row; anywhere
 * else the ghost springs back to where it came from.
 */
import { move, setInstant } from "~/design/motion";
import { setProjectNav } from "~/shell/projectNav";
import { overlayRoot } from "~/components";

const THRESHOLD = 4;

export type RowDragOptions = {
  /** Label of the ghost ("Retrieval-Grounded Generation…" or "3 papers"). */
  label: () => string;
  count: () => number;
  onDrop: (collectionId: string) => void;
  /** Called when the drag actually started (the click that follows must be ignored). */
  onStart?: () => void;
};

function collectionAt(x: number, y: number): HTMLElement | null {
  const el = document.elementFromPoint(x, y) as HTMLElement | null;
  return el?.closest<HTMLElement>("[data-collection-id]") ?? null;
}

/** Start tracking a potential drag from a pointerdown on a row/card. */
export function beginRowDrag(e: PointerEvent, source: HTMLElement, opts: RowDragOptions) {
  if (e.button !== 0 || e.metaKey || e.shiftKey || e.ctrlKey) return;
  const startX = e.clientX;
  const startY = e.clientY;
  const rect = source.getBoundingClientRect();
  let ghost: HTMLDivElement | null = null;
  let target: HTMLElement | null = null;
  let suppressClick = false;

  const makeGhost = () => {
    const g = document.createElement("div");
    g.setAttribute("aria-hidden", "true");
    g.style.cssText = [
      "position:fixed",
      "left:0",
      "top:0",
      "z-index:1000",
      "pointer-events:none",
      "display:flex",
      "align-items:center",
      "gap:8px",
      "max-width:280px",
      "height:32px",
      "padding:0 12px",
      "border-radius:10px",
      "background:var(--glass-pop-bg)",
      "backdrop-filter:var(--glass-blur)",
      "-webkit-backdrop-filter:var(--glass-blur)",
      "box-shadow:var(--sh-glass-pop)",
      "color:var(--c-text)",
      "font-size:12px",
      "font-weight:600",
      "white-space:nowrap",
    ].join(";");
    const text = document.createElement("span");
    text.textContent = opts.label();
    text.style.cssText = "overflow:hidden;text-overflow:ellipsis";
    g.append(text);
    if (opts.count() > 1) {
      const badge = document.createElement("span");
      badge.textContent = String(opts.count());
      badge.style.cssText =
        "flex-shrink:0;min-width:18px;height:18px;padding:0 5px;border-radius:9px;background:var(--c-accent);color:#fff;font-size:11px;line-height:18px;text-align:center";
      g.append(badge);
    }
    (overlayRoot() ?? document.body).append(g);
    return g;
  };

  const place = (x: number, y: number) => ghost && setInstant(ghost, { x: x + 10, y: y - 16 });

  const setTarget = (t: HTMLElement | null) => {
    if (t === target) return;
    target = t;
    setProjectNav("dropTarget", t?.dataset.collectionId ?? null);
  };

  const onMove = (ev: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < THRESHOLD) return;
      ghost = makeGhost();
      suppressClick = true;
      opts.onStart?.();
      try {
        source.setPointerCapture(ev.pointerId);
      } catch {
        /* already released */
      }
      setInstant(ghost, { opacity: 0, scale: 0.9 });
      move(ghost, { opacity: 1, scale: 1 }, "snappy");
    }
    place(ev.clientX, ev.clientY);
    setTarget(collectionAt(ev.clientX, ev.clientY));
  };

  const finish = (ev: PointerEvent | null) => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onCancel);
    window.removeEventListener("keydown", onKey, true);
    const g = ghost;
    const t = ev ? collectionAt(ev.clientX, ev.clientY) : null;
    setTarget(null);
    if (!g) return;
    if (t?.dataset.collectionId) {
      const r = t.getBoundingClientRect();
      // Absorb: fly into the row and shrink away; the row gives a small pulse.
      void move(g, { x: r.left + 24, y: r.top + r.height / 2 - 16, scale: 0.2, opacity: 0 }, "default").finished.then(() => g.remove());
      setInstant(t, { scale: 1.04 });
      move(t, { scale: 1 }, "momentum");
      opts.onDrop(t.dataset.collectionId);
    } else {
      void move(g, { x: rect.left + 40, y: rect.top + 10, opacity: 0, scale: 0.9 }, "default").finished.then(() => g.remove());
    }
  };
  const onUp = (ev: PointerEvent) => finish(ev);
  const onCancel = () => finish(null);
  const onKey = (ev: KeyboardEvent) => {
    if (ev.key === "Escape" && ghost) {
      ev.preventDefault();
      ev.stopPropagation();
      finish(null);
    }
  };
  // Swallow the click that ends a drag (it would change the selection).
  const onClickCapture = (ev: MouseEvent) => {
    if (suppressClick) {
      ev.stopPropagation();
      ev.preventDefault();
    }
    window.removeEventListener("click", onClickCapture, true);
  };

  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onCancel);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("click", onClickCapture, true);
}
