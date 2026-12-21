import { describe, expect, it } from "vitest";
import type { CitationRow, PaperRow } from "~/ipc/client";
import { sortCitations } from "~/features/citations/model";
import { enterSelect, leaveSelect, rowClick, sortLabel, sortPapers, type Selection } from "~/features/library/model";
import { chapterRank, citedKey, compareCited, nextSort } from "../sort";

const paper = (citekey: string, extra: Partial<PaperRow> = {}): PaperRow => ({
  project_id: "p",
  citekey,
  title: citekey,
  authors_short: "",
  year: null,
  venue: null,
  reading: "unread",
  percent: 0,
  cited_in: [],
  highlight_count: 0,
  note_count: 0,
  added: "2026-01-01T00:00:00Z",
  thumb_url: null,
  has_pdf: true,
  attachment_status: "present",
  pdf_sha: null,
  is_new: false,
  needs_review: false,
  project_title: null,
  search_match: null,
  ...extra,
});
const chip = (label: string) => ({ label, file: `${label}.typ`, lines: [1] });
const keys = (rows: readonly { citekey: string }[]) => rows.map((r) => r.citekey);

describe("header sort", () => {
  it("first click uses the natural direction, the second reverses", () => {
    const a = nextSort(null, "year", "desc");
    expect(a).toEqual({ col: "year", dir: "desc" });
    expect(nextSort(a, "year", "desc")).toEqual({ col: "year", dir: "asc" });
    expect(nextSort(a, "title", "asc")).toEqual({ col: "title", dir: "asc" });
  });

  it("chapter ranks: Ch N in outline order, other files after the chapters", () => {
    expect(chapterRank("Ch 3")).toBe(3);
    expect(chapterRank("Chapter 12")).toBe(12);
    expect(chapterRank("§4")).toBeGreaterThan(100);
    expect(citedKey(["Ch 3", "Ch 2", "Ch 3"])).toEqual([2, 3]);
  });

  it("uncited sorts last in both directions", () => {
    expect(compareCited([], [2], "asc")).toBeGreaterThan(0);
    expect(compareCited([], [2], "desc")).toBeGreaterThan(0);
    expect(compareCited([2], [3], "desc")).toBeGreaterThan(0);
  });
});

describe("Library sorting (§B1)", () => {
  const rows = [
    paper("none", { title: "Zeta", year: 2017 }),
    paper("ch3", { title: "Alpha", year: 2020, cited_in: [chip("Ch 3")], reading: "done", percent: 100 }),
    paper("ch2", { title: "Beta", year: 2024, cited_in: [chip("Ch 2"), chip("Ch 4")], percent: 55 }),
    paper("ch2b", { title: "Gamma", year: null, cited_in: [chip("Ch 2")], percent: 8 }),
  ];

  it("null keeps the server order (recently added / relevance)", () => {
    expect(keys(sortPapers(rows, null))).toEqual(["none", "ch3", "ch2", "ch2b"]);
    expect(sortLabel(null, false)).toBe("recently added");
    expect(sortLabel(null, true)).toBe("relevance");
  });

  it("CITED IN by first chapter, uncited last", () => {
    expect(keys(sortPapers(rows, { col: "cited", dir: "asc" }))).toEqual(["ch2b", "ch2", "ch3", "none"]);
    expect(keys(sortPapers(rows, { col: "cited", dir: "desc" }))).toEqual(["ch3", "ch2", "ch2b", "none"]);
  });

  it("year newest first (no year last), title, reading progress", () => {
    expect(keys(sortPapers(rows, { col: "year", dir: "desc" }))).toEqual(["ch2", "ch3", "none", "ch2b"]);
    expect(sortLabel({ col: "year", dir: "desc" }, false)).toBe("year, newest first");
    expect(keys(sortPapers(rows, { col: "title", dir: "asc" }))).toEqual(["ch3", "ch2", "ch2b", "none"]);
    expect(keys(sortPapers(rows, { col: "read", dir: "desc" }))).toEqual(["ch3", "ch2", "ch2b", "none"]);
  });
});

describe("Library Select mode (§B1)", () => {
  const order = ["a", "b", "c", "d"];
  const one: Selection = { keys: new Set(["b"]), anchor: "b", focus: "b" };

  it("plain click selects one row and stays out of Select mode", () => {
    const r = rowClick(one, "c", order, {}, false);
    expect(r.select).toBe(false);
    expect([...r.sel.keys]).toEqual(["c"]);
  });

  it("⌘-click extends and enters Select mode; ⇧-click selects a range", () => {
    const m = rowClick(one, "d", order, { meta: true }, false);
    expect(m.select).toBe(true);
    expect([...m.sel.keys].sort()).toEqual(["b", "d"]);
    const s = rowClick(one, "d", order, { shift: true }, false);
    expect(s.select).toBe(true);
    expect([...s.sel.keys]).toEqual(["b", "c", "d"]);
  });

  it("in Select mode a plain click toggles the checkbox", () => {
    const on = rowClick({ keys: new Set(), anchor: "b", focus: "b" }, "c", order, {}, true);
    expect([...on.sel.keys]).toEqual(["c"]);
    const off = rowClick(on.sel, "c", order, {}, true);
    expect(off.sel.keys.size).toBe(0);
    expect(off.select).toBe(true);
  });

  it("Select starts with nothing checked; Done keeps the focused row", () => {
    expect(enterSelect(one).keys.size).toBe(0);
    expect(enterSelect(one).focus).toBe("b");
    expect([...leaveSelect({ keys: new Set(["a", "c"]), anchor: "a", focus: "c" }).keys]).toEqual(["c"]);
  });
});

describe("Citations sorting (§B7)", () => {
  const cit = (citekey: string, extra: Partial<CitationRow> = {}): CitationRow => ({
    citekey,
    number: null,
    title: citekey,
    authors_short: null,
    venue: null,
    year: null,
    used_in: [],
    issues: [],
    in_library: true,
    ...extra,
  });
  const use = (label: string) => ({ label, file: `${label}.typ`, line: 1, broken: false });
  const rows = [
    cit("unused", { title: "A" }),
    cit("ch3", { number: 2, used_in: [use("Ch 3")], issues: [{ kind: "missing-doi", severity: "warning", label: "Missing DOI", message: null, suggestion: null, fix: null }] }),
    cit("ch2late", { number: 21, used_in: [use("Ch 2")] }),
    cit("ch2", { number: 6, used_in: [use("Ch 2")] }),
  ];

  it("USED IN ↑: chapter order, ties in bibliography order, unused last", () => {
    expect(keys(sortCitations(rows, { col: "used", dir: "asc" }))).toEqual(["ch2", "ch2late", "ch3", "unused"]);
    expect(keys(sortCitations(rows, { col: "used", dir: "desc" }))).toEqual(["ch3", "ch2", "ch2late", "unused"]);
  });

  it("STATUS by severity, REFERENCE by title", () => {
    expect(sortCitations(rows, { col: "status", dir: "desc" })[0]!.citekey).toBe("ch3");
    expect(keys(sortCitations(rows, { col: "reference", dir: "asc" }))[0]).toBe("unused");
  });
});
