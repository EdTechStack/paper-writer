/**
 * Select-mode lane (Issue 5b B4; Library, Citations). A checkbox lane at the
 * start of every row comes and goes; only what really moves animates:
 *
 * - entering: the lane mounts, slides in from −8 px and fades in; cells whose
 *   place changed (the title, the # column) glide from where they were;
 * - leaving: the lane disappears at once (owner 2026-12-05: no animation for
 *   the checkboxes) and the cells that move glide back to their place.
 *
 * Cells that keep their place (fixed right columns: Year, Read, Cited in,
 * Used in, Status) never move. Measured, not assumed (FLIP). Bouncy spring.
 */
import { move, setInstant } from "./core";

export type LaneOptions = {
  /** Rows on screen (each a flex row of cells). */
  rows: () => HTMLElement[];
  /** Is this cell part of the lane (checkbox)? */
  isLane: (cell: HTMLElement) => boolean;
  /** Children that are not cells (overlays like the insert flash). */
  ignore?: (cell: HTMLElement) => boolean;
  /** Mount / unmount the lane cells (renders synchronously). */
  mount: (on: boolean) => void;
};

function cellsOf(rows: HTMLElement[], o: Pick<LaneOptions, "isLane" | "ignore">) {
  const lane: HTMLElement[] = [];
  const cells: HTMLElement[] = [];
  for (const row of rows)
    for (const c of Array.from(row.children) as HTMLElement[]) {
      if (o.ignore?.(c)) continue;
      (o.isLane(c) ? lane : cells).push(c);
    }
  return { lane, cells };
}

const lefts = (cells: HTMLElement[]) => new Map(cells.map((c) => [c, c.getBoundingClientRect().left] as const));

/**
 * Glide every cell whose left edge changed from its old (on-screen) place to
 * the new one. Clears running offsets first, then reads all, then writes all
 * (one layout, no per-cell reflow).
 */
function glide(before: Map<HTMLElement, number>) {
  const cells = [...before.keys()].filter((c) => c.isConnected);
  for (const c of cells) setInstant(c, { x: 0 });
  const now = cells.map((c) => c.getBoundingClientRect().left);
  cells.forEach((c, i) => {
    const dx = before.get(c)! - now[i]!;
    if (Math.abs(dx) < 0.5) return;
    setInstant(c, { x: dx });
    move(c, { x: 0 }, "bouncy");
  });
}

export function toggleLane(show: boolean, o: LaneOptions) {
  const { cells } = cellsOf(o.rows(), o);
  const before = lefts(cells);
  o.mount(show);
  if (show) {
    const { lane } = cellsOf(o.rows(), o);
    for (const c of lane) setInstant(c, { x: -8, opacity: 0 });
    for (const c of lane) move(c, { x: 0, opacity: 1 }, "bouncy");
  }
  glide(before);
}
