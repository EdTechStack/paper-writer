/**
 * Reading time (issue §4): counts while the reader is visible, the window is
 * focused and there was input or scrolling in the last 2 minutes. The current
 * page is sent right away (debounced); seconds are flushed every 60 s and when
 * the reader closes (`reading_progress(page, seconds)`).
 *
 * No idle polling: the 1 s tick and the 60 s flush only run while the reader is
 * actually active (visible + focused + recent input). The timers stop when the
 * reader is hidden, blurred or idle and restart on the next input or focus.
 */
import { createEffect, on, onCleanup, onMount, type Accessor } from "solid-js";
import { call, commands } from "~/ipc/client";

export const IDLE_MS = 120_000;
export const FLUSH_MS = 60_000;
const PAGE_DEBOUNCE_MS = 1500;
const TICK_MS = 1000;

/** Pure clock: `tick(now, active)` adds the time since the last tick when reading. */
export class ReadingClock {
  private last: number;
  private lastInput: number;
  private ms = 0;
  constructor(now: number) {
    this.last = now;
    this.lastInput = now;
  }
  input(now: number) {
    this.lastInput = now;
  }
  /** True while the reader counts time: visible, focused and not idle. */
  active(now: number, visible: boolean, focused: boolean): boolean {
    return visible && focused && now - this.lastInput <= IDLE_MS;
  }
  /** `visible`/`focused` describe the interval since the previous tick. */
  tick(now: number, visible: boolean, focused: boolean) {
    const dt = Math.max(0, now - this.last);
    this.last = now;
    if (this.active(now, visible, focused)) this.ms += Math.min(dt, 5_000);
  }
  /** Whole seconds read since the last `take()`; the remainder carries over. */
  take(): number {
    const s = Math.floor(this.ms / 1000);
    this.ms -= s * 1000;
    return s;
  }
}

/** Wire the clock to the window and flush to Rust. Call inside the reader component. */
export function useReadingTime(projectId: string, citekey: string, page: Accessor<number>, opts: { enabled?: Accessor<boolean> } = {}) {
  const clock = new ReadingClock(performance.now());
  const enabled = () => opts.enabled?.() ?? true;
  const send = (seconds: number) => {
    if (!enabled()) return;
    void call(commands.readingProgress(projectId, citekey, page(), seconds));
  };
  const flush = () => send(clock.take());

  let pageTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(page, () => {
      clock.input(performance.now());
      clearTimeout(pageTimer);
      pageTimer = setTimeout(() => send(0), PAGE_DEBOUNCE_MS);
    }),
  );

  onMount(() => {
    let tickTimer: ReturnType<typeof setTimeout> | undefined;
    let flushTimer: ReturnType<typeof setTimeout> | undefined;

    const visible = () => document.visibilityState === "visible";
    const focused = () => document.hasFocus();
    /** Tick now and keep the 1 s ticker running only while the reader is active. */
    const settle = () => {
      const now = performance.now();
      clock.tick(now, visible(), focused());
      clearTimeout(tickTimer);
      tickTimer = clock.active(now, visible(), focused()) ? setTimeout(settle, TICK_MS) : undefined;
    };
    const scheduleFlush = () => {
      clearTimeout(flushTimer);
      flushTimer = setTimeout(() => {
        settle();
        flush();
        scheduleFlush();
      }, FLUSH_MS);
    };
    const onInput = () => {
      clock.input(performance.now());
      // Restart the ticker after an idle/hidden pause (the input is the wakeup).
      if (!tickTimer) settle();
    };
    const events = ["pointerdown", "keydown", "wheel", "scroll"] as const;
    for (const e of events) window.addEventListener(e, onInput, { passive: true, capture: true });
    const onVisibility = () => settle();
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("focus", onVisibility);
    window.addEventListener("blur", onVisibility);
    settle();
    scheduleFlush();
    onCleanup(() => {
      for (const e of events) window.removeEventListener(e, onInput, { capture: true });
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("focus", onVisibility);
      window.removeEventListener("blur", onVisibility);
      clearTimeout(tickTimer);
      clearTimeout(flushTimer);
      clearTimeout(pageTimer);
      clock.tick(performance.now(), visible(), focused());
      flush();
    });
  });
}
