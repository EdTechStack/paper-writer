/**
 * History view model (Issue 4 §6; 05A/05F/05G/05H/05K). Pure functions over the
 * generated IPC types: day groups, autosave runs, row text, the toolbar subtitle,
 * compare pairs and the base picker. `api.ts` is the only IPC door.
 */
import { t, tn } from "~/i18n";
import type { BackupStatusEvent, HistoryArea, HistoryEntry } from "~/ipc/client";

export type { HistoryArea, HistoryEntry };

/** Toolbar segmented control: Writing | Notes | Papers (Issue 4 §6). */
export const FILTERS: { value: HistoryArea; label: string }[] = [
  { value: "writing", label: t("history.filters.writing") },
  { value: "notes", label: t("history.filters.notes") },
  { value: "papers", label: t("history.filters.papers") },
];

/** Consecutive autosaves from this count on collapse into one row (05K). */
export const COLLAPSE_OVER = 3;

/** Project path of a paper's file; `:` is not allowed in Windows file names (`names.rs`). */
export const paperFile = (citekey: string) => `library/papers/${citekey.replaceAll(":", "%3A")}.toml`;

/** The working tree as a compare base (`svc::NOW`); "Now 14:36" in the picker. */
export const NOW_ID = "now";

export type TimelineRow =
  | { type: "day"; key: string; label: string; first: boolean }
  | { type: "entry"; key: string; entry: HistoryEntry }
  | { type: "autosaves"; key: string; entries: HistoryEntry[]; expanded: boolean };

/**
 * Timeline rows: day eyebrows (`entry.day` + `entry.day_label` from Rust) and
 * runs of more than three consecutive autosaves folded into one expandable row
 * (a UI concern only, §6). `entries` are newest first.
 */
export function buildRows(entries: readonly HistoryEntry[], expanded: ReadonlySet<string>): TimelineRow[] {
  const rows: TimelineRow[] = [];
  let day = "";
  let run: HistoryEntry[] = [];
  const pushDay = (e: HistoryEntry) => {
    if (e.day === day) return;
    rows.push({ type: "day", key: `day:${e.day}`, label: e.day_label, first: day === "" });
    day = e.day;
  };
  const flush = () => {
    if (!run.length) return;
    const key = `auto:${run[0]!.id}`;
    if (run.length > COLLAPSE_OVER) {
      const open = expanded.has(key);
      // A collapsed run keeps one row under its newest day (05A spans "yesterday").
      pushDay(run[0]!);
      rows.push({ type: "autosaves", key, entries: run, expanded: open });
      if (open) for (const e of run) {
        pushDay(e);
        rows.push({ type: "entry", key: e.id, entry: e });
      }
    } else {
      for (const e of run) {
        pushDay(e);
        rows.push({ type: "entry", key: e.id, entry: e });
      }
    }
    run = [];
  };
  for (const e of entries) {
    // Autosaves run together (even across midnight); milestones, imports and restores break the run.
    if (e.kind === "autosave") run.push(e);
    else {
      flush();
      pushDay(e);
      rows.push({ type: "entry", key: e.id, entry: e });
    }
  }
  flush();
  return rows;
}

/** Thousands separator ("6,820"). */
export const fmt = (n: number) => n.toLocaleString("en-US");

/** "+88 words" / "−36 words" / "+412 −36 words". */
export function wordsText(added: number, removed: number): string {
  const parts: string[] = [];
  if (added) parts.push(`+${fmt(added)}`);
  if (removed) parts.push(`−${fmt(removed)}`);
  return parts.length ? t("history.words.unit", { delta: parts.join(" ") }) : t("history.words.noChanges");
}

/** Second line of an autosave row: "v23.1 · +88 words" (no area meta in the design). */
export function autosaveMeta(e: Pick<HistoryEntry, "label" | "words_added" | "words_removed">): string {
  const parts: string[] = [];
  if (e.label) parts.push(e.label);
  if (e.words_added || e.words_removed) parts.push(wordsText(e.words_added, e.words_removed));
  return parts.length ? parts.join(" · ") : t("history.autosave");
}

