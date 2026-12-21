/**
 * When to show the 00A launch screen (Issue 1 §7.1): only if startup work takes
 * longer than `threshold` (400 ms). Once shown it stays at least `minVisible`
 * so it never flickers, then hides. Pure timing logic (timers injectable for tests).
 */
export type LaunchGateOptions = {
  threshold?: number;
  minVisible?: number;
  /** `settings.general.show_launch_quote` (read when the threshold passes). */
  enabled?: () => boolean;
  onShow: () => void;
  onHide: () => void;
  now?: () => number;
  setTimer?: (fn: () => void, ms: number) => unknown;
  clearTimer?: (id: unknown) => void;
};

export const LAUNCH_THRESHOLD_MS = 400;
export const LAUNCH_MIN_VISIBLE_MS = 700;

export function createLaunchGate(o: LaunchGateOptions) {
  const threshold = o.threshold ?? LAUNCH_THRESHOLD_MS;
  const minVisible = o.minVisible ?? LAUNCH_MIN_VISIBLE_MS;
  const now = o.now ?? (() => performance.now());
  const setTimer = o.setTimer ?? ((fn, ms) => setTimeout(fn, ms));
  const clearTimer = o.clearTimer ?? ((id) => clearTimeout(id as ReturnType<typeof setTimeout>));

  let state: "idle" | "waiting" | "shown" | "done" = "idle";
  let shownAt = 0;
  let timer: unknown;

  const hide = () => {
    state = "done";
    o.onHide();
  };

  return {
    /** Startup work began (`elapsed` ms ago, e.g. measured from navigation start). */
    start(elapsed = 0) {
      if (state !== "idle") return;
      state = "waiting";
      timer = setTimer(
        () => {
          if (state !== "waiting") return;
          if (o.enabled && !o.enabled()) {
            state = "done";
            return;
          }
          state = "shown";
          shownAt = now();
          o.onShow();
        },
        Math.max(0, threshold - elapsed),
      );
    },
    /** Startup work finished. */
    done() {
      if (state === "waiting" || state === "idle") {
        clearTimer(timer);
        state = "done";
      } else if (state === "shown") {
        const left = minVisible - (now() - shownAt);
        state = "done";
        if (left > 0) setTimer(() => o.onHide(), left);
        else o.onHide();
      }
    },
    /** The user turned the quote off while it is visible. */
    cancel() {
      clearTimer(timer);
      if (state === "shown") hide();
      else state = "done";
    },
    get state() {
      return state;
    },
  };
}
