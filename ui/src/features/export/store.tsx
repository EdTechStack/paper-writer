/**
 * Export state shared by the sheet (06A), the Export page (09A/09B) and the
 * toasts: per-project `export_overview`, running jobs (driven by
 * `export://progress` / `export://finished`) and the "fresh" Last exports row
 * that keeps its green tint for 10 s.
 */
import { createRoot, createSignal, type Accessor } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { Spinner } from "~/components/Spinner";
import { toast } from "~/components/Toast";
import { DrawnCheck } from "~/features/write/DrawnCheck";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type ExportFinished,
  type ExportOptions,
  type ExportOverview,
  type ExportProgress,
  type ExportStart,
} from "~/ipc/client";
import { t, tn } from "~/i18n";
import { settingsDoc } from "~/features/settings/store";
import { progressTitle } from "./model";

// ── Overview per project ─────────────────────────────────────────────────────

type OverviewEntry = { data: ExportOverview | null; error: AppError | null; loading: boolean };
const [overviews, setOverviews] = createStore<Record<string, OverviewEntry>>({});

export function overviewEntry(projectId: string): OverviewEntry | undefined {
  return overviews[projectId];
}

/** Load (or refresh) a project's export overview. */
export async function loadOverview(projectId: string): Promise<ExportOverview | null> {
  if (!overviews[projectId]) setOverviews(projectId, { data: null, error: null, loading: true });
  else setOverviews(projectId, "loading", true);
  const r = await call(commands.exportOverview(projectId));
  if (r.ok) {
    setOverviews(projectId, "data", reconcile(r.data, { key: "id" }));
    setOverviews(projectId, { error: null, loading: false });
  } else setOverviews(projectId, { error: r.error, loading: false });
  return r.ok ? r.data : null;
}

/** Tests / deep links: seed an overview without IPC. */
export function setOverviewForTests(projectId: string, data: ExportOverview | null) {
  setOverviews(projectId, { data, error: null, loading: false });
}

// ── Fresh export row (09B) ───────────────────────────────────────────────────

/** How long the newest Last exports row keeps its green tint and "✓ Just now". */
export const FRESH_MS = 10_000;

const fresh = createRoot(() => {
  const [id, setId] = createSignal<string | null>(null);
  return { id, setId };
});
let freshTimer: ReturnType<typeof setTimeout> | undefined;
/** Deep links (09B): keep the fresh row and the result toast until the snapshot. */
let holdForScreens = false;
export function holdFreshForScreens() {
  holdForScreens = true;
}

/** Id of the export record that just finished (null after 10 s). */
export const freshRecordId: Accessor<string | null> = fresh.id;

/** Mark a record fresh; `hold` keeps it (deterministic 09B snapshot). */
export function markFresh(recordId: string | null, hold = false) {
  clearTimeout(freshTimer);
  fresh.setId(recordId);
  if (recordId && !hold && !holdForScreens) freshTimer = setTimeout(() => fresh.setId(null), FRESH_MS);
}

// ── Jobs ─────────────────────────────────────────────────────────────────────

type Job = {
  jobId: string;
  projectId: string;
  fileName: string;
  options: ExportOptions;
  toastId: string;
  confirmed: boolean;
};

const jobs = new Map<string, Job>();
/** Progress spinners per toast (disposed when the toast turns into a result). */
const spinners = new Map<string, () => void>();
const dropSpinner = (toastId: string) => {
  spinners.get(toastId)?.();
  spinners.delete(toastId);
};
/** Events for jobs whose `export_run` hasn't resolved yet (fast exports can finish first). */
const early = new Map<string, Array<{ kind: "progress"; p: ExportProgress } | { kind: "finished"; p: ExportFinished }>>();

const [running, setRunning] = createSignal<Record<string, number>>({});
/** Number of exports running for a project (disables nothing; shown as state on the page button). */
export const runningCount = (projectId: string) => running()[projectId] ?? 0;
const bumpRunning = (projectId: string, d: number) =>
  setRunning((r) => ({ ...r, [projectId]: Math.max(0, (r[projectId] ?? 0) + d) }));

/** Native actions (no-ops outside Tauri). */
export const reveal = (path: string) => void call(commands.exportReveal(path));
export const openFile = (path: string) => void call(commands.exportOpen(path));

/**
 * Start an export: the caller closes its sheet right away; a sticky toast
 * tracks progress and turns into the 09B result toast (or an inline error).
 */
