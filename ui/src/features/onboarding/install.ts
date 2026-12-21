/**
 * Component installs started from onboarding (11C → 11D, still visible on 11G).
 * Module-level so downloads keep going while the user moves on ("we'll finish
 * in the background"). Driven by `components_install` (Channel progress) and
 * seeded from `components_plan` / `components_status`.
 */
import { Channel } from "@tauri-apps/api/core";
import { createStore, produce } from "solid-js/store";
import {
  call,
  commands,
  type ComponentState,
  type ComponentStatus,
  type InstallPlan,
  type InstallProgress,
} from "~/ipc/client";
import type { StatusState } from "~/components";

export type InstallRow = {
  id: string;
  label: string;
  detail: string | null;
  version: string;
  size: number;
  state: ComponentState;
};

export type InstallStore = {
  rows: InstallRow[];
  /** "Show details" log lines (component, host, size, sha prefix). */
  logs: string[];
  /** Moving-average throughput (bytes/s) reported by Rust, or measured here. */
  bytesPerSec: number | null;
  running: boolean;
  /** The plan came from the offline cache / design fallback. */
  offline: boolean;
  /** Plan for 11C ("≈ 40 MB · installs in under a minute"). */
  plan: InstallPlan | null;
};

const [install, setInstall] = createStore<InstallStore>({
  rows: [],
  logs: [],
  bytesPerSec: null,
  running: false,
  offline: false,
  plan: null,
});
export { install, setInstall };

/** Detail copy for rows whose manifest entry has none (design 11D, overview §1.4). */
const FALLBACK_DETAIL: Record<string, string> = {
  "typst-engine": "Turns your text into a PDF",
  "fonts-thesis": "Libertinus, New Computer Modern",
  "styles-csl": "IEEE, APA, Chicago",
};
const TEMPLATE_DETAIL = "Title page, margins and fonts set up for you";

function toRow(c: ComponentStatus): InstallRow {
  return {
    id: c.id,
    label: c.label,
    detail: c.detail ?? FALLBACK_DETAIL[c.id] ?? (c.id.startsWith("template:") ? TEMPLATE_DETAIL : null),
    version: c.installed_version ?? c.version,
    size: c.size,
    state: c.state,
  };
}

/** Map a component state onto the 22 px status slot. */
export function statusOf(state: ComponentState): StatusState {
  switch (state.phase) {
    case "installed":
    case "update-available":
      return "done";
    case "downloading":
    case "verifying":
    case "installing":
      return "active";
    case "failed":
      return "failed";
    default:
      return "waiting";
  }
}

export const isDone = (s: ComponentState) => statusOf(s) === "done";

// ── Plan (11C) ───────────────────────────────────────────────────────────────
/** Resolve sizes for `ids` (11C card copy). Falls back to the design copy when this fails. */
export async function loadPlan(ids: string[]): Promise<InstallPlan | null> {
  const r = await call(commands.componentsPlan(ids));
  if (!r.ok) return null;
  setInstall({ plan: r.data, offline: r.data.offline });
  return r.data;
}

/** "≈ 40 MB" (rounded to 10 MB above 20 MB, like the design). */
export function approxSize(bytes: number): string {
  const mb = bytes / (1 << 20);
  if (mb >= 1024) return `≈ ${(mb / 1024).toFixed(1)} GB`;
  if (mb > 20) return `≈ ${Math.round(mb / 10) * 10} MB`;
  return `≈ ${Math.max(1, Math.round(mb))} MB`;
}

// ── Install (11D) ────────────────────────────────────────────────────────────
let lastSample: { t: number; bytes: number } | null = null;

function totalDownloaded(): number {
  let sum = 0;
  for (const r of install.rows) {
    if (r.state.phase === "downloading") sum += r.state.bytes;
    else if (isDone(r.state) || r.state.phase === "verifying" || r.state.phase === "installing") sum += r.size;
  }
  return sum;
}

