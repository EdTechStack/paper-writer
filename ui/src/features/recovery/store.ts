/** Recovery state (Issue 5 §5): pending crash report + open project repairs. */
import { createSignal } from "solid-js";
import { toast } from "~/components";
import { call, commands, type CrashReport, type RepairNote } from "~/ipc/client";

// ── Crash banner (00L) ──────────────────────────────────────────────────────

const [crashReport, setCrashReport] = createSignal<CrashReport | null>(null);
const [crashLoaded, setCrashLoaded] = createSignal(false);
export { crashLoaded, crashReport };

/** Load the newest pending report once per session. */
export async function loadCrashReport(): Promise<void> {
  if (crashLoaded()) return;
  const r = await call(commands.crashPending());
  // Only a run that really ended (unclean exit / main-thread panic) gets the
  // banner; UI errors and task panics are logged only (owner review 5 #8).
  if (r.ok) setCrashReport(r.data.find((x) => x.fatal !== false) ?? null);
  setCrashLoaded(true);
}

/**
 * Hide the banner now, persist the dismissal in the background. A failed
 * dismissal puts the banner back (it would otherwise return next launch).
 */
export async function dismissCrashReport(): Promise<void> {
  const report = crashReport();
  if (!report) return;
  setCrashReport(null);
  const r = await call(commands.crashDismiss(report.id));
  if (!r.ok) {
    setCrashReport(report);
    toast.show({ title: r.error.message, tone: "error" });
  }
}

/** "Show log" → reveal the crash report file in Finder. */
export function showCrashLog(): void {
  const report = crashReport();
  void call(commands.crashOpenLogs(report?.id ?? null));
}

// ── Repair banner (03L) ─────────────────────────────────────────────────────

const [repairs, setRepairs] = createSignal<Record<string, RepairNote[]>>({});
const loading = new Set<string>();
const loaded = new Set<string>();

/** Open repairs of a project (loaded once; remounts do not refetch). */
export function repairsOf(projectId: string): RepairNote[] {
  return repairs()[projectId] ?? [];
}

export function repairsLoaded(projectId: string): boolean {
  return loaded.has(projectId);
}

export async function loadRepairs(projectId: string): Promise<void> {
  if (loaded.has(projectId) || loading.has(projectId)) return;
  loading.add(projectId);
  const r = await call(commands.recoveryRepairs(projectId));
  loading.delete(projectId);
  loaded.add(projectId);
  if (r.ok) setRepairs((all) => ({ ...all, [projectId]: r.data }));
}

export async function dismissRepair(projectId: string, id: string): Promise<void> {
  const before = repairsOf(projectId);
  setRepairs((all) => ({ ...all, [projectId]: before.filter((n) => n.id !== id) }));
  const r = await call(commands.recoveryDismissRepair(projectId, id));
  if (!r.ok) {
    setRepairs((all) => ({ ...all, [projectId]: before }));
    toast.show({ title: r.error.message, tone: "error" });
  }
}

/** "Show in Finder" for the damaged copy kept next to the restored file. */
export function revealRepairFile(projectId: string, path: string): void {
  void call(commands.recoveryReveal(projectId, path)).then((r) => {
    if (!r.ok) toast.show({ title: r.error.message, tone: "error" });
  });
}

/** Tests: forget cached crash/repair state (parallel test files share the module). */
export function resetRecoveryForTests(): void {
  setCrashReport(null);
  setCrashLoaded(false);
  setRepairs({});
  loading.clear();
  loaded.clear();
}