/** Collapsed run: "5 autosaves · v22.1–v22.5" (falls back to the word delta). */
export function autosaveRunText(entries: readonly Pick<HistoryEntry, "label" | "words_added" | "words_removed">[]): string {
  const count = tn("history.autosaveRun", entries.length);
  const newest = entries[0]?.label;
  const oldest = entries[entries.length - 1]?.label;
  if (newest && oldest) return `${count} · ${oldest === newest ? newest : `${oldest}–${newest}`}`;
  const added = entries.reduce((n, e) => n + e.words_added, 0);
  const removed = entries.reduce((n, e) => n + e.words_removed, 0);
  return added || removed ? `${count} · ${wordsText(added, removed)}` : count;
}

/** "v24" for the sidebar/flag row; `null` for unnumbered commits. */
export const vLabel = (e: Pick<HistoryEntry, "label">) => e.label;

/** Short label for a diff side chip: "v23", "Now", or the time for unnumbered commits. */
export function sideLabel(e: HistoryEntry | null | undefined): string {
  if (!e) return t("history.now");
  if (e.id === NOW_ID) return t("history.now");
  return e.label ?? e.time_label;
}

/** Milestone and restore rows show version + word deltas. */
export function showsWords(e: HistoryEntry): boolean {
  // An exported milestone shows its PDF pill instead of the word delta (05A).
  if (e.milestone?.pill) return false;
  return e.kind === "milestone" || e.kind === "restore";
}

/** The working tree as a pickable base ("Now 14:36"). */
export function nowEntry(now: Date): HistoryEntry {
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  const time = `${hh}:${mm}`;
  return {
    id: NOW_ID,
    area: "writing",
    kind: "other",
    title: t("history.now"),
    label: null,
    time: now.toISOString(),
    time_label: time,
    day: now.toISOString().slice(0, 10),
    day_label: t("history.today"),
    words_added: 0,
    words_removed: 0,
    files: [],
    files_label: null,
    meta: null,
    milestone: null,
    papers: [],
    highlights: null,
    notes: null,
    count: null,
    source: null,
    restore_of: null,
    parent: null,
    merge: false,
    author: "",
  };
}

export type BaseOption = {
  key: string;
  entry: HistoryEntry;
  /** "Previous point" / "Last milestone" / the milestone title. */
  label: string;
  /** Right-aligned version ("v23.1"). */
  meta: string;
  checked: boolean;
  /** Preceded by a separator (the "Now" row). */
  separator: boolean;
};

/**
 * 05K compare picker: the previous point in this tab, the last milestone, the
 * older named milestones, then the working tree ("Now").
 */
export function baseOptions(
  entries: readonly HistoryEntry[],
  target: HistoryEntry,
  base: HistoryEntry | null,
  now: Date,
): BaseOption[] {
  const out: BaseOption[] = [];
  const i = entries.findIndex((e) => e.id === target.id);
  const older = i < 0 ? [] : entries.slice(i + 1);
  const seen = new Set<string>();
  const add = (key: string, entry: HistoryEntry, label: string, separator = false) => {
    if (entry.id === target.id || seen.has(entry.id)) return;
    seen.add(entry.id);
    out.push({
      key,
      entry,
      label,
      meta: sideLabel(entry),
      checked: base?.id === entry.id,
      separator,
    });
  };
  const previous = older[0];
  if (previous) add("previous", previous, t("history.base.previous"));
  const lastMilestone = older.find((e) => e.kind === "milestone");
  if (lastMilestone) add("last", lastMilestone, t("history.base.lastMilestone"));
  for (const e of older) {
    if (e.kind === "milestone" && e.id !== lastMilestone?.id) add(`milestone:${e.id}`, e, e.title);
  }
  add("now", nowEntry(now), t("history.now"), true);
  return out;
}

// ── Toolbar subtitle (§6, 05K) ──────────────────────────────────────────────

export type BackupView = {
  state: "idle" | "pushing" | "failed" | "not-connected" | "local-only" | "needs-access";
  lastPushAt: number | null;
  reason: string | null;
};

/** Map the sync slice's backup status onto the subtitle's view. */
export function backupView(s: BackupStatusEvent | null | undefined): BackupView | null {
  if (!s) return null;
  return {
    state: s.state,
    lastPushAt: s.last_push_at ? Date.parse(s.last_push_at) : null,
    reason: s.reason,
  };
}

