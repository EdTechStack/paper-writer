/**
 * Route chunks stay separate (CodeMirror in the manuscript chunk, the reader
 * and history in theirs) and the most likely next one is fetched while the app
 * is idle, so the first navigation does not wait on the network (overview §9
 * "preload the next likely chunk on idle").
 */

import { perfScriptActive } from "./perfScripts";

const PRELOAD_DELAY_MS = 1500;

/** Warm the editor + preview chunks after first paint (never blocks boot). */
export function preloadNextChunks() {
  const run = () => {
    if (perfScriptActive.value) return;
    // Failures are irrelevant here: a missing chunk is loaded on navigation.
    void import("~/features/write/ManuscriptView").catch(() => {});
    void import("~/features/preview/PreviewPane").catch(() => {});
  };
  const idle = (cb: () => void) => {
    const ric = (window as unknown as { requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number })
      .requestIdleCallback;
    if (ric) ric(cb, { timeout: PRELOAD_DELAY_MS + 2000 });
    else setTimeout(cb, PRELOAD_DELAY_MS);
  };
  if (document.readyState === "complete") idle(run);
  else window.addEventListener("load", () => idle(run), { once: true });
}
