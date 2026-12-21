/**
 * Up next drag reorder (01D, overview §8 rule 6): the row tracks the pointer
 * 1:1 (rubber-banded past the list ends), the others make room, and on
 * release the slot is chosen from the projected end point of the flick. Pure.
 */
import { project, rubberband } from "~/design/motion";

/** Move `list[from]` to index `to`. */
export function moveItem<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list];
  const [item] = out.splice(from, 1);
  out.splice(Math.max(0, Math.min(to, out.length)), 0, item!);
  return out;
}

/** Displayed offset of the dragged row: 1:1 inside the list, rubber band beyond it. */
export function dragOffset(dy: number, from: number, count: number, rowH: number): number {
  const min = -from * rowH;
  const max = (count - 1 - from) * rowH;
  if (dy < min) return min + rubberband(dy - min, rowH);
  if (dy > max) return max + rubberband(dy - max, rowH);
  return dy;
}

/** Slot the row would drop into at offset `dy` (nearest row centre). */
export function slotAt(dy: number, from: number, count: number, rowH: number): number {
  return Math.max(0, Math.min(count - 1, from + Math.round(dy / rowH)));
}

/** Slot chosen on release: where a flick with `velocity` (px/s) would come to rest. */
export function dropSlot(dy: number, velocity: number, from: number, count: number, rowH: number): number {
  return slotAt(dy + project(velocity, 0.99), from, count, rowH);
}

/** Shift of row `i` while row `from` hovers over `slot` (the others make room). */
export function shiftFor(i: number, from: number, slot: number, rowH: number): number {
  if (i === from) return 0;
  if (from < slot && i > from && i <= slot) return -rowH;
  if (from > slot && i < from && i >= slot) return rowH;
  return 0;
}
