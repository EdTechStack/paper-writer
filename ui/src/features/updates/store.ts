/**
 * In-app update state (Issue 7). Mirrors `updater://changed`; the Rust service
 * owns the state machine and the seed states for deep links, so nothing here
 * invents demo content.
 */
import { createSignal } from "solid-js";
import { call, commands, events, inTauri, type UpdateState, type UpdateStatus } from "~/ipc/client";
import { checkedAt, versionLine as line } from "./format";
import { now } from "~/shell/stores";

const [status, setStatus] = createSignal<UpdateStatus | null>(null);
export { status as updaterStatus };

/** Ready = the downloaded update waits for a relaunch. */
export function updateReady(): boolean {
  return status()?.state.state === "ready";
}

export function updateState(): UpdateState | null {
  return status()?.state ?? null;
}

export async function refreshUpdater(): Promise<void> {
  if (!inTauri) return;
  const r = await call(commands.updaterStatus());
  if (r.ok) setStatus(r.data);
}

/** "Check Now" / app menu "Check for Updates…". No-op while another check runs. */
export async function checkForUpdates(): Promise<void> {
  const current = status();
  if (current?.state.state === "checking") return;
  if (!inTauri) return;
  const r = await call(commands.updaterCheck());
  if (r.ok) setStatus(r.data);
}

export async function restartToUpdate(): Promise<void> {
  if (!inTauri) return;
  await call(commands.updaterRestart());
}

/** Event + first read; safe to call twice. */
let installed = false;
export function installUpdater(): void {
  if (installed) return;
  installed = true;
  if (!inTauri) return;
  void events.updaterChanged.listen((e) => setStatus(e.payload));
  void refreshUpdater();
}

/** Test hook: seed the row without a Tauri event stream. */
export function setUpdaterStatusForTests(s: UpdateStatus | null): void {
  setStatus(s);
}

export { checkedAt };

/** "Version 0.9.0 · Checked today at 09:12" (behind the state line). */
export function versionLine(s: UpdateStatus): string {
  const checking = s.state.state === "checking" || s.state.state === "error";
  return line(s, now(), checking);
}

installUpdater();
