import type { HighlightDto } from "~/ipc/client";
import { findCount } from "../FindBar";
import { addedLabel, ago, highlightMeta, pageOf, quoted, readFor, sectionAt, usedInLabel } from "../format";
import { filterHighlights, groupDetail, groupHighlights, highlightCounts } from "../highlightsModel";
import { layoutMargin } from "../marginLayout";
import { citesNear, searchPapers } from "../PaperPane";
import { parsePageInput } from "../Pager";
import { authorYear, shortTitle } from "../ReaderView";
import { contextOf, pageText, wordsOf } from "../textLayer";

const NOW = new Date("2026-11-14T15:00:00");

function hl(p: Partial<HighlightDto> & { id: string }): HighlightDto {
  return {
    citekey: "abernathy2020selecting",
    page: 0,
    color: "yellow",
    kind: "text",
    text: "text",
    rects: [{ x0: 10, y0: 100, x1: 200, y1: 112 }],
    section: null,
    note: null,
    note_cites: [],
    used_in: [],
    created: "2026-11-10T10:00:00Z",
    edited: null,
    not_found: false,
    ...p,
  };
}

describe("format", () => {
  it("writes relative times like 01D", () => {
    expect(ago("2026-11-14T13:00:00", NOW)).toBe("2h ago");
    expect(ago("2026-11-14T14:50:00", NOW)).toBe("10 min ago");
    expect(ago("2026-11-13T09:00:00", NOW)).toBe("Yesterday");
    expect(ago("2026-11-11T09:00:00", NOW)).toBe("3 days ago");
    expect(ago(null, NOW)).toBe("");
    expect(addedLabel("2026-11-14T08:00:00", NOW)).toBe("added today");
    expect(addedLabel("2026-10-28T08:00:00", NOW)).toBe("added 28 Oct");
  });

  it("prints pages 1-based and reading time", () => {
    expect(pageOf(3, 19)).toBe("page 4 of 19");
    expect(highlightMeta({ page: 3, section: "§2 Methods" })).toBe("p. 4 · §2 Methods");
    expect(readFor(14 * 60)).toBe("read for 14 min");
    expect(readFor(80 * 60)).toBe("read for 1 h 20 min");
    expect(readFor(10)).toBe("");
    expect(quoted("A quote")).toBe("“A quote”");
    expect(quoted("“Already”")).toBe("“Already”");
  });

  it("labels usages and sections", () => {
    const u = { label: "Ch 3 · §3.1", file: "c.typ", line: 1, offset: 0, lost: false };
    expect(usedInLabel([u])).toBe("Used in Ch 3 · §3.1");
    expect(usedInLabel([u, u])).toBe("Used in Ch 3 · §3.1 +1");
    expect(usedInLabel([{ ...u, lost: true }])).toBeNull();
    const sections = [
      { title: "§1 Introduction", level: 1, page: 0, y: 80 },
      { title: "§2 Methods", level: 1, page: 3, y: 90 },
      { title: "§2.1 Models", level: 2, page: 3, y: 300 },
    ];
    expect(sectionAt(sections, 3, 200)).toBe("§2 Methods");
    expect(sectionAt(sections, 3, 400)).toBe("§2.1 Models");
    expect(sectionAt(sections, 2, 10)).toBe("§1 Introduction");
  });

  it("shortens titles and author lines for the toolbar", () => {
    expect(shortTitle("Tessera: Learning to Retrieve")).toBe("Tessera");
    expect(shortTitle("Selecting Evidence before Writing Grounded Answers")).toBe(
      "Selecting Evidence before Writing Grounded Answers",
    );
    const row = { authors_short: "Abernathy, Ferraro", year: 2020 } as never;
    expect(authorYear({ authors: [{ family: "Abernathy" }, { family: "Ferraro" }, { family: "Hargrove" }], row })).toBe("Abernathy et al. 2020");
    expect(authorYear({ authors: [{ family: "Abernathy" }, { family: "Ferraro" }], row })).toBe("Abernathy & Ferraro 2020");
  });
});

describe("highlights model (02B)", () => {
  const list = [
    hl({ id: "a", page: 3, color: "yellow", note: "Retriever = Dune", section: "§2 Methods", rects: [{ x0: 0, y0: 200, x1: 1, y1: 210 }] }),
    hl({ id: "b", page: 1, color: "pink", note: "Motivation", section: "§1 Introduction" }),
    hl({ id: "c", page: 1, color: "yellow", rects: [{ x0: 0, y0: 300, x1: 1, y1: 310 }] }),
    hl({ id: "d", page: 3, color: "green", rects: [{ x0: 0, y0: 100, x1: 1, y1: 110 }], edited: "2026-11-14T10:00:00Z" }),
  ];

  it("groups by page in reading order with the section name", () => {
    const g = groupHighlights(list, "page");
    expect(g.map((x) => x.title)).toEqual(["Page 2", "Page 4"]);
    expect(g[0]!.detail).toBe("Introduction");
    expect(g[1]!.items.map((h) => h.id)).toEqual(["d", "a"]);
    expect(groupDetail("§2.1 Lattice-Token")).toBe("Lattice-Token");
  });

  it("filters by the Show value and sorts by page or newest", () => {
    expect(filterHighlights(list, "yellow").map((h) => h.id)).toEqual(["a", "c"]);
    expect(filterHighlights(list, "notes").map((h) => h.id)).toEqual(["a", "b"]);
    expect(filterHighlights(list, "all").map((h) => h.id)).toEqual(["a", "b", "c", "d"]);
    expect(groupHighlights(list, "date")[0]!.items[0]!.id).toBe("d");
    expect(highlightCounts(list)).toEqual({ all: 4, by: { yellow: 2, green: 1, blue: 0, pink: 1 }, notes: 2 });
  });
});

