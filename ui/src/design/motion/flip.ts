/**
 * FLIP for lists (Issue 5b B1, B3 neighbours, A12): measure → mutate → animate
 * deltas of `[data-flip-key]` items. Viewport-limited: only items within one
 * viewport of the container animate. Above `maxAnimated` moved items the
 * container cross-fades instead, so a big re-sort never sends hundreds of
 * animations to the compositor at once.
 *
 * The caller owns the DOM change. `flip` never waits before `mutate()` runs, so
 * input is never blocked: new content is in the DOM while old rows animate.
 */
import { animate, fade, move, reducedMotion, setInstant } from "./core";

export type FlipOptions = {
  /** Item selector inside the container (key = its `data-flip-key`). */
  items?: string;
  /** More moved visible items than this → cross-fade the container (default 40). */
  maxAnimated?: number;
  /** Fade new items in (default true). */
  enter?: boolean;
  /** Clone removed items at their old rect and fade the clone out (default false). */
  ghost?: boolean;
};

const DEFAULT_ITEMS = "[data-flip-key]";

type Snapshot = { key: string; el: HTMLElement; rect: DOMRect };

function itemKey(el: Element): string {
  return el.getAttribute("data-flip-key") ?? "";
}

function isNearViewport(rect: DOMRect, view: DOMRect): boolean {
  // jsdom (and a container that has not been laid out yet) reports a zero box;
  // in that case every item counts as visible.
  if (view.width === 0 && view.height === 0) return true;
  return rect.bottom >= view.top - view.height && rect.top <= view.bottom + view.height;
}

function snapshot(container: HTMLElement, selector: string): Snapshot[] {
  const view = container.getBoundingClientRect();
  const out: Snapshot[] = [];
  for (const el of Array.from(container.querySelectorAll<HTMLElement>(selector))) {
    const key = itemKey(el);
    if (!key) continue;
    const rect = el.getBoundingClientRect();
    if (!isNearViewport(rect, view)) continue;
    out.push({ key, el, rect });
  }
  return out;
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => {
    if (typeof requestAnimationFrame === "function") requestAnimationFrame(() => resolve());
    else setTimeout(resolve, 16);
  });
}

function ghostAt(clone: HTMLElement, rect: DOMRect) {
  clone.setAttribute("data-flip-ghost", "");
  clone.setAttribute("aria-hidden", "true");
  // Temporary duplicate: drop ids so selectors and labels keep pointing at the
  // real (still mounted) elements.
  clone.removeAttribute("id");
  for (const node of Array.from(clone.querySelectorAll("[id]"))) node.removeAttribute("id");
  clone.style.position = "fixed";
  clone.style.left = `${rect.left}px`;
  clone.style.top = `${rect.top}px`;
  clone.style.width = `${rect.width}px`;
  clone.style.height = `${rect.height}px`;
  clone.style.margin = "0";
  clone.style.pointerEvents = "none";
  clone.style.zIndex = "1";
  document.body.append(clone);
  const c = animate(clone, { opacity: 0 }, fade.fast);
  const remove = () => clone.remove();
  if (c.state === "finished") remove();
  else c.finished.then(remove, remove);
}

/**
 * Measure the `[data-flip-key]` items, run `mutate`, and glide every item that
 * stayed from its old place to its new one. New items fade in; removed items
 * vanish (or fade as a ghost clone when `ghost` is on).
 */
export async function flip(container: HTMLElement, mutate: () => void | Promise<void>, opts: FlipOptions = {}): Promise<void> {
  const selector = opts.items ?? DEFAULT_ITEMS;
  const maxAnimated = opts.maxAnimated ?? 40;
  const reduced = reducedMotion();

  const before = snapshot(container, selector);
  // Clone before the mutation: virtualised lists re-use the same node for a
  // different key, so a clone taken afterwards could show the new content.
  const ghosts =
    opts.ghost && !reduced ? before.map((s) => ({ key: s.key, clone: s.el.cloneNode(true) as HTMLElement, rect: s.rect })) : [];

  await mutate();
  await nextFrame();

  if (reduced) return;

  const after = new Map<string, Snapshot>();
  for (const s of snapshot(container, selector)) if (!after.has(s.key)) after.set(s.key, s);

  const moved: Snapshot[] = [];
  for (const old of before) {
    const now = after.get(old.key);
    if (!now) continue;
    if (Math.abs(now.rect.left - old.rect.left) > 0.5 || Math.abs(now.rect.top - old.rect.top) > 0.5) moved.push(now);
  }

  if (moved.length > maxAnimated) {
    // Calm fallback: the container itself cross-fades instead of every row.
    const c = animate(container, { opacity: [0.4, 1] }, fade.base);
    if (c.state === "finished") container.style.opacity = "";
    return;
  }

  for (const now of moved) {
    const old = before.find((s) => s.key === now.key)!;
    setInstant(now.el, { x: old.rect.left - now.rect.left, y: old.rect.top - now.rect.top });
    const c = move(now.el, { x: 0, y: 0 }, "default");
    // Instant mode completes synchronously without painting the end frame.
    if (c.state === "finished") now.el.style.transform = "";
  }

  if (opts.enter !== false) {
    const seen = new Set(before.map((s) => s.key));
    for (const [key, now] of after) {
      if (seen.has(key)) continue;
      const c = animate(now.el, { opacity: [0, 1] }, fade.fast);
      if (c.state === "finished") now.el.style.opacity = "1";
    }
  }

  if (ghosts.length) {
    for (const g of ghosts) if (!after.has(g.key)) ghostAt(g.clone, g.rect);
  }
}
