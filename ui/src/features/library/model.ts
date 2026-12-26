/**
 * Pure helpers of the Library views (01A–01H, 00G): labels, selection,
 * search-match segments, All Papers de-duplication, paste classification.
 * Unit-tested in `__tests__/model.test.ts`.
 */
import type {
  AttachmentDto,
  Author,
  ImportScan,
  PaperRow,
  PendingImport,
  ReadingState,
} from "~/ipc/client";
import { formatCount } from "~/lib/format";
import { citedKey, compareCited, compareNum, compareText, stableSort, type HeaderSort, type SortDir } from "~/features/tables/sort";
import { computer } from "~/lib/platform";

// ── Labels ──────────────────────────────────────────────────────────────────

/** READ column: "Done" / "72%" / "Unread". */
export function readLabel(reading: ReadingState, percent: number): string {
  if (reading === "done") return "Done";
  if (reading === "unread" && percent === 0) return "Unread";
  return `${Math.max(0, Math.min(100, Math.round(percent)))}%`;
}

/** Fill of the 48×4 READ bar (0–100). */
export function readFill(reading: ReadingState, percent: number): number {
  if (reading === "done") return 100;
  return Math.max(0, Math.min(100, Math.round(percent)));
}

// ── Header sorting (Issue 3b §B1) ───────────────────────────────────────────

export type LibraryCol = "title" | "project" | "year" | "read" | "cited";

/** Direction of the first click on a header. */
export const NATURAL_DIR: Record<LibraryCol, SortDir> = { title: "asc", project: "asc", year: "desc", read: "desc", cited: "asc" };

const SORT_TEXT: Record<LibraryCol, Record<SortDir, string>> = {
  title: { asc: "title, A–Z", desc: "title, Z–A" },
  project: { asc: "project, A–Z", desc: "project, Z–A" },
  year: { desc: "year, newest first", asc: "year, oldest first" },
  read: { desc: "reading progress, most read first", asc: "reading progress, least read first" },
  cited: { asc: "chapter, uncited last", desc: "chapter, last chapter first" },
};

/** "sorted by …" text of the count line: the header sort, else relevance (01E) or recently added. */
export function sortLabel(sort: HeaderSort<LibraryCol>, searching: boolean): string {
  if (sort) return SORT_TEXT[sort.col][sort.dir];
  return searching ? "relevance" : "recently added";
}

/** 05a rule 4: the Sort by rows of the Library filter & sort menu (board C8). */
export type LibrarySortChoice = "newest" | "oldest" | "title" | "added";

export const LIBRARY_SORT_OPTIONS: readonly { value: LibrarySortChoice; label: string }[] = [
  { value: "newest", label: "Newest first" },
  { value: "oldest", label: "Oldest first" },
  { value: "title", label: "Title A–Z" },
  { value: "added", label: "Recently added" },
];

/**
 * Menu choice for a header sort; `added` = the server order (recently added).
 * `null` when the header sort has no menu row (e.g. READ, or title Z–A), so no
 * row is ticked.
 */
export function librarySortChoice(sort: HeaderSort<LibraryCol> | null): LibrarySortChoice | null {
  if (!sort) return "added";
  if (sort.col === "year") return sort.dir === "desc" ? "newest" : "oldest";
  if (sort.col === "title" && sort.dir === "asc") return "title";
  return null;
}

/** Header sort of a menu choice; `added` leaves the server order. */
export function librarySortFromChoice(choice: LibrarySortChoice): HeaderSort<LibraryCol> | null {
  switch (choice) {
    case "newest":
      return { col: "year", dir: "desc" };
    case "oldest":
      return { col: "year", dir: "asc" };
    case "title":
      return { col: "title", dir: "asc" };
    case "added":
      return null;
  }
}

/** Subtitle label of a menu choice ("newest first", …). */
export function librarySortChoiceLabel(choice: LibrarySortChoice): string {
  return choice === "title" ? "title, A–Z" : choice === "added" ? "recently added" : choice === "newest" ? "newest first" : "oldest first";
}

const progress = (r: Pick<PaperRow, "reading" | "percent">) => (r.reading === "done" ? 100 : r.percent);