describe("margin layout", () => {
  it("keeps cards at their highlight and pushes overlaps down with 12 px", () => {
    const pos = layoutMargin([
      { id: "a", y: 100, height: 60 },
      { id: "b", y: 120, height: 40 },
      { id: "c", y: 400, height: 40 },
    ]);
    expect(pos.get("a")).toBe(100);
    expect(pos.get("b")).toBe(172);
    expect(pos.get("c")).toBe(400);
  });

  it("pins the focused card and moves the ones above up", () => {
    const pos = layoutMargin(
      [
        { id: "a", y: 100, height: 60 },
        { id: "b", y: 120, height: 40 },
      ],
      "b",
    );
    expect(pos.get("b")).toBe(120);
    expect(pos.get("a")).toBe(120 - 12 - 60);
  });

  it("falls back to top-down when there is no room above", () => {
    const pos = layoutMargin(
      [
        { id: "a", y: 10, height: 60 },
        { id: "b", y: 20, height: 40 },
      ],
      "b",
      12,
      0,
    );
    expect(pos.get("a")).toBe(10);
    expect(pos.get("b")).toBe(82);
  });
});

describe("text layer", () => {
  const layer = {
    page: 0,
    w: 612,
    h: 792,
    lines: [
      { y0: 100, y1: 112, words: [{ x0: 64, x1: 90, text: "We" }, { x0: 94, x1: 140, text: "explore" }] },
      { y0: 114, y1: 126, words: [{ x0: 64, x1: 100, text: "RAG" }, { x0: null, x1: null, text: "" }] },
    ],
  };
  it("resolves words and page text", () => {
    expect(wordsOf(layer)).toHaveLength(3);
    expect(wordsOf(layer)[1]).toEqual({ text: "explore", x: 94, y: 100, w: 46, h: 12, line: 0 });
    expect(pageText(layer)).toBe("We explore RAG");
  });
  it("finds anchoring context", () => {
    expect(contextOf("one two three four", "three", 4)).toEqual({ prefix: "two ", suffix: " fou" });
    expect(contextOf("abc", "zzz")).toEqual({ prefix: "", suffix: "" });
  });
});

describe("pane + pager + find", () => {
  it("finds the cite nearest the cursor, skipping label refs", () => {
    const text = "see @abernathy2020selecting and @tab:granularity, also @corrigan2024segmentlevel.";
    expect(citesNear(text, 0)[0]).toBe("abernathy2020selecting");
    expect(citesNear(text, text.length)[0]).toBe("corrigan2024segmentlevel");
    expect(citesNear(text, 10)).not.toContain("tab:granularity");
    expect(citesNear("mail a@b.de", 5)).toEqual([]);
  });

  it("searches library papers by key, title and authors (prefix first)", () => {
    const c = (citekey: string, title: string, authors: string[]) =>
      ({ citekey, title, authors, authors_short: `${authors[0]} et al.`, venue: null, year: 2020, highlight_count: 0, has_pdf: true, reading: "unread" }) as const;
    const cands = [
      c("bellweather2020hidden", "Hidden Index Lookup during Language Model Pre-Training", ["Bellweather"]),
      c("abernathy2020selecting", "Selecting Evidence before Writing Grounded Answers", ["Abernathy", "Ferraro"]),
      c("ballard2020twotower", "Two-Tower Models for Open-Domain Passage Search", ["Ballard"]),
    ];
    expect(searchPapers(cands, "selecting").map((x) => x.citekey)).toEqual(["abernathy2020selecting"]);
    expect(searchPapers(cands, "ferraro selecting").map((x) => x.citekey)).toEqual(["abernathy2020selecting"]);
    expect(searchPapers(cands, "  ")).toEqual([]);
  });

  it("parses go-to-page input", () => {
    expect(parsePageInput("4", 19)).toBe(3);
    expect(parsePageInput("99", 19)).toBe(18);
    expect(parsePageInput("0", 19)).toBe(0);
    expect(parsePageInput("x", 19)).toBeNull();
  });

  it("counts find matches", () => {
    expect(findCount("", 0, 0, false)).toBe("");
    expect(findCount("rag", 0, 0, true)).toBe("Searching…");
    expect(findCount("rag", 0, 0, false)).toBe("No matches");
    expect(findCount("rag", 12, 2, false)).toBe("3 of 12");
  });
});
