const FOCUSABLE = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled]):not([type=hidden])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[contenteditable=true]",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

/** Tabbable descendants in DOM order (skips `inert`/`aria-hidden` subtrees). */
export function focusables(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (el) => !el.closest("[inert],[aria-hidden='true']") && el.tabIndex >= 0,
  );
}

/**
 * Keep keyboard focus inside `root` (modal sheets, settings, palette). Focuses
 * `initial` (or the first tabbable, or the root), wraps Tab/Shift-Tab, pulls
 * focus back if it escapes, and restores the previously focused element on
 * cleanup.
 */
export function trapFocus(root: HTMLElement, initial?: HTMLElement | null): () => void {
  const previous = document.activeElement as HTMLElement | null;
  const first = initial ?? root.querySelector<HTMLElement>("[data-autofocus]") ?? focusables(root)[0] ?? root;
  if (first === root && root.tabIndex < 0) root.tabIndex = -1;
  first.focus({ preventScroll: true });

  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Tab") return;
    const items = focusables(root);
    if (items.length === 0) {
      e.preventDefault();
      root.focus();
      return;
    }
    const firstEl = items[0]!;
    const lastEl = items[items.length - 1]!;
    const active = document.activeElement;
    if (e.shiftKey && (active === firstEl || !root.contains(active))) {
      e.preventDefault();
      lastEl.focus();
    } else if (!e.shiftKey && (active === lastEl || !root.contains(active))) {
      e.preventDefault();
      firstEl.focus();
    }
  };
  const onFocusIn = (e: FocusEvent) => {
    const target = e.target as Node | null;
    if (target && !root.contains(target) && !(target as HTMLElement).closest?.("[data-overlay-layer]")) {
      (focusables(root)[0] ?? root).focus();
    }
  };
  document.addEventListener("keydown", onKey, true);
  document.addEventListener("focusin", onFocusIn);
  return () => {
    document.removeEventListener("keydown", onKey, true);
    document.removeEventListener("focusin", onFocusIn);
    if (previous && document.contains(previous)) previous.focus({ preventScroll: true });
  };
}