export async function startExport(
  projectId: string,
  options: ExportOptions,
  fileName: string,
  inline?: (e: AppError) => void,
  confirmEmptyFields = false,
): Promise<ExportStart | null> {
  // Ask Rust first: an empty-field answer must not show a "starting export" toast.
  const r = await call(commands.exportRun(projectId, options, confirmEmptyFields));
  if (!r.ok) {
    if (inline) {
      // The sheet stays open and shows the error over its footer (09S).
      inline(r.error);
    } else {
      const { icon, dispose } = createRoot((d) => ({ icon: <Spinner size={28} label={t("export.exportingState")} />, dispose: d }));
      const toastId = toast.show({ title: t("export.progressStarting"), meta: fileName, tone: "info", icon, duration: null });
      spinners.set(toastId, dispose);
      showError(toastId, r.error, () => void startExport(projectId, options, fileName, undefined, confirmEmptyFields));
    }
    return null;
  }
  if (r.data.kind === "empty-fields") {
    // Empty fields: nothing was written or started; the caller shows the question.
    return r.data;
  }
  // Started: the spinner is created outside any component, so it gets its own root.
  const { icon, dispose } = createRoot((d) => ({ icon: <Spinner size={28} label={t("export.exportingState")} />, dispose: d }));
  const toastId = toast.show({ title: t("export.progressStarting"), meta: fileName, tone: "info", icon, duration: null });
  spinners.set(toastId, dispose);
  bumpRunning(projectId, 1);
  const jobId = r.data.job_id;
  const job: Job = { jobId, projectId, fileName, options, toastId, confirmed: confirmEmptyFields };
  jobs.set(job.jobId, job);
  for (const e of early.get(job.jobId) ?? []) {
    if (e.kind === "progress") handleProgress(e.p);
    else handleFinished(e.p);
  }
  early.delete(job.jobId);
  return r.data;
}

function stash(jobId: string, e: { kind: "progress"; p: ExportProgress } | { kind: "finished"; p: ExportFinished }) {
  const l = early.get(jobId) ?? [];
  l.push(e);
  early.set(jobId, l);
}

/** `export://progress` */
export function handleProgress(p: ExportProgress) {
  const job = jobs.get(p.job_id);
  if (!job) return stash(p.job_id, { kind: "progress", p });
  toast.update(job.toastId, { title: progressTitle(p), meta: job.fileName });
}

/** `export://finished` */
export function handleFinished(p: ExportFinished) {
  const job = jobs.get(p.job_id);
  if (!job) return stash(p.job_id, { kind: "finished", p });
  jobs.delete(p.job_id);
  bumpRunning(job.projectId, -1);
  if (p.error || !p.record) {
    const err = p.error ?? { kind: "Internal" as const, message: t("export.noFile"), detail: null };
    showError(job.toastId, err, () => void startExport(job.projectId, job.options, job.fileName, undefined, job.confirmed));
    return;
  }
  const record = p.record;
  showSuccess(
    job.toastId,
    record.file_name,
    record.path,
    p.summary ?? (record.pages != null ? tn("export.page", record.pages) : undefined),
  );
  markFresh(record.id);
  // Show the row immediately, then refresh from disk (index + budget).
  const entry = overviews[job.projectId];
  if (entry?.data && !entry.data.last_exports.some((r) => r.id === record.id)) {
    setOverviews(job.projectId, "data", "last_exports", (l) => [record, ...l]);
  }
  void loadOverview(job.projectId);
  if (settingsDoc().export?.open_after_export && !record.file_name.endsWith(".zip")) openFile(record.path);
}

/** Turn a toast into the 09B success toast. */
export function showSuccess(toastId: string, fileName: string, path: string, meta: string | undefined) {
  dropSpinner(toastId);
  toast.update(toastId, {
    title: t("export.exported", { file: fileName }),
    meta,
    tone: "success",
    icon: <DrawnCheck />,
    timestamp: "now",
    actions: [
      { label: t("export.showInFinder"), onClick: () => reveal(path) },
      { label: t("export.open"), onClick: () => openFile(path) },
    ],
    duration: holdForScreens ? null : 8000,
  });
}

function showError(toastId: string, e: AppError, retry: () => void) {
  dropSpinner(toastId);
  toast.update(toastId, {
    title: t("export.failed"),
    meta: e.detail ? `${e.message} · ${e.detail}` : e.message,
    tone: "error",
    icon: undefined,
    timestamp: "now",
    actions: [{ label: t("export.tryAgain"), onClick: retry }],
    duration: null,
  });
}

let listening = false;
/** Subscribe to the export events once (Tauri only). */
export function listenExportEvents() {
  if (listening || !inTauri) return;
  listening = true;
  void events.exportProgress.listen((e) => handleProgress(e.payload));
  // eslint-disable-next-line solid/reactivity -- event callback, reads settings at call time
  void events.exportFinished.listen((e) => handleFinished(e.payload));
}

/** Tests. */
export function resetExportStoreForTests() {
  jobs.clear();
  early.clear();
  setRunning({});
  markFresh(null);
  for (const k of Object.keys(overviews)) setOverviews(k, undefined as unknown as OverviewEntry);
}
