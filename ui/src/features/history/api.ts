/**
 * The history feature's only door to IPC. Wraps the generated bindings (vcs:
 * history/version/restore/badge/dots; diffmark: diff_*; sync: backup) and maps
 * pages onto the view model. Tests swap the whole object with `setHistoryApi`.
 */
import {
  call,
  commands,
  type BackupStatusEvent,
  type DiffFileDto,
  type DiffStatsDto,
  type HistoryEntry,
  type HistoryArea,
  type HistoryPage,
  type NotesCompareDto,
  type PapersCompareDto,
  type RenderedDiffDto,
  type ReaderDoc,
  type RestorePreview,
  type RestoreRequest,
  type RestoreResult,
  type SavedMilestone,
  type SourceDiffDto,
  type MilestonePreview,
  type Result,
} from "~/ipc/client";

export type { BackupStatusEvent, HistoryPage, RestorePreview, RestoreResult, SavedMilestone, MilestonePreview };

/** One page of the timeline, with the labels the toolbar needs. */
export type TimelinePage = {
  entries: HistoryEntry[];
  /** Cursor for the next page (`null` = end of history). */
  next: string | null;
  /** "24 milestones". */
  versionsLabel: string | null;
  /** Newest version number (sidebar badge). */
  latest: number | null;
};

export type HistoryApi = {
  list(projectId: string, filter: HistoryArea, cursor: string | null): Promise<Result<TimelinePage>>;
  entry(projectId: string, rev: string): Promise<Result<HistoryEntry>>;
  // Save Milestone (⌘S, 05C)
  preview(projectId: string): Promise<Result<MilestonePreview>>;
  saveMilestone(projectId: string, title: string, note: string | null): Promise<Result<SavedMilestone>>;
  // Restore (05B) + Undo
  restorePreview(projectId: string, request: RestoreRequest): Promise<Result<RestorePreview>>;
  restore(projectId: string, request: RestoreRequest): Promise<Result<RestoreResult>>;
  undoRestore(projectId: string, undoToken: string): Promise<Result<RestoreResult>>;
  // Badge + editor dot
  latestVersion(projectId: string): Promise<Result<number | null>>;
  changedSinceVersion(projectId: string): Promise<Result<string[]>>;
  // Backup subtitle (sync)
  backupStatus(projectId: string): Promise<Result<BackupStatusEvent>>;
  backupNow(projectId: string): Promise<Result<BackupStatusEvent>>;
  // Diff (diffmark)
  files(projectId: string, base: string, target: string): Promise<Result<DiffFileDto[]>>;
  stats(projectId: string, base: string, target: string, files: string[] | null): Promise<Result<DiffStatsDto>>;
  render(projectId: string, base: string, target: string, files: string[] | null): Promise<Result<RenderedDiffDto>>;
  source(projectId: string, base: string, target: string, path: string): Promise<Result<SourceDiffDto>>;
  // Notes / Papers history (4b findings 7–8)
  notesCompare(projectId: string, base: string, target: string): Promise<Result<NotesCompareDto>>;
  papersCompare(projectId: string, base: string, target: string): Promise<Result<PapersCompareDto>>;
  /** The paper's PDF for the Reader-style Papers view (05G). */
  readerOpen(projectId: string, citekey: string): Promise<Result<ReaderDoc>>;
};

/** Diff side for the working tree. */
export const NOW = "now";

/** 100 commits per page (§2.1); the backend caps at 100. */
export const PAGE_SIZE = 100;

export function toPage(p: HistoryPage): TimelinePage {
  return {
    entries: p.entries,
    next: p.next_cursor,
    versionsLabel: p.versions_label || null,
    latest: p.latest_version,
  };
}

const ipcApi: HistoryApi = {
  list: async (p, filter, cursor) => {
    const r = await call(commands.historyList(p, filter, cursor, PAGE_SIZE));
    return r.ok ? { ok: true, data: toPage(r.data) } : r;
  },
  entry: (p, rev) => call(commands.historyEntry(p, rev)),
  preview: (p) => call(commands.historyMilestonePreview(p)),
  saveMilestone: (p, title, note) => call(commands.historySaveMilestone(p, title, note)),
  restorePreview: (p, request) => call(commands.historyRestorePreview(p, request)),
  restore: (p, request) => call(commands.historyRestore(p, request)),
  undoRestore: (p, undoToken) => call(commands.historyUndoRestore(p, undoToken)),
  latestVersion: async (p) => {
    const r = await call(commands.historyLatestVersion(p));
    return r.ok ? { ok: true, data: r.data?.version ?? null } : r;
  },
  changedSinceVersion: (p) => call(commands.historyChangedFiles(p)),
  backupStatus: (p) => call(commands.backupStatus(p)),
  backupNow: (p) => call(commands.backupNow(p)),
  files: (p, base, target) => call(commands.diffFiles(p, base, target)),
  stats: (p, base, target, files) => call(commands.diffStats(p, base, target, files)),
  render: (p, base, target, files) => call(commands.diffRender(p, base, target, files)),
  source: (p, base, target, path) => call(commands.diffSource(p, base, target, path)),
  notesCompare: (p, base, target) => call(commands.historyNotesCompare(p, base, target)),
  papersCompare: (p, base, target) => call(commands.historyPapersCompare(p, base, target)),
  readerOpen: (p, citekey) => call(commands.readerOpen(p, citekey, null)),
};

let current: HistoryApi = ipcApi;

/** The active API (IPC in the app, a fake in tests). */
export const api = (): HistoryApi => current;

/** Test hook: replace (part of) the API; `null` restores IPC. */
export function setHistoryApi(fake: Partial<HistoryApi> | null) {
  current = fake ? { ...ipcApi, ...fake } : ipcApi;
}
