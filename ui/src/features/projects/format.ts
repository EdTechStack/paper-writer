/**
 * Pure formatting for the projects screens (00B cards/hero, 00C meta tokens,
 * 00E rows). Everything takes `now` explicitly so screenshots and tests are
 * deterministic (`now()` is frozen in `--screen` mode).
 */
import type { Language, ProjectKind, ProjectSummary } from "~/ipc/client";
import { ENGINE_LABEL, KIND_LABEL } from "~/lib/format";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAY_MS = 86_400_000;

/** Sentence-case kind for meta lines ("Bachelor’s thesis", "Seminar report"). */
export const KIND_SENTENCE: Record<ProjectKind, string> = {
  "masters-thesis": "Master’s thesis",
  "bachelors-thesis": "Bachelor’s thesis",
  "phd-dissertation": "PhD dissertation",
  paper: "Paper",
  "seminar-report": "Seminar report",
  expose: "Exposé",
};

/** "What are you writing?" hint line (00C). */
export const KIND_HINT: Record<ProjectKind, string> = {
  "masters-thesis": "40–100 pages · chapters",
  "bachelors-thesis": "25–60 pages · chapters",
  "phd-dissertation": "150–300 pages · chapters, often publication-based",
  paper: "4–12 pages · sections",
  "seminar-report": "10–25 pages · sections",
  expose: "5–10 pages · research proposal for your thesis",
};

export const LANGUAGE_LABEL: Record<Language, string> = { en: "English", de: "German", "en+de": "English & German" };

/** Parse "YYYY-MM-DD" (or an RFC 3339 timestamp) as a calendar day in UTC. */
function utcDay(iso: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return null;
  return Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
}

function today(now: Date): number {
  return Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
}

/** Whole calendar days from `now` to `due` (negative when overdue). */
export function daysUntil(due: string, now: Date): number | null {
  const d = utcDay(due);
  return d == null ? null : Math.round((d - today(now)) / DAY_MS);
}

/** "14 Feb" */
export function shortDate(iso: string): string {
  const d = utcDay(iso);
  if (d == null) return iso;
  const date = new Date(d);
  return `${date.getUTCDate()} ${MONTHS[date.getUTCMonth()]}`;
}

/** "14 Feb 2027" (00C due token). */
export function longDate(iso: string): string {
  const d = utcDay(iso);
  if (d == null) return iso;
  const date = new Date(d);
  return `${date.getUTCDate()} ${MONTHS[date.getUTCMonth()]} ${date.getUTCFullYear()}`;
}

/** "Jul 2024" */
export function monthYear(iso: string): string {
  const d = utcDay(iso);
  if (d == null) return iso;
  const date = new Date(d);
  return `${MONTHS[date.getUTCMonth()]} ${date.getUTCFullYear()}`;
}

/** Hero due stat: value "14 Feb" + caption "due · 101 days". */
export function dueStat(due: string | null, now: Date): { value: string; caption: string } | null {
  if (!due) return null;
  const days = daysUntil(due, now);
  if (days == null) return null;
  const value = shortDate(due);
  if (days === 0) return { value, caption: "due · today" };
  if (days === 1) return { value, caption: "due · tomorrow" };
  if (days > 0) return { value, caption: `due · ${days} days` };
  const late = -days;
  return { value, caption: `overdue · ${late} ${late === 1 ? "day" : "days"}` };
}

/** "just now" · "12 min ago" · "3 h ago" · "2 d ago" · "Mar 2025". */
export function relativeTime(iso: string | null, now: Date): string {
  if (!iso) return "";
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  const diff = Math.max(0, now.getTime() - t);
  const min = diff / 60_000;
  if (min < 1) return "just now";
  if (min < 60) return `${Math.round(min)} min ago`;
  const h = min / 60;
  if (h < 24) return `${Math.round(h)} h ago`;
  const d = Math.round(h / 24);
  if (d < 30) return `${d} d ago`;
  return monthYear(iso);
}

/** "Today at 09:12" · "3 Nov at 09:12" (00L crash banner). */
export function crashTime(iso: string, now: Date): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const sameDay =
    d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
  return sameDay ? `Today at ${hh}:${mm}` : `${d.getDate()} ${MONTHS[d.getMonth()]} at ${hh}:${mm}`;
}

/** Leading label of a project's meta lines ("Seminar paper", else the kind). */
export function projectLabel(p: Pick<ProjectSummary, "short_title" | "kind">): string {
  return p.short_title ?? KIND_SENTENCE[p.kind];
}

/**
 * 00B card meta: "Seminar paper · edited 2 d ago" · "Bachelor’s thesis · Jul
 * 2024" (submitted: the submission month).
 */
export function cardMeta(p: ProjectSummary, now: Date): string {
  const label = projectLabel(p);
  if (p.status === "submitted") {
    const when = p.due ?? p.last_edited;
    return when ? `${label} · ${monthYear(when)}` : `${label} · Submitted`;
  }
  const edited = relativeTime(p.last_edited, now);
  if (!edited) return label;
  // Older than a month reads as a date ("Jun 2026"), not "edited Jun 2026".
  return /^[A-Z][a-z]{2} \d{4}$/.test(edited) ? `${label} · ${edited}` : `${label} · edited ${edited}`;
}

/**
 * 00E row meta: "Retrieval-Augmented LMs · Typst" · "Bachelor’s thesis · Submitted"
 * · "Workshop paper · LaTeX · edited 5 d ago". A foreign read-only LaTeX folder
 * carries no edit age; app-made LaTeX behaves like Typst.
 */
export function switcherMeta(p: ProjectSummary, now: Date, current = false): string {
  const parts = [projectLabel(p)];
  if (p.status === "submitted") {
    parts.push("Submitted");
    return parts.join(" · ");
  }
  parts.push(ENGINE_LABEL[p.engine]);
  const edited = !current && !p.read_only ? relativeTime(p.last_edited, now) : "";
  if (edited) parts.push(/^[A-Z][a-z]{2} \d{4}$/.test(edited) ? edited : `edited ${edited}`);
  return parts.join(" · ");
}

/** 00E row title: the current project shows its kind ("Master's Thesis"), others their title. */
export function switcherTitle(p: ProjectSummary, current: boolean): string {
  return current ? KIND_LABEL[p.kind] : p.title;
}

/** Hero progress: 6 bars (one per chapter) with the share done, plus "Chapter 3 of 6". */
export function chapterBars(p: Pick<ProjectSummary, "chapter_progress" | "current_chapter">): {
  bars: number[];
  label: string | null;
} {
  const bars = p.chapter_progress.map((v) => Math.min(1, Math.max(0, v ?? 0)));
  const total = bars.length;
  if (total === 0) return { bars, label: null };
  const current = p.current_chapter ?? Math.min(total, bars.findIndex((v) => v < 1) + 1 || total);
  return { bars, label: `Chapter ${current} of ${total}` };
}

/** The "Continue where you left off" project: most recently opened, not archived/missing. */
export function heroProject(list: readonly ProjectSummary[]): ProjectSummary | undefined {
  let best: ProjectSummary | undefined;
  for (const p of list) {
    if (p.archived || p.missing || p.status === "archived" || !p.last_opened) continue;
    if (!best || Date.parse(p.last_opened) > Date.parse(best.last_opened!)) best = p;
  }
  return best;
}
