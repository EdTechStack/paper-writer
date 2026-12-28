/**
 * `BrowserShowPaper` listener (Issue 14): opens the project's Library with the
 * paper selected (or only the project without a cite key).
 *
 * Imported by `main.tsx` before the app asks for its first paint (`appReady`):
 * the backend starts the inbox right then, and a paper saved while the app was
 * closed lets go of its show request immediately. Events that arrive before
 * boot has loaded are queued and applied right after the initial route settles.
 */
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { events, type BrowserShowPaper } from "~/ipc/client";
import { router } from "~/shell/router";
import { bootstrap } from "~/shell/stores";

let installed = false;
let unlisten: (() => void) | null = null;
let flushTimer: ReturnType<typeof setTimeout> | undefined;
const [queue, setQueue] = createSignal<BrowserShowPaper[]>([]);

function navigate(show: BrowserShowPaper): void {
  router.navigate({
    kind: "project",
    projectId: show.project_id,
    view: "library",
    ...(show.citekey ? { params: { paper: show.citekey } } : {}),
  });
}

function flush(): void {
  const pending = queue();
  if (!pending.length || !bootstrap()) return;
  setQueue([]);
  navigate(pending[pending.length - 1]!);
}

function flushSoon(): void {
  clearTimeout(flushTimer);
  flushTimer = setTimeout(flush, 0);
}

/** Deliver one event (also the test seam). */
export function receiveShowPaper(show: BrowserShowPaper): void {
  setQueue((q) => [...q, show]);
  if (bootstrap()) flushSoon();
}

createRoot(() => {
  createEffect(
    on(bootstrap, (b) => {
      if (b) flushSoon();
    }),
  );
});

/** Register the Tauri listener once. Safe before Tauri exists (tests). */
export function installShowPaperListener(): boolean {
  if (installed) return true;
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return false;
  installed = true;
  void events.browserShowPaper
    .listen((e) => receiveShowPaper(e.payload))
    .then((un) => {
      unlisten = un;
    })
    .catch(() => {
      installed = false;
    });
  return true;
}

installShowPaperListener();

export function resetShowPaperForTests(): void {
  clearTimeout(flushTimer);
  try {
    void Promise.resolve(unlisten?.()).catch(() => {});
  } catch {
    // A test mock may already have replaced the Tauri internals.
  }
  unlisten = null;
  installed = false;
  setQueue([]);
}
