/**
 * Pure helpers of the Citations view (08A) and Edit Entry sheet (08B); unit-tested.
 */
import { citedKey, compareCited, compareNum, compareText, stableSort, type HeaderSort, type SortDir } from "~/features/tables/sort";
import type { CitationIssue, CitationRow, UsageDto } from "~/ipc/client";

// ── Table ────────────────────────────────────────────────────────────────────

/** `[14]` · `[?]` (unknown key) · `""` (uncited library paper). */
export function numberLabel(row: Pick<CitationRow, "number" | "issues">): string {
  if (row.number != null) return `[${row.number}]`;
  return isBroken(row) ? "[?]" : "";
}

export const isBroken = (row: Pick<CitationRow, "issues">) => row.issues.some((i) => i.kind === "key-not-found");

/** The issue shown in the STATUS column (errors first, then the first warning). */
export function primaryIssue(row: Pick<CitationRow, "issues">): CitationIssue | null {
  return row.issues.find((i) => i.severity === "error") ?? row.issues[0] ?? null;
}

/** "Abernathy et al. · NeurIPS 2020" (row meta after the key). */
export function rowMeta(row: Pick<CitationRow, "authors_short" | "venue" | "year">): string {
  const venueYear = [row.venue, row.year].filter((x) => x != null && x !== "").join(" ");
  return [row.authors_short, venueYear].filter(Boolean).join(" · ");
}

/** "64 cited of 128 in Library · refs.bib kept in sync". */
export function toolbarSubtitle(cited: number, libraryTotal: number): string {
  return `${cited.toLocaleString("en-US")} cited of ${libraryTotal.toLocaleString("en-US")} in Library · refs.bib kept in sync`;
}

// ── Inspector ────────────────────────────────────────────────────────────────

/**
 * USED IN row: "2.3 Retrieval-augmented models" → `{ number: "2.3", title: … }`;
 * labels without a leading section number ("Ch 3 · §3.1", "notes.typ") keep the
 * whole label as title.
 */
export function splitUsage(u: Pick<UsageDto, "label">): { number: string; title: string } {
  const m = /^(\d+(?:\.\d+)*)\s+(.+)$/.exec(u.label.trim());
  return m ? { number: m[1]!, title: m[2]! } : { number: "", title: u.label };
}

export function citationCount(n: number): string {
  return `${n} citation${n === 1 ? "" : "s"}`;
}

// ── BibTeX syntax coloring ──────────────────────────────────────────────────

export type BibToken = { text: string; kind: "type" | "key" | "number" | "plain" };

/**
 * Tokenize a BibTeX entry for the BIBTEX block: entry type (`@inproceedings`),
 * the cite key after `{`, and purely numeric values (`{2020}`); the rest is plain.
 */
