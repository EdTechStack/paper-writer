/**
 * Overlay slots and the always-mounted overlay registry — the light half of
 * `overlays.tsx` (Issue 5 §3.2: the shell, Sidebar first of all, needs the slots
 * but not Sheet/Popover/presence/motion; importing the hosts pulled the whole
 * overlay stack into the first module graph).
 *
 *   palette.open(); settings.open("account"); switcher.open();
 *   registerOverlay("new-project", NewProjectSheet);
 */
import { createSignal, type Component } from "solid-js";

// ── Always-mounted overlays ─────────────────────────────────────────────────
const [registered, setRegistered] = createSignal<Array<{ id: string; component: Component }>>([]);

/** Mount `component` for the app's lifetime (it renders its own Sheet/Popover). Re-registering an id replaces it. */
export function registerOverlay(id: string, component: Component) {
  setRegistered((l) => [...l.filter((o) => o.id !== id), { id, component }]);
}

/** Registered overlays, mounted by `OverlayHost` in `overlays.tsx`. */
export { registered as registeredOverlays };

// ── Slots ────────────────────────────────────────────────────────────────────
export type SlotContentProps<A> = { arg: A | undefined; close: () => void };

function createSlot<A = undefined>() {
  const [isOpen, setOpen] = createSignal(false);
  const [arg, setArg] = createSignal<A | undefined>(undefined);
  const [content, setContent] = createSignal<Component<SlotContentProps<A>> | null>(null);
  return {
    isOpen,
    arg,
    content,
    open(a?: A) {
      setArg(() => a);
      setOpen(true);
    },
    close() {
      setOpen(false);
    },
    toggle() {
      setOpen((o) => !o);
    },
    register(c: Component<SlotContentProps<A>>) {
      setContent(() => c);
    },
  };
}

/** ⌘K palette (00F shell). */
export const palette = createSlot();
/** Settings panel (10A); `open("account")` selects a pane. */
export const settings = createSlot<string>();
/** Project switcher popover (00E); anchored to the sidebar project header. */
export const switcher = createSlot();

const [switcherAnchor, setSwitcherAnchor] = createSignal<HTMLElement | undefined>();
/** Anchor for the switcher popover (set by the sidebar's project header). */
export { setSwitcherAnchor, switcherAnchor };