/**
 * Rows in header order; `null` keeps the server order (recently added / 01E
 * relevance). Ties keep the server order. CITED IN: first chapter, uncited last.
 */
export function sortPapers<R extends PaperRow>(rows: readonly R[], sort: HeaderSort<LibraryCol>): R[] {
  if (!sort) return [...rows];
  const { col, dir } = sort;
  switch (col) {
    case "title":
      return stableSort(rows, (a, b) => compareText(a.title, b.title, dir));
    case "project":
      return stableSort(rows, (a, b) => compareText(a.project_title ?? "", b.project_title ?? "", dir) || compareText(a.title, b.title));
    case "year":
      return stableSort(rows, (a, b) => compareNum(a.year, b.year, dir));
    case "read":
      return stableSort(rows, (a, b) => compareNum(progress(a), progress(b), dir) || compareText(a.title, b.title));
    case "cited": {
      const keys = new Map(rows.map((r) => [r, citedKey(r.cited_in.map((c) => c.label))]));
      return stableSort(rows, (a, b) => compareCited(keys.get(a)!, keys.get(b)!, dir) || compareText(a.title, b.title));
    }
  }
}

/** Toolbar subtitle: "128 papers · 12 PDFs not on this Mac" (01J), else highlights. */
export function librarySubtitle(total: number, highlights: number, missing = 0): string {
  if (total === 0) return "No papers yet";
  const papers = `${formatCount(total)} ${total === 1 ? "paper" : "papers"}`;
  if (missing > 0) return `${papers} · ${formatCount(missing)} PDF${missing === 1 ? "" : "s"} not on this ${computer}`;
  return `${papers} · ${formatCount(highlights)} ${highlights === 1 ? "highlight" : "highlights"}`;
}

/** 00G subtitle: "312 papers in 4 projects". */
export function allPapersSubtitle(total: number, projects: number): string {
  return `${formatCount(total)} ${total === 1 ? "paper" : "papers"} in ${projects} ${projects === 1 ? "project" : "projects"}`;
}

/** Second line of a row: "@abernathy2020selecting" + "Abernathy, Ferraro, Hargrove, et al. · NeurIPS". */
export function metaLine(row: Pick<PaperRow, "authors_short" | "venue">): string {
  return [row.authors_short, row.venue].filter((s) => !!s && s.trim()).join(" · ");
}

/** "Dario Abernathy, Sven Ferraro, Dilip Hargrove, et al." (inspector, first three). */
export function authorsLong(authors: readonly Author[], max = 3): string {
  const names = authors.map((a) => (a.given ? `${a.given} ${a.family}` : a.family));
  if (names.length <= max) return names.join(", ");
  return `${names.slice(0, max).join(", ")}, et al.`;
}

/** "— NeurIPS 2020" part of the inspector byline. */
export function venueYear(venue: string | null | undefined, year: number | null | undefined): string {
  return [venue, year ?? null].filter((x) => x != null && x !== "").join(" ");
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "added just now" / "added today" / "added yesterday" / "added 3 Oct" / "added 3 Oct 2024". */
export function addedLabel(iso: string, now: Date): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "added";
  const diff = now.getTime() - d.getTime();
  if (diff >= 0 && diff < 5 * 60_000) return "added just now";
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(now) - day(d)) / 86_400_000);
  if (days === 0) return "added today";
  if (days === 1) return "added yesterday";
  const base = `added ${d.getDate()} ${MONTHS[d.getMonth()]}`;
  return d.getFullYear() === now.getFullYear() ? base : `${base} ${d.getFullYear()}`;
}

/** VERSIONS row: "arXiv v4 → camera-ready" (labels in order), or the single label. */
export function versionsLabel(attachments: readonly AttachmentDto[]): string | null {
  const labels = attachments.map((a) => a.label).filter((l): l is string => !!l);
  if (labels.length === 0) return null;
  return labels.join(" → ");
}

/** Inspector PAGES row: "19 · added 3 Oct". */
export function pagesLabel(pageCount: number | null | undefined, added: string, now: Date): string {
  // 01S: a paper without a PDF has no page count; the design shows an em dash.
  if (!pageCount) return "—";
  return `${pageCount} · ${addedLabel(added, now)}`;
}

// ── Search matches ──────────────────────────────────────────────────────────

