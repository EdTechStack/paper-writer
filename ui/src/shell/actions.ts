/**
 * Global actions (Issue 1 §3 keyboard map + native menu). Action ids are the
 * ids emitted by `crates/app/src/menu.rs` on `menu://action`; the keyboard
 * handler dispatches the same ids, so shortcut and menu always do the same.
 * The bindings themselves live in `keyboardMap.ts` (one source, also used by
 * the Keyboard Shortcuts sheet).
 *
 * Features override an action while mounted:
 *   onMount(() => onCleanup(registerAction("search.contextual", () => focusSearch())));
 */
import { createSignal } from "solid-js";
import { events, inTauri } from "~/ipc/client";
import { isTextTarget, type ActionId } from "./keyboardMap";
import { matchShortcut, SHORTCUTS } from "./shortcuts";
import { router } from "./router";
import { projectById } from "./stores";

export type { ActionId } from "./keyboardMap";
export { withShortcut } from "./shortcuts";
/** Kept on this module for the views that ask "did the user mean this shortcut?" */
export { isTextTarget, matchShortcut, SHORTCUTS };

// ── Registry ─────────────────────────────────────────────────────────────────
type Handler = () => void;
const handlers = new Map<string, Handler[]>();
const [lastAction, setLastAction] = createSignal<{ id: string; at: number } | null>(null);
export { lastAction };

/** Register a handler; the most recent registration wins. Returns an unregister function. */
export function registerAction(id: ActionId, handler: Handler): () => void {
  const list = handlers.get(id) ?? [];
  list.push(handler);
  handlers.set(id, list);
  return () => {
    const l = handlers.get(id);
    if (!l) return;
    const i = l.lastIndexOf(handler);
    if (i >= 0) l.splice(i, 1);
  };
}

/** Does anything on the current screen handle this action? */
export const hasHandler = (id: string): boolean => !!handlers.get(id)?.length;

let fallback: (id: string) => void = () => {};
/** What happens for actions nobody handles yet (dev: "Coming in a later step" toast). */
export function setFallbackAction(fn: (id: string) => void) {
  fallback = fn;
}

// A shortcut can reach us twice: as a webview keydown and as the native menu
// accelerator (`menu://action`). Collapse those into one dispatch.
const recent = new Map<string, { source: string; at: number }>();
const DEDUPE_MS = 300;

/** Editing actions that must not run for a read-only (LaTeX) project. */
const READ_ONLY_BLOCKED: ReadonlySet<string> = new Set(["version.save", "export.pdf"]);

function readOnlyProject(): boolean {
  const r = router.current();
  if (r.kind !== "project" && r.kind !== "reader") return false;
  return projectById(r.projectId)?.read_only ?? false;
}

export function dispatch(id: string, source: "key" | "menu" | "ui" = "ui"): boolean {
  if (READ_ONLY_BLOCKED.has(id) && readOnlyProject()) return false;
  const t = performance.now();
  const prev = recent.get(id);
  if (prev && prev.source !== source && source !== "ui" && t - prev.at < DEDUPE_MS) return false;
  recent.set(id, { source, at: t });
  setLastAction({ id, at: t });
  const list = handlers.get(id);
  const h = list?.[list.length - 1];
  if (h) h();
  else fallback(id);
  return true;
}

/** Install the global keydown handler + `menu://action` listener. Returns cleanup. */
export function installKeyboard(): () => void {
  const onKey = (e: KeyboardEvent) => {
    // One key, one effect: the editor or a focused field already used it.
    if (e.defaultPrevented) return;
    const id = matchShortcut(e);
    if (!id) return;
    e.preventDefault();
    dispatch(id, "key");
  };
  window.addEventListener("keydown", onKey);
  let unlisten: (() => void) | undefined;
  if (inTauri) {
    void events.menuAction.listen((e) => dispatch(e.payload.id, "menu")).then((u) => (unlisten = u));
  }
  return () => {
    window.removeEventListener("keydown", onKey);
    unlisten?.();
  };
}