/** "4 min ago", "just now", "2 h ago", "yesterday", "3 days ago". */
export function ago(at: number, now: Date): string {
  const s = Math.max(0, Math.round((now.getTime() - at) / 1000));
  if (s < 60) return t("history.ago.justNow");
  const m = Math.round(s / 60);
  if (m < 60) return t("history.ago.minutes", { count: m });
  const h = Math.round(m / 60);
  if (h < 24) return t("history.ago.hours", { count: h });
  const d = Math.round(h / 24);
  return d === 1 ? t("history.ago.yesterday") : t("history.ago.days", { count: d });
}

/** Text half of the subtitle: "backed up to GitHub 4 min ago", "backup failed", … */
export function backupText(backup: BackupView | null, now: Date): string {
  if (!backup) return "";
  switch (backup.state) {
    case "idle":
      return backup.lastPushAt
        ? t("history.backup.backedUp", { ago: ago(backup.lastPushAt, now) })
        : t("history.backup.notYet");
    case "pushing":
      return t("history.backup.pushing");
    case "failed":
      return t("history.backup.failed");
    case "not-connected":
      return t("history.backup.notYet");
    case "local-only":
      return t("history.backup.localOnly");
    case "needs-access":
      return t("history.backup.notYet");
  }
}

/** "Retry" / "Set up" after the backup state (05K), if the state offers an action. */
export function backupAction(backup: BackupView | null): "retry" | "setup" | null {
  if (!backup) return null;
  if (backup.state === "failed") return "retry";
  if (backup.state === "not-connected" || backup.state === "needs-access") return "setup";
  if (backup.state === "idle" && !backup.lastPushAt) return "setup";
  return null;
}

/** "24 milestones · backed up to GitHub 4 min ago" (and the other backup states). */
export function historySubtitle(versionsLabel: string | null, backup: BackupView | null, now: Date): string {
  return [versionsLabel, backupText(backup, now)].filter(Boolean).join(" · ");
}

// ── Compare (§6) ───────────────────────────────────────────────────────────

/** Default base for a selected row: the previous milestone (v24 ← v23 across autosaves). */
export function defaultBase(entries: readonly HistoryEntry[], id: string): HistoryEntry | null {
  const i = entries.findIndex((e) => e.id === id);
  if (i < 0) return null;
  const target = entries[i]!;
  if (target.kind === "milestone") {
    for (let j = i + 1; j < entries.length; j++) if (entries[j]!.kind === "milestone") return entries[j]!;
  }
  const parent = target.parent ? entries.find((e) => e.id === target.parent) : undefined;
  return parent ?? entries[i + 1] ?? null;
}

/** Ordered (older → base, newer → target) pair for ⌘-click compare. */
export function orderPair(entries: readonly HistoryEntry[], a: string, b: string): { base: string; target: string } {
  const ia = entries.findIndex((e) => e.id === a);
  const ib = entries.findIndex((e) => e.id === b);
  // Newest first: the larger index is older.
  return ia > ib ? { base: a, target: b } : { base: b, target: a };
}

/** J/K / ⌃⌄ stepping through changes (1-based, clamped). */
export function stepChange(current: number, total: number, delta: 1 | -1): number {
  if (total <= 0) return 0;
  if (current <= 0) return delta > 0 ? 1 : total;
  return Math.min(total, Math.max(1, current + delta));
}

/** Pill left part: "+412 words" and "−36". */
export function pillWords(added: number, removed: number): { added: string; removed: string | null } {
  return { added: `+${fmt(added)} words`, removed: removed ? `−${fmt(removed)}` : null };
}

/** "3 notes changed" / "No note changes" for the Notes content header. */
export function notesSummary(count: number): string {
  if (!count) return t("history.notes.noChanges");
  return tn("history.notes.changed", count);
}

/** "Appendix A", "Appendix A and Section 5", "A, B and C". */
export function unmarkedParts(labels: readonly string[]): string {
  if (labels.length <= 1) return labels[0] ?? "";
  return `${labels.slice(0, -1).join(", ")} and ${labels.at(-1)}`;
}

/** "Paper list · 2 added, 1 removed since v22". */
export function paperListSummary(added: number, removed: number, base: string | null): string {
  const parts: string[] = [];
  if (added) parts.push(t("history.papers.addedPart", { count: added }));
  if (removed) parts.push(t("history.papers.removedPart", { count: removed }));
  const since = base ? t("history.papers.since", { base }) : "";
  return t("history.papers.listSummary", { parts: parts.join(", ") || t("history.papers.listNoChanges"), since });
}