export type Segment = { text: string; hit: boolean };

/** Split `text` by `[start, end)` UTF-16 ranges (JS string indices) into plain/hit segments. */
export function segments(text: string, ranges: readonly (readonly [number, number])[] | null | undefined): Segment[] {
  if (!ranges || ranges.length === 0) return [{ text, hit: false }];
  const sorted = [...ranges]
    .map(([a, b]) => [Math.max(0, Math.min(a, text.length)), Math.max(0, Math.min(b, text.length))] as const)
    .filter(([a, b]) => b > a)
    .sort((x, y) => x[0] - y[0]);
  const out: Segment[] = [];
  let pos = 0;
  for (const [a, b] of sorted) {
    const start = Math.max(a, pos);
    if (b <= start) continue;
    if (start > pos) out.push({ text: text.slice(pos, start), hit: false });
    const last = out.at(-1);
    if (last?.hit && start === pos) last.text += text.slice(start, b);
    else out.push({ text: text.slice(start, b), hit: true });
    pos = b;
  }
  if (pos < text.length) out.push({ text: text.slice(pos), hit: false });
  return out;
}

// ── Selection (click, ⌘-click, ⇧-click, arrows, ⌘A) ─────────────────────────

export type Selection = { keys: ReadonlySet<string>; anchor: string | null; focus: string | null };
export const EMPTY_SELECTION: Selection = { keys: new Set(), anchor: null, focus: null };

export type ClickMods = { meta?: boolean; shift?: boolean };

function range(order: readonly string[], a: string, b: string): string[] {
  const i = order.indexOf(a);
  const j = order.indexOf(b);
  if (i < 0 || j < 0) return [b];
  const [lo, hi] = i <= j ? [i, j] : [j, i];
  return order.slice(lo, hi + 1);
}

/** Row click with modifiers (Finder semantics). `toggle` = the checkbox column. */
export function clickSelect(sel: Selection, key: string, order: readonly string[], mods: ClickMods & { toggle?: boolean } = {}): Selection {
  if (mods.shift && sel.anchor) {
    const keys = new Set(mods.meta ? sel.keys : []);
    for (const k of range(order, sel.anchor, key)) keys.add(k);
    return { keys, anchor: sel.anchor, focus: key };
  }
  if (mods.meta || mods.toggle) {
    const keys = new Set(sel.keys);
    if (keys.has(key)) keys.delete(key);
    else keys.add(key);
    return { keys, anchor: key, focus: keys.has(key) ? key : ([...keys].at(-1) ?? null) };
  }
  return { keys: new Set([key]), anchor: key, focus: key };
}

/** ↑/↓ (⇧ extends from the anchor). */
export function arrowSelect(sel: Selection, order: readonly string[], dir: 1 | -1, extend: boolean): Selection {
  if (order.length === 0) return sel;
  const cur = sel.focus ? order.indexOf(sel.focus) : -1;
  const next = cur < 0 ? (dir > 0 ? 0 : order.length - 1) : Math.max(0, Math.min(order.length - 1, cur + dir));
  const key = order[next]!;
  if (extend && sel.anchor) return { keys: new Set(range(order, sel.anchor, key)), anchor: sel.anchor, focus: key };
  return { keys: new Set([key]), anchor: key, focus: key };
}

export function selectAll(order: readonly string[], sel: Selection): Selection {
  return { keys: new Set(order), anchor: sel.anchor ?? order[0] ?? null, focus: sel.focus ?? order[0] ?? null };
}

/** Drop keys that are no longer listed (after a refetch / filter change). */
export function pruneSelection(sel: Selection, order: readonly string[]): Selection {
  const present = new Set(order);
  const keys = new Set([...sel.keys].filter((k) => present.has(k)));
  if (keys.size === sel.keys.size && (!sel.focus || present.has(sel.focus))) return sel;
  const focus = sel.focus && present.has(sel.focus) ? sel.focus : ([...keys].at(-1) ?? null);
  return { keys, anchor: sel.anchor && present.has(sel.anchor) ? sel.anchor : focus, focus };
}

/** Selected keys in list order. */
export function orderedSelection(sel: Selection, order: readonly string[]): string[] {
  return order.filter((k) => sel.keys.has(k));
}

