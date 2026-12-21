/**
 * Compare data for the 05A pane: rendered diff (cached per base/target, the
 * backend caches too), source texts per file, and the change cursor.
 */
import type { DiffChangeDto, RenderedDiffDto, SourceDiffDto } from "~/ipc/client";
import { api } from "./api";

export type RenderState =
  | { status: "loading" }
  | { status: "ready"; diff: RenderedDiffDto }
  | { status: "error"; message: string };

export type SourceState = { ok: true; dto: SourceDiffDto } | { ok: false; message: string };

const rendered = new Map<string, Promise<RenderState>>();
const sources = new Map<string, Promise<SourceState>>();

const key = (projectId: string, base: string, target: string) => `${projectId}|${base}|${target}`;

/** Rendered diff of (base → target), memoized for the session. Failures are not cached. */
export function loadRendered(projectId: string, base: string, target: string): Promise<RenderState> {
  const k = key(projectId, base, target);
  let p = rendered.get(k);
  if (!p) {
    p = api()
      .render(projectId, base, target, null)
      .then((r): RenderState => {
        if (r.ok) return { status: "ready", diff: r.data };
        rendered.delete(k);
        return { status: "error", message: r.error.message };
      });
    rendered.set(k, p);
  }
  return p;
}

/** Both texts of one file (Source view). */
export function loadSource(projectId: string, base: string, target: string, path: string): Promise<SourceState> {
  const k = `${key(projectId, base, target)}|${path}`;
  let p = sources.get(k);
  if (!p) {
    p = api()
      .source(projectId, base, target, path)
      .then((r): SourceState => {
        if (r.ok) return { ok: true, dto: r.data };
        sources.delete(k);
        return { ok: false, message: r.error.message };
      });
    sources.set(k, p);
  }
  return p;
}

/** Forget cached comparisons that involve the working tree ("now") or the whole project (after save/restore). */
export function dropCompareCache(projectId: string, all = false) {
  for (const k of [...rendered.keys()]) if (k.startsWith(`${projectId}|`) && (all || k.includes("|now"))) rendered.delete(k);
  for (const k of [...sources.keys()]) if (k.startsWith(`${projectId}|`) && (all || k.includes("|now"))) sources.delete(k);
}

/** The change shown in the header location while scrolling: last change above the reading line. */
export function changeAt(
  changes: readonly DiffChangeDto[],
  pageTops: readonly number[],
  scale: number,
  readingLine: number,
): DiffChangeDto | null {
  let hit: DiffChangeDto | null = null;
  for (const c of changes) {
    const top = pageTops[c.page];
    if (top == null || c.y_pt == null) continue;
    if (top + c.y_pt * scale <= readingLine) hit = c;
    else break;
  }
  return hit;
}

/** Scroll offset that puts a change a third of the way down the viewport. */
export function scrollTargetFor(change: DiffChangeDto, pageTops: readonly number[], scale: number, viewport: number): number {
  const top = pageTops[change.page] ?? 0;
  return Math.max(0, top + (change.y_pt ?? 0) * scale - viewport / 3);
}

/** Test hook. */
export function resetCompareCache() {
  rendered.clear();
  sources.clear();
}
