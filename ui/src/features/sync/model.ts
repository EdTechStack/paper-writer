/**
 * Pure copy and small derivations for the sync surfaces (10B, 05D, 00J,
 * sidebar cloud). Everything takes `now` explicitly so screenshots and
 * tests are deterministic. Plain language: versions are *backed up*; "commit",
 * "push" and "repository" only appear in Settings › Sync & Backup rows.
 */
import type {
  BackupState,
  BackupStatusEvent,
  ConflictFile,
  LargeFile,
  RemoteProject,
  SyncConflicts,
} from "~/ipc/client";
import { KIND_LABEL, ENGINE_LABEL } from "~/lib/format";
import { t, tn } from "~/i18n";
import { formatBytes, shortDate } from "~/features/export/model";
import { relativeTime } from "~/features/projects/format";

/** Icon colour group for the sidebar cloud. */
export type CloudTone = "idle" | "pushing" | "failed" | "off";

export function cloudTone(state: BackupState): CloudTone {
  switch (state) {
    case "pushing":
      return "pushing";
    case "failed":
    case "not-connected":
    case "needs-access":
      return "failed";
    case "local-only":
      return "off";
    default:
      return "idle";
  }
}

/** One-line backup state for the sidebar tooltip and 10B headline. */
export function backupSummary(status: BackupStatusEvent, now: Date): string {
  switch (status.state) {
    case "pushing":
      return status.ahead_by > 0
        ? t("sync.backup.backingUpChanges", { changes: tn("sync.backup.change", status.ahead_by) })
        : t("sync.backup.backingUp");
    case "failed":
      return t("sync.backup.failed");
    case "not-connected":
      return t("sync.backup.notYet");
    case "needs-access":
      return t("sync.backup.needsAccess");
    case "local-only":
      return t("sync.backup.localOnly");
    default: {
      if (status.ahead_by > 0) return t("sync.backup.waiting", { changes: tn("sync.backup.change", status.ahead_by) });
      if (!status.last_push_at) return t("sync.backup.notYet");
      return t("sync.backup.backedUp", { ago: relativeTime(status.last_push_at, now) });
    }
  }
}

/** Title of the 10B "Back up now" row: the same words as the cloud tooltip. */
export function backupRowSubtitle(status: BackupStatusEvent, now: Date): string {
  const parts = [backupSummary(status, now)];
  if (status.state === "idle" && status.last_push_at && status.ahead_by > 0) {
    parts.push(t("sync.backup.lastBackup", { ago: relativeTime(status.last_push_at, now) }));
  }
  const counts = backedUpCounts(status);
  if (counts) parts.push(counts);
  if (status.queued) parts.push(t("sync.backup.waitingNetwork"));
  return parts.join(" · ");
}

/** "2 milestones on GitHub" (only when something is there). */
export function backedUpCounts(status: BackupStatusEvent): string | null {
  if (status.milestones_backed_up === 0) return null;
  return tn("sync.backup.milestonesOnGithub", status.milestones_backed_up);
}

/** Retry hint for a failed backup ("Trying again in 5 min"). */
export function retryHint(status: BackupStatusEvent, now: Date): string | null {
  if (status.state !== "failed" || !status.next_retry_at) return null;
  const ms = Date.parse(status.next_retry_at) - now.getTime();
  if (!Number.isFinite(ms) || ms <= 0) return t("sync.backup.retryNow");
  const min = Math.max(1, Math.round(ms / 60_000));
  return t("sync.backup.retryIn", { count: min });
}

/** Large-file notice ("big-dataset.pdf is too large to back up (120 MB)"). */
export function largeFileNotice(file: LargeFile): string {
  return t("sync.backup.largeFile", { path: file.path, size: formatBytes(file.bytes) });
}

/** 00J card meta: "Master’s Thesis · Typst · Updated 22 h ago". */
export function remoteProjectMeta(p: RemoteProject, now: Date): string {
  const parts: string[] = [];
  if (p.kind) parts.push(KIND_LABEL[p.kind]);
  if (p.engine === "typst" || p.engine === "latex") parts.push(ENGINE_LABEL[p.engine]);
  if (p.local_project) parts.push(t("sync.remote.alreadyOnMac"));
  else if (p.updated_at) {
    const edited = relativeTime(p.updated_at, now);
    if (edited) parts.push(t("sync.remote.updated", { ago: edited }));
  }
  return parts.join(" · ");
}