/**
 * Row click (Issue 3b §B1). Normal mode: a plain click selects one row; ⌘/⇧-click
 * extend the selection and switch to Select mode. Select mode: a plain click
 * toggles the row's checkbox. `select` = whether Select mode is on afterwards.
 */
export function rowClick(
  sel: Selection,
  key: string,
  order: readonly string[],
  mods: ClickMods,
  selectMode: boolean,
): { sel: Selection; select: boolean } {
  if (!selectMode && !mods.meta && !mods.shift) return { sel: clickSelect(sel, key, order), select: false };
  return { sel: clickSelect(sel, key, order, { ...mods, toggle: !mods.shift }), select: true };
}

/** Leaving Select mode ("Done", Esc): keep the focused row as the single selection. */
export function leaveSelect(sel: Selection): Selection {
  const f = sel.focus;
  return f ? { keys: new Set([f]), anchor: f, focus: f } : EMPTY_SELECTION;
}

/** Entering Select mode with the button: nothing checked yet, the inspector keeps its paper. */
export function enterSelect(sel: Selection): Selection {
  return { keys: new Set(), anchor: sel.focus, focus: sel.focus };
}

/** Header checkbox state. */
export function headerCheck(sel: Selection, total: number): "none" | "some" | "all" {
  if (sel.keys.size === 0) return "none";
  return sel.keys.size >= total && total > 0 ? "all" : "some";
}

// ── All Papers (00G) ────────────────────────────────────────────────────────

/** Row key; All Papers rows are per project. */
export const rowKey = (r: Pick<PaperRow, "project_id" | "citekey">, across: boolean) => (across ? `${r.project_id}/${r.citekey}` : r.citekey);

/** `other_projects` = ids of the other projects that have the paper. */
export type AllPapersRow = PaperRow & { other_projects: string[] };

/**
 * The same paper in several projects shows once ("Master's Thesis +1"), keyed by
 * cite key: the first row in list order wins, the others become `other_projects`.
 */
export function dedupeAcrossProjects(rows: readonly PaperRow[]): AllPapersRow[] {
  const byKey = new Map<string, AllPapersRow>();
  const out: AllPapersRow[] = [];
  for (const r of rows) {
    const seen = byKey.get(r.citekey);
    if (seen) {
      if (r.project_id !== seen.project_id && !seen.other_projects.includes(r.project_id)) seen.other_projects.push(r.project_id);
      continue;
    }
    const row: AllPapersRow = { ...r, other_projects: [] };
    byKey.set(r.citekey, row);
    out.push(row);
  }
  return out;
}

// ── Pending imports (01B) ───────────────────────────────────────────────────

/** Pending rows shown on top: queued/fetching/offline/failed; done/duplicate drop out. */
export function visiblePending(items: readonly PendingImport[]): PendingImport[] {
  return items.filter((i) => i.state === "queued" || i.state === "fetching" || i.state === "offline" || i.state === "failed" || i.state === "duplicate");
}

/** Merge an `import://progress` delta into the pending list (by id). */
export function mergePending(list: readonly PendingImport[], delta: readonly PendingImport[]): PendingImport[] {
  const next = [...list];
  for (const d of delta) {
    const i = next.findIndex((p) => p.id === d.id);
    if (i >= 0) next[i] = d;
    else next.push(d);
  }
  return next;
}

/** 01S inline row status; the row adds the action ("Retry", "Show", "Add details…"). */
export function pendingStatus(p: PendingImport): string {
  switch (p.state) {
    case "offline":
      return "Offline · will retry";
    case "failed":
      // Lookup failures are a network fact, not "no match" (01S).
      return /no match/i.test(p.message ?? "") ? "No match" : "Couldn’t reach Crossref";
    case "duplicate":
      return "Already in Library";
    default:
      return "Fetching metadata…";
  }
}

/** Inline action after `pendingStatus` (01S): Retry, Show, or Add details…. */
export function pendingAction(p: PendingImport): "retry" | "show" | "details" | null {
  switch (p.state) {
    case "failed":
      return /no match/i.test(p.message ?? "") ? "details" : "retry";
    case "duplicate":
      return p.citekey ? "show" : null;
    default:
      return null;
  }
}

