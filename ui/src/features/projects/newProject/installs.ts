/**
 * Background downloads for New Project (Issue 11 §8): LaTeX, the Typst
 * compiler and templates install while the steps are open and never block
 * Create. The last step shows what is still loading; failures stay in the
 * step they belong to.
 */
import { Channel } from "@tauri-apps/api/core";
import { createSignal } from "solid-js";
import { call, commands, type ComponentState, type InstallProgress } from "~/ipc/client";

export type InstallPhase = {
  status: "downloading" | "installed" | "failed" | "offline";
  bytes: number;
  total: number;
  reason?: string;
};

const [installs, setInstalls] = createSignal<Record<string, InstallPhase>>({});
const [revision, setRevision] = createSignal(0);
const started = new Set<string>();
/** Deep links freeze the download card in the state their board shows. */
let frozen = false;
/** The boards decide what is installed then, whatever this computer has. */
export const installsFrozen = () => frozen;

export const flowInstalls = installs;
/** Bumps when a download finishes (installed) so the preview can ask again. */
export const flowInstallRevision = revision;

export function installOf(id: string): InstallPhase | undefined {
  return installs()[id];
}

function patch(id: string, phase: InstallPhase) {
  let finished = false;
  setInstalls((cur) => {
    finished = phase.status === "installed" && cur[id]?.status !== "installed";
    return { ...cur, [id]: phase };
  });
  if (finished) setRevision((v) => v + 1);
}

/** Somebody else (onboarding, Settings) is already getting this component. */
function isRunning(state: ComponentState): boolean {
  return state.phase !== "installed" && state.phase !== "failed" && state.phase !== "not-installed";
}

/**
 * Make sure each missing component downloads in the background. Installed
 * ones are recorded and never asked again; a failure stays until Retry.
 */
export async function ensureInstalled(ids: readonly string[]): Promise<void> {
  if (frozen) return;
  const todo = [...new Set(ids)].filter((id) => !started.has(id));
  if (todo.length === 0) return;
  todo.forEach((id) => started.add(id));
  const plan = await call(commands.componentsPlan(todo));
  if (frozen) return;
  if (!plan.ok) {
    const offline = typeof navigator !== "undefined" && navigator.onLine === false;
    for (const id of todo) {
      patch(id, offline ? { status: "offline", bytes: 0, total: 0 } : { status: "failed", bytes: 0, total: 0, reason: plan.error.message });
    }
    return;
  }
  const need: string[] = [];
  const running: string[] = [];
  for (const id of todo) {
    const item = plan.data.items.find((row) => row.id === id);
    if (!item) {
      // Built in / nothing to download.
      patch(id, { status: "installed", bytes: 0, total: 0 });
      continue;
    }
    if (item.state.phase === "installed") {
      patch(id, { status: "installed", bytes: 0, total: 0 });
      continue;
    }
    if (isRunning(item.state)) {
      patch(id, runningPhase(item.state, item.size));
      running.push(id);
      continue;
    }
    // An earlier failure stays in the plan until the next install: this is that next try.
    if (plan.data.offline || (item.state.phase === "not-installed" && plan.data.download_size === 0)) {
      patch(id, { status: "offline", bytes: 0, total: item.size });
      continue;
    }
    patch(id, { status: "downloading", bytes: 0, total: item.size });
    need.push(id);
  }
  if (running.length > 0) void follow(running);
  if (need.length > 0) await startInstall(need);
}

function runningPhase(state: ComponentState, size: number): InstallPhase {
  return state.phase === "downloading"
    ? { status: "downloading", bytes: state.bytes, total: state.total || size }
    : { status: "downloading", bytes: 0, total: size };
}

const FOLLOW_MS = 700;

