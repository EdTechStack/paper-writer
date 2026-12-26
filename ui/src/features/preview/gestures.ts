import { primaryKey } from "~/lib/platform";

/**
 * Click vs. drag vs. double/triple click on a preview page (Issue 2b §B1).
 *
 *  - The pointer moved ≥ `CLICK_SLOP` px between press and release: a drag
 *    (text selection); never a jump.
 *  - A single click is held back for `DOUBLE_CLICK_MS`: if a second press
 *    follows (double-click selects a word, triple-click a line), the click is
 *    dropped, so the editor cursor never moves on double/triple click.
 *  - ⌘-click fires immediately (links open without delay).
 *
 * `immediate` (Document Settings, nothing to select there): every press acts
 * at once, a small pointer movement doesn't turn it into a drag; the extra presses of a double/triple click are ignored.
 *
 * `capture` turns the release event into whatever the click needs later (page
 * point in pt), so scrolling during the delay doesn't move the target.
 */
export const CLICK_SLOP = 4;
export const DOUBLE_CLICK_MS = 300;

export type PressOptions<T> = {
  capture: (e: MouseEvent) => T | null;
  /** `primary`: ⌘-click on the Mac, Ctrl-click elsewhere. */
  onClick: (hit: T, e: { primary: boolean }) => void;
  onDrag?: () => void;
  delay?: number;
  immediate?: boolean;
};

export type PressTracker = {
  mousedown: (e: MouseEvent) => void;
  mouseup: (e: MouseEvent) => void;
  /** Drop a click that is still waiting (unmount, scroll away…). */
  cancel: () => void;
};

export function createPressTracker<T>(o: PressOptions<T>): PressTracker {
  let down: { x: number; y: number } | null = null;
  let pending: ReturnType<typeof setTimeout> | undefined;

  const cancel = () => {
    clearTimeout(pending);
    pending = undefined;
  };

  return {
    mousedown(e) {
      if (e.button !== 0) return;
      down = { x: e.clientX, y: e.clientY };
      // The second press of a double-click: the waiting single click is void.
      if (e.detail >= 2) cancel();
    },
    mouseup(e) {
      if (e.button !== 0 || !down) return;
      const moved = Math.hypot(e.clientX - down.x, e.clientY - down.y);
      down = null;
      if (moved >= CLICK_SLOP && !o.immediate) {
        cancel();
        o.onDrag?.();
        return;
      }
      if (e.detail >= 2) {
        cancel();
        return;
      }
      const hit = o.capture(e);
      if (hit === null) return;
      const mods = { primary: primaryKey(e) };
      cancel();
      if (mods.primary || o.immediate) {
        o.onClick(hit, mods);
        return;
      }
      pending = setTimeout(() => {
        pending = undefined;
        o.onClick(hit, mods);
      }, o.delay ?? DOUBLE_CLICK_MS);
    },
    cancel,
  };
}