// ── ⌘V paste + 01C field ─────────────────────────────────────────────────────

const DOI_RE = /\b10\.\d{4,9}\/[-._;()/:A-Za-z0-9]+/;
const ARXIV_RE = /(?:arxiv\.org\/(?:abs|pdf)\/|arXiv:\s?)?(\d{4}\.\d{4,5})(v\d+)?/i;

/** What a pasted text is (Library ⌘V); `null` = not something we import. */
export function classifyPaste(text: string): "doi" | "arxiv" | "bibtex" | null {
  const t = text.trim();
  if (!t) return null;
  if (/^@\w+\s*\{/m.test(t)) return "bibtex";
  if (DOI_RE.test(t)) return "doi";
  if (/arxiv/i.test(t) && ARXIV_RE.test(t)) return "arxiv";
  if (/^\d{4}\.\d{4,5}(v\d+)?$/.test(t)) return "arxiv";
  return null;
}

/** 01C BigTitleField: the URL scheme is shown muted ("https://" grey, rest dark). */
export function splitScheme(text: string): { scheme: string; rest: string } {
  const m = /^(https?:\/\/)/i.exec(text);
  return m ? { scheme: m[1]!, rest: text.slice(m[1]!.length) } : { scheme: "", rest: text };
}

// ── Zotero (01F) ────────────────────────────────────────────────────────────

/**
 * "202 of 214 items selected · 186 PDFs": the union of the chosen collections'
 * item indices (`ScannedCollection.items`); PDFs scale with the share selected
 * (the scan has no per-item PDF flag).
 */
export function zoteroSelection(scan: ImportScan, selected: ReadonlySet<string>): { items: number; pdfs: number } {
  if (scan.collections.length === 0 || selected.size === scan.collections.length) return { items: scan.items, pdfs: scan.pdfs };
  const union = new Set<number>();
  for (const c of scan.collections) if (selected.has(c.id)) for (const i of c.items) union.add(i);
  const items = Math.min(scan.items, union.size);
  const pdfs = scan.items > 0 ? Math.round((scan.pdfs * items) / scan.items) : 0;
  return { items, pdfs };
}

// ── BibTeX block (01B inspector) ────────────────────────────────────────────

export type BibToken = { text: string; kind: "punct" | "key" | "plain" };

/** Syntax colors of the BibTeX block: `@type{` and the final `}` muted, the key accent. */
export function bibTokens(bibtex: string): BibToken[] {
  const m = /^(\s*@\w+\s*\{)([^,\s]+)(,)/.exec(bibtex);
  if (!m) return [{ text: bibtex, kind: "plain" }];
  const head = m[0];
  const body = bibtex.slice(head.length);
  const end = body.lastIndexOf("}");
  const out: BibToken[] = [
    { text: m[1]!, kind: "punct" },
    { text: m[2]!, kind: "key" },
    { text: m[3]!, kind: "punct" },
  ];
  if (end < 0) out.push({ text: body, kind: "plain" });
  else {
    out.push({ text: body.slice(0, end), kind: "plain" });
    out.push({ text: body.slice(end), kind: "punct" });
  }
  return out;
}

// ── Collections ─────────────────────────────────────────────────────────────

/** Collection palette (issue §1.1): the blue family + muted hues + neutral gray. */
export const COLLECTION_COLORS = ["#2F6BEB", "#7FA3F2", "#B9CBF7", "#5B7FD6", "#8E9BB8", "#6FA8A0", "#B79BD6", "#A1A1A6"] as const;

/** First palette color not used yet (cycles). */
export function nextCollectionColor(used: readonly (string | null)[]): string {
  const taken = new Set(used.filter(Boolean).map((c) => c!.toUpperCase()));
  return COLLECTION_COLORS.find((c) => !taken.has(c)) ?? COLLECTION_COLORS[used.length % COLLECTION_COLORS.length]!;
}

/** "Retrieval 2" for a taken name. */
export function uniqueName(base: string, taken: readonly string[]): string {
  const set = new Set(taken.map((t) => t.toLowerCase()));
  if (!set.has(base.toLowerCase())) return base;
  for (let i = 2; ; i++) if (!set.has(`${base} ${i}`.toLowerCase())) return `${base} ${i}`;
}
