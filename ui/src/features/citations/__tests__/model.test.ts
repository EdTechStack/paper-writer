import { describe, expect, it } from "vitest";
import type { CitationIssue, CitationRow } from "~/ipc/client";
import { chips } from "../CitationsView";
import { splitLabel } from "../Inspector";
import {
  bibTokens,
  fieldLayout,
  joinAuthors,
  numberLabel,
  primaryIssue,
  rowMeta,
  sortCitations,
  splitAuthors,
  splitUsage,
  toolbarSubtitle,
  validateEntry,
} from "../model";
import { citekeyExample } from "../../settings/panes/Citations";
import { formatBytes } from "../../settings/panes/Library";

const issue = (kind: CitationIssue["kind"], severity: CitationIssue["severity"], label: string): CitationIssue => ({
  kind,
  severity,
  label,
  message: null,
  suggestion: kind === "key-not-found" ? "dagnino2023fewshot" : null,
  fix: null,
});

const row = (citekey: string, extra: Partial<CitationRow> = {}): CitationRow => ({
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

describe("08A table", () => {
  it("numbers: [14], [?] for unknown keys, blank when uncited", () => {
    expect(numberLabel(row("a", { number: 14 }))).toBe("[14]");
    expect(numberLabel(row("b", { issues: [issue("key-not-found", "error", "Key not found")] }))).toBe("[?]");
    expect(numberLabel(row("c"))).toBe("");
  });

  it("status: errors first, meta line, toolbar subtitle", () => {
    const r = row("x", { issues: [issue("missing-doi", "warning", "Missing DOI"), issue("key-not-found", "error", "Key not found")] });
    expect(primaryIssue(r)!.label).toBe("Key not found");
    expect(rowMeta({ authors_short: "Abernathy et al.", venue: "NeurIPS", year: 2020 })).toBe("Abernathy et al. · NeurIPS 2020");
    expect(toolbarSubtitle(64, 128)).toBe("64 cited of 128 in Library · refs.bib kept in sync");
  });

  it("sorts in bibliography order: numbered, then unknown keys, then uncited", () => {
    const rows = [row("u", { title: "Zeta" }), row("b", { issues: [issue("key-not-found", "error", "x")] }), row("n2", { number: 2 }), row("n1", { number: 1 })];
    expect(sortCitations(rows, null).map((r) => r.citekey)).toEqual(["n1", "n2", "b", "u"]);
    expect(sortCitations(rows, { col: "status", dir: "desc" })[0]!.citekey).toBe("b");
  });

  it("USED IN chips: one per file, broken ones kept, at most two", () => {
    const c = chips([
      { label: "Ch 2", file: "c2.typ", line: 3, broken: false },
      { label: "Ch 2", file: "c2.typ", line: 9, broken: false },
      { label: "Ch 3", file: "c3.typ", line: 58, broken: true },
      { label: "Ch 4", file: "c4.typ", line: 1, broken: false },
    ]);
    expect(c.map((x) => `${x.label}:${x.line}`)).toEqual(["Ch 2:3", "Ch 3:58"]);
  });
});

describe("08A inspector", () => {
  it("splits USED IN labels into section number + title", () => {
    expect(splitUsage({ label: "2.3 Retrieval-augmented models" })).toEqual({ number: "2.3", title: "Retrieval-augmented models" });
    expect(splitUsage({ label: "3 Retrieval Strategies — intro" })).toEqual({ number: "3", title: "Retrieval Strategies — intro" });
    expect(splitUsage({ label: "notes.typ" })).toEqual({ number: "", title: "notes.typ" });
  });

  it("IEEE label column (hanging indent) keeps italic runs", () => {
    const p = splitLabel([
      { text: "[14] P. Abernathy et al., “RAG,” in ", italic: false, bold: false },
      { text: "Proc. NeurIPS", italic: true, bold: false },
      { text: ", 2020.", italic: false, bold: false },
    ]);
    expect(p.label).toBe("[14]");
    expect(p.runs.map((r) => r.text).join("")).toBe("P. Abernathy et al., “RAG,” in Proc. NeurIPS, 2020.");
    expect(p.runs[1]!.italic).toBe(true);
    expect(splitLabel([{ text: "Abernathy, D. (2020).", italic: false, bold: false }]).label).toBeNull();
  });

  it("colors BibTeX: entry type, key, numbers", () => {
    const t = bibTokens("@inproceedings{abernathy2020selecting,\n  year = {2020},\n  pages = {4452--4467}\n}");
    expect(t.find((x) => x.kind === "type")!.text).toBe("@inproceedings");
    expect(t.find((x) => x.kind === "key")!.text).toBe("abernathy2020selecting");
    expect(t.filter((x) => x.kind === "number").map((x) => x.text)).toEqual(["2020"]);
    expect(t.map((x) => x.text).join("")).toContain("pages = {4452--4467}");
  });
});

describe("08B Edit Entry", () => {
  it("lays out fields per entry type", () => {
    expect(fieldLayout("inproceedings", [])).toEqual([["title"], ["author"], ["year", "booktitle"], ["pages", "doi"], ["url"]]);
    expect(fieldLayout("article", ["volume"])[2]).toEqual(["year", "journal"]);
  });

  it("authors round-trip and validation", () => {
    expect(splitAuthors("Cresswell, Ulla and Laurent, Yusuf")).toEqual(["Cresswell, Ulla", "Laurent, Yusuf"]);
    expect(joinAuthors(["A, B", " C, D "])).toBe("A, B and C, D");
    expect(validateEntry("ok2020", { title: "T", year: "2020", doi: "10.1000/xyz" })).toBeNull();
    expect(validateEntry("bad key", { title: "T" })?.field).toBe("citekey");
    expect(validateEntry("k", { title: " " })?.field).toBe("title");
    expect(validateEntry("k", { title: "T", year: "20" })?.field).toBe("year");
    expect(validateEntry("k", { title: "T", doi: "nope" })?.field).toBe("doi");
  });
});

describe("settings panes", () => {
  it("cite key example and cache size", () => {
    expect(citekeyExample("{author}{year}{shorttitle}")).toBe("abernathy2020selecting");
    expect(citekeyExample("{author}_{year}")).toBe("abernathy_2020");
    expect(formatBytes(312 * 1024 * 1024)).toBe("312 MB");
    expect(formatBytes(1.5 * 1024 * 1024 * 1024)).toBe("1.5 GB");
  });
});

describe("citations filter & sort menu ↔ header sort (05a review)", () => {
  it("ticks no Sort by row for a header sort the menu doesn't offer", async () => {
    const { citationSortChoice } = await import("../model");
    expect(citationSortChoice(null)).toBe("used");
    expect(citationSortChoice({ col: "year", dir: "desc" })).toBe("year");
    expect(citationSortChoice({ col: "status", dir: "desc" })).toBeNull();
    expect(citationSortChoice({ col: "reference", dir: "asc" })).toBeNull();
  });
});
