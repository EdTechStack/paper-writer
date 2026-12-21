/**
 * Dev-only IPC instrumentation (Perf HUD ⌃⌥⌘P, `--perf-script` reports).
 *
 * Wraps the generated `commands` table once, so every view's call is timed
 * without touching feature code. A bounded ring keeps memory flat; the typing
 * probe and perf scripts take a count before a phase and read the calls since.
 * Events are wrapped by the typing probe (they are only needed there).
 */

import { commands } from "~/ipc/client";

export type IpcRecord = { name: string; ms: number; start: number; end: number; ok: boolean };

const MAX_RECORDS = 5_000;
let records: IpcRecord[] = [];
let calls = 0;
let installed = false;

type CommandFn = (...args: unknown[]) => Promise<unknown>;

/** Wrap every generated command (idempotent, DEV only). */
export function installIpcInstrumentation() {
  if (installed || !import.meta.env.DEV) return;
  installed = true;
  const table = commands as unknown as Record<string, CommandFn>;
  for (const name of Object.keys(table)) {
    const fn = table[name];
    if (typeof fn !== "function") continue;
    table[name] = (...args: unknown[]) => {
      const start = performance.now();
      const record = (ok: boolean, end: number) => {
        calls++;
        records.push({ name: ok ? name : `${name} (error)`, ms: end - start, start, end, ok });
        if (records.length > MAX_RECORDS) records = records.slice(records.length - MAX_RECORDS);
      };
      return fn(...args).then(
        (v) => {
          record(true, performance.now());
          return v;
        },
        (e: unknown) => {
          record(false, performance.now());
          throw e;
        },
      );
    };
  }
}

/** Monotonic call count; pass to `ipcSince` before a measured phase. */
export function ipcMark(): number {
  return calls;
}

/** Calls made after `mark` (empty when the ring already dropped them). */
export function ipcSince(mark: number): IpcRecord[] {
  const from = records.length - (calls - mark);
  return from <= 0 ? [...records] : records.slice(from);
}

export function ipcRecords(): readonly IpcRecord[] {
  return records;
}

export type Summary = { count: number; p50_ms: number; p95_ms: number; max_ms: number };

export function summarize(values: readonly number[]): Summary {
  if (!values.length) return { count: 0, p50_ms: 0, p95_ms: 0, max_ms: 0 };
  const s = [...values].sort((a, b) => a - b);
  const q = (p: number) => s[Math.min(s.length - 1, Math.floor(p * s.length))]!;
  return {
    count: s.length,
    p50_ms: Math.round(q(0.5) * 10) / 10,
    p95_ms: Math.round(q(0.95) * 10) / 10,
    max_ms: Math.round(s[s.length - 1]! * 10) / 10,
  };
}

/** Per-command p50/p95 sorted by total time (HUD detail, sweep reports). */
export function ipcBreakdown(list: readonly IpcRecord[] = records) {
  const by = new Map<string, IpcRecord[]>();
  for (const r of list) by.set(r.name, [...(by.get(r.name) ?? []), r]);
  return [...by.entries()]
    .map(([name, rows]) => {
      const durs = rows.map((r) => r.ms);
      return {
        name,
        total_ms: Math.round(durs.reduce((a, b) => a + b, 0) * 10) / 10,
        ...summarize(durs),
      };
    })
    .sort((a, b) => b.total_ms - a.total_ms);
}

if (import.meta.env.DEV) installIpcInstrumentation();