export function bibTokens(src: string): BibToken[] {
  const out: BibToken[] = [];
  const push = (text: string, kind: BibToken["kind"]) => {
    if (!text) return;
    const last = out[out.length - 1];
    if (last && last.kind === kind) last.text += text;
    else out.push({ text, kind });
  };
  const head = /^(\s*)(@[A-Za-z]+)(\s*\{\s*)([^,\s]*)/.exec(src);
  let rest = src;
  if (head) {
    push(head[1]!, "plain");
    push(head[2]!, "type");
    push(head[3]!, "plain");
    push(head[4]!, "key");
    rest = src.slice(head[0].length);
  }
  const re = /([{"])(\d+)([}"])/g;
  let at = 0;
  for (const m of rest.matchAll(re)) {
    push(rest.slice(at, m.index! + 1), "plain");
    push(m[2]!, "number");
    push(m[3]!, "plain");
    at = m.index! + m[0].length;
  }
  push(rest.slice(at), "plain");
  return out;
}

// ── Edit Entry (08B) ────────────────────────────────────────────────────────

export type EntryTypeDef = { id: string; label: string; venue: string | null; fields: string[] };

/** Entry types offered in 08B (the backend validates any alphabetic type). */
export const ENTRY_TYPES: readonly EntryTypeDef[] = [
  { id: "article", label: "Journal article", venue: "journal", fields: ["volume", "number", "pages", "doi", "url"] },
  { id: "inproceedings", label: "Conference paper", venue: "booktitle", fields: ["pages", "doi", "url"] },
  { id: "misc", label: "Preprint / other", venue: null, fields: ["eprint", "url", "doi"] },
  { id: "book", label: "Book", venue: "publisher", fields: ["edition", "isbn", "doi", "url"] },
  { id: "incollection", label: "Book chapter", venue: "booktitle", fields: ["publisher", "pages", "doi", "url"] },
  { id: "phdthesis", label: "PhD thesis", venue: "school", fields: ["url"] },
  { id: "mastersthesis", label: "Master's thesis", venue: "school", fields: ["url"] },
  { id: "techreport", label: "Report", venue: "institution", fields: ["number", "url"] },
  { id: "online", label: "Web page", venue: null, fields: ["url", "urldate"] },
];

export function entryTypeLabel(id: string): string {
  return ENTRY_TYPES.find((t) => t.id === id)?.label ?? id;
}

/** The venue field of a type (`booktitle` for inproceedings, `journal` for article). */
export function venueField(type: string): string | null {
  return ENTRY_TYPES.find((t) => t.id === type)?.venue ?? null;
}

const LABELS: Record<string, string> = {
  title: "Title",
  author: "Authors",
  year: "Year",
  booktitle: "Booktitle",
  journal: "Journal",
  publisher: "Publisher",
  school: "School",
  institution: "Institution",
  pages: "Pages",
  doi: "DOI",
  url: "URL",
  volume: "Volume",
  number: "Number",
  eprint: "arXiv",
  edition: "Edition",
  isbn: "ISBN",
  urldate: "Accessed",
  editor: "Editors",
  note: "Note",
  month: "Month",
};

export function fieldLabel(name: string, fallback?: string): string {
  return LABELS[name] ?? fallback ?? name.charAt(0).toUpperCase() + name.slice(1);
}

export const FIELD_PLACEHOLDER: Record<string, string> = {
  pages: "e.g. 2206–2240",
  doi: "Optional",
  url: "Optional",
  year: "e.g. 2024",
};

/** Field rows of the form in display order: type+key, title, authors, year+venue, pages+doi, url, then the rest. */
export function fieldLayout(type: string, present: readonly string[]): string[][] {
  const venue = venueField(type) ?? present.find((n) => ["booktitle", "journal", "publisher", "school", "institution"].includes(n));
  const def = ENTRY_TYPES.find((t) => t.id === type);
  const shown = new Set<string>(["title", "author", "year"]);
  if (venue) shown.add(venue);
  const rows: string[][] = [["title"], ["author"], venue ? ["year", venue] : ["year"]];
  const pagesDoi = ["pages", "doi"].filter((n) => present.includes(n) || def?.fields.includes(n));
  if (pagesDoi.length) {
    rows.push(pagesDoi);
    pagesDoi.forEach((n) => shown.add(n));
  }
  if (present.includes("url") || def?.fields.includes("url")) {
    rows.push(["url"]);
    shown.add("url");
  }
  const rest = [...(def?.fields ?? []), ...present].filter((n, i, a) => !shown.has(n) && a.indexOf(n) === i);
  for (let i = 0; i < rest.length; i += 2) rows.push(rest.slice(i, i + 2));
  return rows;
}

/** BibTeX `author` value ↔ chips ("Cresswell, Ulla and Laurent, Yusuf"). */
export function splitAuthors(value: string): string[] {
  return value
    .split(/\s+and\s+/i)
    .map((a) => a.trim())
    .filter(Boolean);
}
export const joinAuthors = (names: readonly string[]) => names.map((n) => n.trim()).filter(Boolean).join(" and ");

/** Client-side checks before saving (the backend validates again). */
export function validateEntry(
  key: string,
  values: Record<string, string>,
): { field: string; message: string } | null {
  if (!/^[A-Za-z0-9_:.-]+$/.test(key)) return { field: "citekey", message: "Only letters, digits and _ : - ." };
  if (!values.title?.trim()) return { field: "title", message: "A reference needs a title" };
  const year = values.year?.trim();
  if (year && !/^\d{4}$/.test(year)) return { field: "year", message: "Four digits, e.g. 2024" };
  const doi = values.doi?.trim();
  if (doi && !/^(https?:\/\/(dx\.)?doi\.org\/)?10\.\d{4,9}\/\S+$/i.test(doi))
    return { field: "doi", message: "Doesn't look like a DOI (10.xxxx/…)" };
  return null;
}

// ── Header sorting (Issue 3b §B7) ───────────────────────────────────────────

export type CitationCol = "reference" | "year" | "used" | "status" | "key";

/** Direction of the first click on a header. */
export const CITATION_NATURAL: Record<CitationCol, SortDir> = { reference: "asc", year: "desc", used: "asc", status: "desc", key: "asc" };

/** Default order (08A): USED IN ↑ = chapter order, unused last. */
export const DEFAULT_CITATION_SORT: HeaderSort<CitationCol> = { col: "used", dir: "asc" };

/** 05a rule 4: Sort by rows of the Citations filter & sort menu. */
export type CitationSortChoice = "used" | "year" | "key";

export const CITATION_SORT_OPTIONS: readonly { value: CitationSortChoice; label: string }[] = [
  { value: "used", label: "Used in" },
  { value: "year", label: "Year" },
  { value: "key", label: "Key" },
];

/** Menu choice for a header sort; `null` when no menu row matches (no row is ticked). */
export function citationSortChoice(sort: HeaderSort<CitationCol> | null): CitationSortChoice | null {
  if (!sort) return "used";
  if (sort.col === "year" && sort.dir === "desc") return "year";
  if (sort.col === "key" && sort.dir === "asc") return "key";
  if (sort.col === "used" && sort.dir === "asc") return "used";
  return null;
}

export function citationSortFromChoice(choice: CitationSortChoice): HeaderSort<CitationCol> {
  switch (choice) {
    case "year":
      return { col: "year", dir: "desc" };
    case "key":
      return { col: "key", dir: "asc" };
    case "used":
      return DEFAULT_CITATION_SORT;
  }
}


/** 2 = error, 1 = warning, 0 = complete. */
export function severityRank(r: CitationRow): number {
  const i = primaryIssue(r);
  return !i ? 0 : i.severity === "error" ? 2 : 1;
}

/** Bibliography order: numbered first, then unknown keys, then uncited. */
const byNumber = (a: CitationRow, b: CitationRow) => {
  const na = a.number ?? (primaryIssue(a)?.kind === "key-not-found" ? 1e6 : 2e6);
  const nb = b.number ?? (primaryIssue(b)?.kind === "key-not-found" ? 1e6 : 2e6);
  return na - nb;
};
const refText = (r: CitationRow) => r.title ?? r.citekey;

/**
 * Rows in header order (ties: bibliography order, then title). USED IN sorts by
 * the first chapter a reference is used in (outline order), unused last; STATUS
 * by severity (errors, warnings, complete).
 */
export function sortCitations(rows: readonly CitationRow[], sort: HeaderSort<CitationCol>): CitationRow[] {
  const tie = (a: CitationRow, b: CitationRow) => byNumber(a, b) || compareText(refText(a), refText(b));
  if (!sort) return stableSort(rows, tie);
  const { col, dir } = sort;
  switch (col) {
    case "reference":
      return stableSort(rows, (a, b) => compareText(refText(a), refText(b), dir));
    case "key":
      return stableSort(rows, (a, b) => compareText(a.citekey, b.citekey, dir) || tie(a, b));
    case "year":
      return stableSort(rows, (a, b) => compareNum(a.year, b.year, dir) || tie(a, b));
    case "used": {
      const keys = new Map(rows.map((r) => [r, citedKey(r.used_in.map((u) => u.label))]));
      return stableSort(rows, (a, b) => compareCited(keys.get(a)!, keys.get(b)!, dir) || tie(a, b));
    }
    case "status":
      return stableSort(rows, (a, b) => compareNum(severityRank(a), severityRank(b), dir) || tie(a, b));
  }
}
