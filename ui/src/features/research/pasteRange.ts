/**
 * Tracks a paste target (from..to) through document changes while async work
 * runs (printed pages, library check, cross-project card, citation context).
 * A destroyed editor (another file / note opened in the same view) marks the
 * range dead so nothing is inserted into the wrong document.
 */
import type { Extension } from "@codemirror/state";
import { ViewPlugin, type EditorView, type ViewUpdate } from "@codemirror/view";

export type TrackedPasteRange = { from: number; to: number; alive: boolean };

const tracks = new WeakMap<EditorView, Set<TrackedPasteRange>>();

/** Start tracking the paste target of `view`. Release it when the paste is done. */
export function trackPasteRange(view: EditorView, from: number, to: number): TrackedPasteRange {
  const range: TrackedPasteRange = { from, to, alive: true };
  let set = tracks.get(view);
  if (!set) {
    set = new Set();
    tracks.set(view, set);
  }
  set.add(range);
  return range;
}

export function releasePasteRange(view: EditorView, range: TrackedPasteRange): void {
  tracks.get(view)?.delete(range);
}

/** CodeMirror extension that maps every active range through changes of its view. */
export function pasteRangeExtension(): Extension {
  return ViewPlugin.fromClass(
    class {
      constructor(readonly view: EditorView) {}
      update(u: ViewUpdate) {
        if (!u.docChanged) return;
        const set = tracks.get(u.view);
        if (!set) return;
        for (const r of set) {
          const from = u.changes.mapPos(r.from, 1);
          const to = Math.max(from, u.changes.mapPos(r.to, 1));
          r.from = from;
          r.to = to;
        }
      }
      destroy() {
        const set = tracks.get(this.view);
        if (set) for (const r of set) r.alive = false;
        tracks.delete(this.view);
      }
    },
  );
}

/** Still the same open editor (not destroyed and attached) and not dead. */
export function pasteRangeLive(view: EditorView, range: TrackedPasteRange): boolean {
  return range.alive && view.dom.isConnected;
}