/** Apply one progress message (exported for tests). */
export function applyProgress(p: InstallProgress, now = performance.now()) {
  setInstall(
    produce((s) => {
      const row = s.rows.find((r) => r.id === p.id);
      if (row) {
        row.state = p.state;
        if (p.state.phase === "downloading" && p.state.total > 0) row.size = p.state.total;
      }
      if (p.log) s.logs.push(p.log);
    }),
  );
  if (p.bytes_per_sec != null) {
    setInstall("bytesPerSec", p.bytes_per_sec);
    return;
  }
  // Rust didn't report a rate: measure an exponential moving average here.
  const bytes = totalDownloaded();
  if (lastSample && now > lastSample.t) {
    const rate = ((bytes - lastSample.bytes) / (now - lastSample.t)) * 1000;
    if (rate > 0) setInstall("bytesPerSec", (prev) => (prev == null ? rate : prev * 0.7 + rate * 0.3));
  }
  lastSample = { t: now, bytes };
}

/** Seconds left (remaining bytes / throughput), or null when unknown. */
export function etaSeconds(): number | null {
  const rate = install.bytesPerSec;
  if (!rate || rate <= 0) return null;
  let remaining = 0;
  for (const r of install.rows) {
    if (isDone(r.state) || r.state.phase === "failed") continue;
    remaining += r.state.phase === "downloading" ? Math.max(0, r.state.total - r.state.bytes) : r.size;
  }
  return remaining > 0 ? remaining / rate : null;
}

/** "About 30 seconds left". */
export function etaLabel(seconds: number | null): string | null {
  if (seconds == null) return null;
  if (seconds < 10) return "A few seconds left";
  if (seconds < 60) return `About ${Math.max(10, Math.round(seconds / 10) * 10)} seconds left`;
  const min = Math.round(seconds / 60);
  return min <= 1 ? "About a minute left" : `About ${min} minutes left`;
}

let inflight: Promise<void> | null = null;

/**
 * Start (or resume) installing `ids`. Rows come from `components_plan`; rows
 * already installed show "Done" right away. Safe to call repeatedly.
 */
export function startInstall(ids: string[]): Promise<void> {
  if (inflight) return inflight;
  inflight = (async () => {
    const plan = install.plan && ids.every((id) => install.plan!.items.some((i) => i.id === id)) ? install.plan : await loadPlan(ids);
    const status = await call(commands.componentsStatus());
    const known = new Map<string, ComponentStatus>();
    for (const c of plan?.items ?? []) known.set(c.id, c);
    if (status.ok) for (const c of status.data.components) if (ids.includes(c.id)) known.set(c.id, c);
    const rows = ids.map((id) => known.get(id)).filter((c): c is ComponentStatus => !!c).map(toRow);
    // Keep live states of rows we already track (e.g. resumed mid-download).
    setInstall("rows", (prev) => rows.map((r) => prev.find((p) => p.id === r.id && !isDone(r.state)) ?? r));
    const todo = install.rows.filter((r) => !isDone(r.state)).map((r) => r.id);
    if (todo.length === 0) return;
    await runInstall(todo);
  })().finally(() => (inflight = null));
  return inflight;
}

let active = 0;

async function runInstall(ids: string[]) {
  active += 1;
  setInstall(
    produce((s) => {
      s.running = true;
      for (const r of s.rows) if (ids.includes(r.id)) r.state = { phase: "queued" };
    }),
  );
  lastSample = null;
  let channel: Channel<InstallProgress> | undefined;
  try {
    channel = new Channel<InstallProgress>();
  } catch {
    // No Tauri (plain browser): nothing can be installed.
    failAll(ids, "Not running inside the app");
  }
  if (channel) {
    channel.onmessage = (p) => applyProgress(p);
    const r = await call(commands.componentsInstall(ids, channel));
    if (!r.ok) failAll(ids, r.error.message);
  }
  active -= 1;
  setInstall("running", active > 0);
}

function failAll(ids: string[], reason: string) {
  setInstall(
    produce((s) => {
      for (const r of s.rows)
        if (ids.includes(r.id) && !isDone(r.state) && r.state.phase !== "failed") r.state = { phase: "failed", reason };
    }),
  );
}

/** Retry one failed row ("Couldn't download · Retry"). */
export async function retry(id: string) {
  await runInstall([id]);
}

/** Test/fixture hook. */
export function resetInstallForTests() {
  inflight = null;
  lastSample = null;
  active = 0;
  setInstall({ rows: [], logs: [], bytesPerSec: null, running: false, offline: false, plan: null });
}

/** "18 of 28 MB" (MB = MiB, like the manifest sizes). */
export function byteProgress(bytes: number, total: number): string {
  const mb = (n: number) => Math.round(n / (1 << 20));
  return `${mb(bytes)} of ${mb(total)} MB`;
}
