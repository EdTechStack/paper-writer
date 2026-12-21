/**
 * Overview §7.4: below 1280 px window width the Library inspector collapses
 * (Issue 3b §B1: there is no toggle any more; double-click opens the paper).
 */
import { createSignal, onCleanup } from "solid-js";

export const INSPECTOR_MIN_WIDTH = 1280;

/** `true` while the window is narrower than 1280 px (reactive; call inside a component). */
export function useNarrowWindow(): () => boolean {
  const mq = typeof window !== "undefined" && window.matchMedia ? window.matchMedia(`(max-width: ${INSPECTOR_MIN_WIDTH - 1}px)`) : null;
  const [narrow, setNarrow] = createSignal(mq?.matches ?? false);
  if (mq) {
    const on = (e: MediaQueryListEvent) => setNarrow(e.matches);
    mq.addEventListener("change", on);
    onCleanup(() => mq.removeEventListener("change", on));
  }
  return narrow;
}
