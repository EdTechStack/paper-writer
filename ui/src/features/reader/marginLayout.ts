/**
 * Margin notes layout (02A): every card wants to sit at its highlight's y;
 * overlapping cards are pushed down with a 12 px gap (like Google Docs
 * comments). A focused card keeps its place and the cards above it move up
 * instead, so the card the user works on never jumps away from its text.
 */

export const CARD_GAP = 12;

export type MarginItem = {
  id: string;
  /** Desired top (content px). */
  y: number;
  /** Measured height (px). */
  height: number;
};

/**
 * Resolve overlaps. Items are placed in order of desired y; `focus` (an id)
 * is pinned to its desired y, items above it are pushed up if needed, items
 * below pushed down. `minY` keeps cards below the panel header.
 */
export function layoutMargin(items: readonly MarginItem[], focus?: string | null, gap = CARD_GAP, minY = 0): Map<string, number> {
  const sorted = [...items].sort((a, b) => a.y - b.y || a.id.localeCompare(b.id));
  const out = new Map<string, number>();
  const fi = focus ? sorted.findIndex((i) => i.id === focus) : -1;

  if (fi < 0) {
    let next = minY;
    for (const it of sorted) {
      const y = Math.max(it.y, next);
      out.set(it.id, y);
      next = y + it.height + gap;
    }
    return out;
  }

  // Pinned card first, then everything below pushed down…
  const pinned = sorted[fi]!;
  const pinnedY = Math.max(pinned.y, minY);
  out.set(pinned.id, pinnedY);
  let next = pinnedY + pinned.height + gap;
  for (let i = fi + 1; i < sorted.length; i++) {
    const it = sorted[i]!;
    const y = Math.max(it.y, next);
    out.set(it.id, y);
    next = y + it.height + gap;
  }
  // …and everything above pushed up (but never above `minY`; then down again).
  let limit = pinnedY - gap;
  for (let i = fi - 1; i >= 0; i--) {
    const it = sorted[i]!;
    const y = Math.min(it.y, limit - it.height);
    out.set(it.id, y);
    limit = y - gap;
  }
  let floor = minY;
  for (let i = 0; i < fi; i++) {
    const it = sorted[i]!;
    const y = Math.max(out.get(it.id)!, floor);
    out.set(it.id, y);
    floor = y + it.height + gap;
  }
  if (fi > 0 && floor > pinnedY) {
    // Not enough room above: fall back to the plain top-down layout.
    return layoutMargin(items, null, gap, minY);
  }
  return out;
}