/** "Saves to ~/Thesis/<name>" (00J row). */
export function targetPathLabel(path: string): string {
  const at = path.lastIndexOf("/");
  return at >= 0
    ? t("sync.remote.targetPath", { name: path.slice(at + 1) })
    : t("sync.remote.targetPathPlain", { path });
}

/** 05D banner line: "This chapter was also changed on another device." */
export function conflictBannerTitle(conflicts: SyncConflicts): string {
  if (conflicts.files.length === 0) return t("sync.conflict.bannerNone");
  if (conflicts.files.length === 1) return t("sync.conflict.bannerOne");
  return t("sync.conflict.bannerMany");
}

/** 05D sheet title: "Chapter 3 changed in two places". */
export function conflictSheetTitle(file: ConflictFile, hunks: number): string {
  // A conflict always has two versions (this Mac and the other device).
  const places = Math.max(2, hunks);
  return t("sync.conflict.sheetTitle", {
    title: file.title,
    places: places === 2 ? t("sync.conflict.twoPlaces") : t("sync.conflict.places", { count: places }),
  });
}

/** "2 files · 3 paragraphs" (05D banner detail). */
export function conflictBannerMeta(conflicts: SyncConflicts): string {
  const files = conflicts.files.length;
  const paragraphs = conflicts.files.reduce((n, f) => n + f.hunks, 0);
  return t("sync.conflict.meta", {
    files: tn("sync.conflict.file", files),
    paragraphs: tn("sync.conflict.paragraph", paragraphs),
  });
}

/** When the two sides were last changed ("This Mac today, 15:10"). */
export function conflictTimes(conflicts: SyncConflicts, now: Date): { mine: string; theirs: string } {
  return {
    mine: conflicts.mine_at ? relativeTime(conflicts.mine_at, now) : t("sync.conflict.unknown"),
    theirs: conflicts.theirs_at ? relativeTime(conflicts.theirs_at, now) : t("sync.conflict.unknown"),
  };
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const pad = (n: number) => String(n).padStart(2, "0");

/** "today, 15:10" · "yesterday, 14:52" · "3 Nov, 09:41" (local time). */
export function shortWhen(iso: string, now: Date): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86_400_000);
  if (diff === 0) return t("sync.conflict.today", { time });
  if (diff === 1) return t("sync.conflict.yesterday", { time });
  return t("sync.conflict.date", { day: d.getDate(), month: MONTHS[d.getMonth()]!, time });
}

/** File row subtitle ("Chapter 3 · 2 paragraphs"). */
export function conflictFileSubtitle(file: ConflictFile): string {
  return t("sync.conflict.fileSubtitle", { title: file.title, paragraphs: tn("sync.conflict.paragraph", file.hunks) });
}

/** Toast after a resolution ("Kept your version of “Chapter 3”"). */
export function resolveToastTitle(file: ConflictFile, choice: "keep-mine" | "keep-theirs" | "keep-both"): string {
  switch (choice) {
    case "keep-theirs":
      return t("sync.conflict.keptTheirs", { title: file.title });
    case "keep-both":
      return t("sync.conflict.keptBoth", { title: file.title });
    default:
      return t("sync.conflict.keptMine", { title: file.title });
  }
}

/** 10B status row detail ("2 milestones are on GitHub. Nothing waiting."). */
export function backupDetail(status: BackupStatusEvent): string {
  switch (status.state) {
    case "local-only":
      return t("sync.detail.localOnly");
    case "not-connected":
      return t("sync.detail.notConnected");
    case "needs-access":
      return t("sync.detail.needsAccess");
    case "failed":
      return status.reason ?? t("sync.detail.failedFallback");
    case "pushing":
      return status.ahead_by > 0
        ? t("sync.backup.backingUpChanges", { changes: tn("sync.backup.change", status.ahead_by) })
        : t("sync.backup.backingUp");
    default: {
      const counts = backedUpCounts(status);
      const waiting =
        status.ahead_by > 0
          ? t("sync.detail.changesWaiting", { changes: tn("sync.backup.change", status.ahead_by) })
          : t("sync.detail.nothingWaiting");
      if (!counts) return waiting;
      // "All 24 milestones and every autosave are on GitHub. Nothing waiting."
      return t("sync.detail.allOnGithub", { counts: counts.replace(/ on GitHub$/, ""), waiting });
    }
  }
}

/** "4 min ago" for today, "12 Sep" for older (00J row meta). */
export function updatedLabel(iso: string, now: Date): string {
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  const days = (now.getTime() - t) / 86_400_000;
  return days < 30 ? relativeTime(iso, now) : shortDate(iso, now);
}