/** Watch downloads that another place started: their progress does not reach our channel. */
async function follow(ids: readonly string[]): Promise<void> {
  let open = [...ids];
  while (open.length > 0) {
    await new Promise((r) => setTimeout(r, FOLLOW_MS));
    open = open.filter((id) => installs()[id]?.status === "downloading");
    if (frozen || open.length === 0) return;
    const plan = await call(commands.componentsPlan(open));
    if (!plan.ok) continue;
    open = open.filter((id) => {
      const item = plan.data.items.find((row) => row.id === id);
      if (item && isRunning(item.state)) {
        patch(id, runningPhase(item.state, item.size));
        return true;
      }
      if (!item || item.state.phase === "installed") patch(id, { status: "installed", bytes: 0, total: 0 });
      else patch(id, { status: "failed", bytes: 0, total: item.size, reason: item.state.phase === "failed" ? item.state.reason : undefined });
      return false;
    });
  }
}

async function startInstall(ids: string[]): Promise<void> {
  let channel: Channel<InstallProgress>;
  try {
    channel = new Channel<InstallProgress>();
  } catch {
    for (const id of ids) patch(id, { status: "failed", bytes: 0, total: 0, reason: "Downloads are not available here" });
    return;
  }
  const totalOf = (id: string) => installs()[id]?.total ?? 0;
  channel.onmessage = (m) => {
    if (!ids.includes(m.id)) return;
    if (m.state.phase === "downloading") {
      patch(m.id, { status: "downloading", bytes: m.state.bytes, total: m.state.total || totalOf(m.id) });
    } else if (m.state.phase === "installed") {
      patch(m.id, { status: "installed", bytes: 0, total: 0 });
    } else if (m.state.phase === "failed") {
      patch(m.id, { status: "failed", bytes: 0, total: totalOf(m.id), reason: m.state.reason });
    }
  };
  const r = await call(commands.componentsInstall(ids, channel));
  if (!r.ok) {
    for (const id of ids) {
      const cur = installs()[id];
      if (cur && (cur.status === "downloading" || cur.status === "installed")) {
        patch(id, { status: "failed", bytes: cur.bytes, total: cur.total, reason: r.error.message });
      }
    }
    return;
  }
  // Started elsewhere between the plan and the install: the install skipped it silently.
  const left = ids.filter((id) => installs()[id]?.status === "downloading");
  if (left.length > 0) void follow(left);
}

/**
 * At every opening: try failed or offline downloads again. A failure stays
 * visible until it is retried; this is that retry.
 */
export function retryDeadInstalls(): void {
  if (frozen) return;
  const dead = Object.entries(installs())
    .filter(([, st]) => st.status === "failed" || st.status === "offline")
    .map(([id]) => id);
  if (dead.length === 0) return;
  const next = { ...installs() };
  for (const id of dead) {
    delete next[id];
    started.delete(id);
  }
  setInstalls(next);
  void ensureInstalled(dead);
}

/** Retry one failed/offline component. */
export function retryInstalled(id: string): void {
  started.delete(id);
  setInstalls((cur) => {
    const next = { ...cur };
    delete next[id];
    return next;
  });
  void ensureInstalled([id]);
}

/** Deep links: put the download card in the state its board shows. */
export function seedInstallsForScreen(next: Record<string, InstallPhase>): void {
  frozen = true;
  setInstalls(next);
  for (const id of Object.keys(next)) started.add(id);
}

/** Deep links that only show a state (LaTeX downloading/offline): never touch the network. */
export function freezeInstalls(): void {
  frozen = true;
}

/** Deep links with a live page: install the local components first, then wait. */
export async function installScreenComponents(ids: readonly string[]): Promise<void> {
  frozen = false;
  await ensureInstalled(ids);
  const start = performance.now();
  while (performance.now() - start < 20000) {
    const done = ids.every((id) => {
      const st = installOf(id);
      return !st || st.status === "installed" || st.status === "failed" || st.status === "offline";
    });
    if (done) break;
    await new Promise((r) => setTimeout(r, 30));
  }
}

/** Test hook: put one download in a state without a channel. */
export function setInstallPhaseForTests(id: string, phase: InstallPhase): void {
  frozen = false;
  started.add(id);
  patch(id, phase);
}

/** Test hook: forget the background downloads. */
export function resetInstallsForTests(): void {
  frozen = false;
  setInstalls({});
  started.clear();
  setRevision(0);
}
