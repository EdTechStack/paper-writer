/**
 * Frame-gap statistics shared by the perf scripts (`--perf-script motion`,
 * `scroll`, `typing`, `soak`) and their unit tests.
 */

import { summarize } from "./ipcStats";

/** A gap ≥ 20 ms means at least one 60 Hz frame was missed (120 Hz is stricter). */
export const DROPPED_MS = 20;
/** A gap ≥ 100 ms is visible as a jump, not just a hitch. */
export const JUMP_MS = 100;
/** Issue 5b: no single main-thread task may run longer than this during a motion. */
export const LONG_TASK_MS = 16;

export type FrameStats = {
  frames: number;
  dropped: number;
  max_frame_ms: number;
  p95_frame_ms: number;
  jumps: number;
};

export function frameSummary(frames: readonly number[]): FrameStats {
  const p = summarize(frames);
  return {
    frames: frames.length,
    dropped: frames.filter((g) => g >= DROPPED_MS).length,
    max_frame_ms: p.max_ms,
    p95_frame_ms: p.p95_ms,
    jumps: frames.filter((g) => g >= JUMP_MS).length,
  };
}

export type LongTaskStats = {
  /** WebKit does not expose `longtask`; then only frame gaps can judge blocking. */
  supported: boolean;
  count: number;
  max_ms: number;
};

/**
 * Watch main-thread tasks over 50 ms (the browser's long-task threshold). The
 * 16 ms budget is checked against the observed durations; where the entry type
 * is missing (WebKit) the report says so and frame gaps are the proxy.
 */
export function startLongTasks(): { stop: () => LongTaskStats } {
  const durations: number[] = [];
  let observer: PerformanceObserver | null = null;
  let supported = false;
  try {
    const types = PerformanceObserver.supportedEntryTypes ?? [];
    if (types.includes("longtask")) {
      observer = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) durations.push(entry.duration);
      });
      observer.observe({ entryTypes: ["longtask"] });
      supported = true;
    }
  } catch {
    observer = null;
    supported = false;
  }
  return {
    stop: () => {
      observer?.disconnect();
      return { supported, count: durations.length, max_ms: Math.max(0, ...durations) };
    },
  };
}

/** Issue 5b budget check for one motion row. */
export function motionBudget(
  dropped: number,
  longTasks: LongTaskStats,
  maxDropped: number,
): { pass: boolean; dropped_ok: boolean; long_task_ok: boolean } {
  const droppedOk = dropped <= maxDropped;
  // Without long-task entries a 16 ms task cannot be observed; frame gaps carry the check.
  const longTaskOk = !longTasks.supported || longTasks.max_ms <= LONG_TASK_MS;
  return { pass: droppedOk && longTaskOk, dropped_ok: droppedOk, long_task_ok: longTaskOk };
}
