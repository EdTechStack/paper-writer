/**
 * Pure helpers of the Notes UI (07A, 07B, 03B, 03D, 00H): relative times,
 * list grouping, match splitting, labels. Unit-tested.
 */
import { KIND_LABEL as PROJECT_KIND_LABEL } from "~/lib/format";
import type { NoteBucket, NoteKind, NoteListItem, NotePaper, ProjectSummary, UsageDto } from "~/ipc/client";

const DAY = 86_400_000;
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** Local midnight of the Monday of `d`'s week. */
function weekStart(d: Date): number {
  const m = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const back = (m.getDay() + 6) % 7;
  return m.getTime() - back * DAY;
}

/**
 * List time (07A): "now", "12m", "2h" (< 24 h), weekday in the current week
 * ("Tue"), "5d" (< 7 days), else "Oct 28" (year added when it differs).
 */
export function listTime(iso: string, now: Date): string {
  const t = new Date(iso);
  const diff = now.getTime() - t.getTime();
  if (diff < 60_000) return "now";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m`;
  if (diff < DAY) return `${Math.floor(diff / 3_600_000)}h`;
  if (t.getTime() >= weekStart(now)) return WEEKDAYS[t.getDay()]!;
  if (diff < 7 * DAY) return `${Math.floor(diff / DAY)}d`;
  const md = `${MONTHS[t.getMonth()]} ${t.getDate()}`;
  return t.getFullYear() === now.getFullYear() ? md : `${md}, ${t.getFullYear()}`;
}

/** 03D entry meta day: weekday in the current week ("Mon"), else "31 Oct". */
export function dayLabel(iso: string, now: Date): string {
  const t = new Date(iso);
  if (t.getTime() >= weekStart(now) && t.getTime() <= now.getTime() + DAY) return WEEKDAYS[t.getDay()]!;
  const dm = `${t.getDate()} ${MONTHS[t.getMonth()]}`;
  return t.getFullYear() === now.getFullYear() ? dm : `${dm} ${t.getFullYear()}`;
}

/** "edited just now" · "edited 5 min ago" · "edited 2h ago" · "edited 2 days ago" · "edited 28 Oct". */
export function editedLabel(iso: string, now: Date): string {
  const t = new Date(iso);
  const diff = now.getTime() - t.getTime();
  if (diff < 60_000) return "edited just now";
  if (diff < 3_600_000) return `edited ${Math.floor(diff / 60_000)} min ago`;
  if (diff < DAY) return `edited ${Math.floor(diff / 3_600_000)}h ago`;
  const days = Math.floor(diff / DAY);
  if (days < 7) return days === 1 ? "edited yesterday" : `edited ${days} days ago`;
  return `edited ${dayLabel(iso, now)}`;
}

export const KIND_LABEL: Record<NoteKind, string> = {
  paper: "Paper note",
  idea: "Idea",
  supervisor: "Supervisor",
  general: "Note",
};

/** Chip under the excerpt (07A): Supervisor / Idea notes without a paper. */
export function kindChip(item: Pick<NoteListItem, "kind" | "paper">): string | null {
  if (item.paper) return null;
  if (item.kind === "supervisor") return "Supervisor";
  if (item.kind === "idea") return "Idea";
  return null;
}

export const BUCKET_LABEL: Record<NoteBucket, string> = {
  pinned: "Pinned",
  "this-week": "This week",
  earlier: "Earlier",
};

export type ListGroup = { label: string; items: NoteListItem[] };

/**
 * Group the (already ordered) list by bucket: PINNED, THIS WEEK, EARLIER. While
 * searching there is one group "3 NOTES" (07B).
 */
export function groupNotes(items: readonly NoteListItem[], searching: boolean): ListGroup[] {
  if (searching)
    return [{ label: `${items.length} ${items.length === 1 ? "note" : "notes"}`, items: [...items] }];
  const order: NoteBucket[] = ["pinned", "this-week", "earlier"];
  return order
    .map((b) => ({ label: BUCKET_LABEL[b], items: items.filter((i) => i.bucket === b) }))
    .filter((g) => g.items.length > 0);
}

export type Segment = { text: string; match: boolean };

/** Split `text` at UTF-16 ranges `[start, end)` (07B accent matches). */
export function splitMatches(
  text: string,
  ranges: readonly (readonly [number, number] | number[])[],
): Segment[] {
  const sorted = [...ranges].map((r) => [r[0]!, r[1]!] as const).sort((a, b) => a[0] - b[0]);
  const out: Segment[] = [];
  let at = 0;
  for (const [s, e] of sorted) {
    const from = Math.max(at, Math.min(s, text.length));
    const to = Math.min(e, text.length);
    if (to <= from) continue;
    if (from > at) out.push({ text: text.slice(at, from), match: false });
    out.push({ text: text.slice(from, to), match: true });
    at = to;
  }
  if (at < text.length || out.length === 0) out.push({ text: text.slice(at), match: false });
  return out;
}

/** Case-insensitive occurrences of every query word in `text` (`[from, to)`, merged, sorted). */
export function findMatches(text: string, query: string): Array<[number, number]> {
  const words = query
    .toLowerCase()
    .split(/\s+/)
    .filter((w) => w.length > 0);
  if (!words.length) return [];
  const lower = text.toLowerCase();
  const hits: Array<[number, number]> = [];
  for (const w of words) {
    let i = lower.indexOf(w);
    while (i >= 0) {
      hits.push([i, i + w.length]);
      i = lower.indexOf(w, i + w.length);
    }
  }
  hits.sort((a, b) => a[0] - b[0] || b[1] - a[1]);
  const merged: Array<[number, number]> = [];
  for (const h of hits) {
    const last = merged[merged.length - 1];
    if (last && h[0] <= last[1]) last[1] = Math.max(last[1], h[1]);
    else merged.push([h[0], h[1]]);
  }
  return merged;
}

/** "p. 4" from a 0-based page. */
export const pageLabel = (page: number | null | undefined) => (page == null ? null : `p. ${page + 1}`);

/** 07A "Source" row: "Abernathy et al. 2020, p. 4". */
export function sourceDetail(p: NotePaper): string {
  const page = pageLabel(p.page);
  return page ? `${p.short}, ${page}` : p.short;
}

/** 07A "Used in" row: "Ch 3 · §3.1, line 42". */
export function usageLabel(u: UsageDto): string {
  return `${u.label}, line ${u.line}`;
}

/** "Ch 3" chip in the list: the chapter part of the anchor label. */
export function chapterChip(u: UsageDto | null): string | null {
  if (!u || u.lost) return null;
  return u.label.split(" · ")[0] ?? u.label;
}

/** Card heading for 03B/03D: the paper title for paper notes, else the note title. */
export function cardTitle(item: Pick<NoteListItem, "title" | "paper">): string {
  return item.paper?.title ?? item.title;
}

/** `[[Title]]` link to a note (Copy link). */
export const wikiLink = (title: string) => `[[${title}]]`;

/** Title for a new note by the active filter. */
export function newNoteKind(filter: string): NoteKind {
  if (filter === "ideas") return "idea";
  if (filter === "supervisor") return "supervisor";
  return "general";
}

/**
 * 03B auto-selection: the card whose anchor sits on the cursor line of `file`,
 * else a paper note about a key cited on that line.
 */
export function cardAtCursor(
  items: readonly NoteListItem[],
  file: string,
  cursorLine: number,
  lineText: string,
): NoteListItem | null {
  const anchored = items.find(
    (i) => i.anchor && !i.anchor.lost && i.anchor.file === file && i.anchor.line === cursorLine,
  );
  if (anchored) return anchored;
  const keys = new Set([...lineText.matchAll(/@([A-Za-z][\w:-]*)/g)].map((m) => m[1]!));
  return items.find((i) => i.paper && keys.has(i.paper.citekey)) ?? null;
}

/** 1-based line of the first `@key` citation in `text` (03B "cited l. 9"). */
export function citedLine(text: string, key: string): number | null {
  const re = new RegExp(`@${key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\w:-])`);
  const m = re.exec(text);
  if (!m) return null;
  let line = 1;
  for (let i = 0; i < m.index; i++) if (text.charCodeAt(i) === 10) line++;
  return line;
}

/** The source line inside a pasted quote block: `— @khan2018, p. 4`. */
const QUOTE_SOURCE = /^—\s+@([A-Za-z][\w:.-]*)(?:,\s*(.+))?$/;

/** Lines of the first blockquote (without the `> ` prefix). */
function firstBlockquoteLines(body: string): string[] {
  const lines = body.split("\n");
  const start = lines.findIndex((l) => /^\s{0,3}>/.test(l));
  if (start < 0) return [];
  const out: string[] = [];
  for (let i = start; i < lines.length && /^\s{0,3}>/.test(lines[i]!); i++)
    out.push(lines[i]!.replace(/^\s{0,3}>\s?/, ""));
  return out;
}

/** The first blockquote of a markdown body, unwrapped (Insert quote without a stored highlight). */
export function firstQuote(body: string): string | null {
  const out = firstBlockquoteLines(body).filter((l) => !QUOTE_SOURCE.test(l.trim()));
  if (!out.length) return null;
  const text = out
    .join(" ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/^[“"]|[”"]$/g, "");
  return text || null;
}

/** Cite key and printed page of a pasted quote block (`> — @key, p. 4`). */
export function noteQuoteSource(body: string): { citekey: string; page: string | null } | null {
  for (const line of firstBlockquoteLines(body)) {
    const m = QUOTE_SOURCE.exec(line.trim());
    if (m) return { citekey: m[1]!, page: m[2]?.trim() || null };
  }
  return null;
}

/** Project label in All Notes (00H "Master's Thesis", like the sidebar): the kind, else the title. */
export function projectLabel(
  project: Pick<ProjectSummary, "kind"> | undefined,
  fallback: string | null,
): string {
  return project ? PROJECT_KIND_LABEL[project.kind] : (fallback ?? "");
}

/** 07A/00H sort menu (board C8): the server order is "recently edited". */
export type NotesSort = "recent" | "created" | "title" | "paper";

/**
 * Client-side sort (the list query is UI-only and orders pinned, then updated).
 * "Recently created" uses the ULID id order; notes without a paper go last.
 */
export function sortNotes(items: readonly NoteListItem[], sort: NotesSort): NoteListItem[] {
  if (sort === "recent") return [...items];
  const out = [...items];
  if (sort === "created") out.sort((a, b) => b.id.localeCompare(a.id));
  else if (sort === "title") out.sort((a, b) => a.title.localeCompare(b.title));
  else
    out.sort((a, b) => {
      const pa = a.paper ? a.paper.title : "\u{10FFFF}";
      const pb = b.paper ? b.paper.title : "\u{10FFFF}";
      return pa.localeCompare(pb);
    });
  return out;
}
