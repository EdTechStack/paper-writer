/**
 * Named timing marks for the typing probe (`--screen typing-perf-*`). Signals
 * are synchronous work on the main thread; a runner installs a sink and
 * reports p50/p95/max per name, so a frame gap can be attributed to the code
 * that ran while it was blocked. No sink = two `performance.now()` calls.
 */

export type PerfMark = { name: string; ms: number; at: number };
export type PerfSink = (mark: PerfMark) => void;

let sink: PerfSink | null = null;

export function setPerfSink(s: PerfSink | null) {
  sink = s;
}

/** Report a duration measured elsewhere (e.g. an async decode's wall time). */
export function markMs(name: string, ms: number) {
  sink?.({ name, ms, at: performance.now() });
}

/** Time `f` under `name` and hand the duration to the installed sink. */
export function timed<T>(name: string, f: () => T): T {
  if (!sink) return f();
  const start = performance.now();
  try {
    return f();
  } finally {
    const at = performance.now();
    sink({ name, ms: at - start, at });
  }
}
