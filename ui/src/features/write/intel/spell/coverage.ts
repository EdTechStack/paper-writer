/**
 * Which parts of the document have been spell-checked (sorted, disjoint,
 * half-open UTF-16 intervals). Edits invalidate the lines they touch, so only
 * changed lines are sent again; scrolling only sends lines never checked.
 */
import type { ChangeDesc, Text } from "@codemirror/state";

export type Interval = [number, number];

export class Coverage {
  constructor(private items: Interval[] = []) {}

  get intervals(): readonly Interval[] {
    return this.items;
  }

  add(from: number, to: number) {
    if (to <= from) return;
    const out: Interval[] = [];
    let cur: Interval = [from, to];
    for (const it of this.items) {
      if (it[1] < cur[0] || it[0] > cur[1]) out.push(it);
      else cur = [Math.min(cur[0], it[0]), Math.max(cur[1], it[1])];
    }
    out.push(cur);
    this.items = out.sort((a, b) => a[0] - b[0]);
  }

  remove(from: number, to: number) {
    const out: Interval[] = [];
    for (const [a, b] of this.items) {
      if (b <= from || a >= to) out.push([a, b]);
      else {
        if (a < from) out.push([a, from]);
        if (b > to) out.push([to, b]);
      }
    }
    this.items = out;
  }

  /** Parts of `[from, to)` not covered yet. */
  missing(from: number, to: number): Interval[] {
    const out: Interval[] = [];
    let pos = from;
    for (const [a, b] of this.items) {
      if (b <= pos) continue;
      if (a >= to) break;
      if (a > pos) out.push([pos, Math.min(a, to)]);
      pos = Math.max(pos, b);
      if (pos >= to) break;
    }
    if (pos < to) out.push([pos, to]);
    return out;
  }

  /** Follow an edit: map the intervals, then forget the lines it touched (in `doc` = the new document). */
  map(changes: ChangeDesc, doc: Text) {
    this.items = this.items
      .map(([a, b]): Interval => [changes.mapPos(a, 1), changes.mapPos(b, -1)])
      .filter(([a, b]) => b > a);
    changes.iterChangedRanges((_fa, _ta, fromB, toB) => {
      const from = doc.lineAt(fromB).from;
      const to = doc.lineAt(Math.min(toB, doc.length)).to + 1;
      this.remove(from, to);
    });
  }

  clear() {
    this.items = [];
  }
}

/** Expand `[from, to)` to whole lines, including the line break (so adjacent lines merge). */
export function lineAligned(doc: Text, from: number, to: number): Interval {
  return [doc.lineAt(from).from, Math.min(doc.length, doc.lineAt(Math.min(to, doc.length)).to + 1)];
}
