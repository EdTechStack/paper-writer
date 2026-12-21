import { describe, expect, it } from "vitest";
import type { ImportScan, PaperRow } from "~/ipc/client";
import {
  addedLabel,
  arrowSelect,
  bibTokens,
  classifyPaste,
  clickSelect,
  dedupeAcrossProjects,
  EMPTY_SELECTION,
  headerCheck,
  librarySubtitle,
  mergePending,
  nextCollectionColor,
  pagesLabel,
  pendingAction,
  pendingStatus,
  pruneSelection,
  readFill,
  readLabel,
  segments,
  selectAll,
  splitScheme,
  uniqueName,
  visiblePending,
  zoteroSelection,
} from "../model";

const order = ["a", "b", "c", "d", "e"];

describe("labels", () => {
  it("read column", () => {
    expect(readLabel("done", 100)).toBe("Done");
    expect(readLabel("unread", 0)).toBe("Unread");
    expect(readLabel("in_progress", 72)).toBe("72%");
    expect(readFill("done", 40)).toBe(100);
    expect(readFill("in_progress", 140)).toBe(100);
  });
  it("subtitle", () => {
    expect(librarySubtitle(128, 1412)).toBe("128 papers · 1,412 highlights");
    expect(librarySubtitle(128, 1412, 12)).toBe("128 papers · 12 PDFs not on this Mac");
    expect(librarySubtitle(3, 0, 1)).toBe("3 papers · 1 PDF not on this Mac");
    expect(librarySubtitle(0, 0)).toBe("No papers yet");
  });
  it("added", () => {
    const now = new Date(2026, 10, 16, 12);
    expect(addedLabel(new Date(2026, 10, 16, 11, 58).toISOString(), now)).toBe("added just now");
    expect(addedLabel(new Date(2026, 10, 16, 8).toISOString(), now)).toBe("added today");
    expect(addedLabel(new Date(2026, 9, 3, 8).toISOString(), now)).toBe("added 3 Oct");
    expect(addedLabel(new Date(2025, 9, 3, 8).toISOString(), now)).toBe("added 3 Oct 2025");
  });
});

describe("segments", () => {
  it("splits by ranges, merges overlaps, clamps", () => {
    expect(segments("Retrieval-Augmented", [[0, 9]])).toEqual([
      { text: "Retrieval", hit: true },
      { text: "-Augmented", hit: false },
    ]);
    expect(segments("abcdef", [[4, 99], [1, 2], [1, 3]]).map((s) => `${s.hit ? "[" : ""}${s.text}`)).toEqual(["a", "[bc", "d", "[ef"]);
    expect(segments("x", null)).toEqual([{ text: "x", hit: false }]);
  });
});

describe("selection", () => {
  it("click, ⌘-click, ⇧-click", () => {
    let s = clickSelect(EMPTY_SELECTION, "b", order);
    expect([...s.keys]).toEqual(["b"]);
    s = clickSelect(s, "d", order, { shift: true });
    expect([...s.keys]).toEqual(["b", "c", "d"]);
    s = clickSelect(s, "c", order, { meta: true });
    expect([...s.keys].sort()).toEqual(["b", "d"]);
    s = clickSelect(s, "e", order, { toggle: true });
    expect(s.keys.has("e")).toBe(true);
  });
  it("arrows extend from the anchor and clamp", () => {
    let s = arrowSelect(EMPTY_SELECTION, order, 1, false);
    expect(s.focus).toBe("a");
    s = arrowSelect(s, order, 1, true);
    s = arrowSelect(s, order, 1, true);
    expect([...s.keys]).toEqual(["a", "b", "c"]);
    s = arrowSelect(s, order, -1, false);
    expect([...s.keys]).toEqual(["b"]);
    s = arrowSelect(arrowSelect(s, order, -1, false), order, -1, false);
    expect(s.focus).toBe("a");
  });
  it("select all, prune, header state", () => {
    const all = selectAll(order, EMPTY_SELECTION);
    expect(headerCheck(all, 5)).toBe("all");
    const pruned = pruneSelection(all, ["a", "c"]);
    expect([...pruned.keys]).toEqual(["a", "c"]);
    expect(headerCheck(pruned, 5)).toBe("some");
    expect(headerCheck(EMPTY_SELECTION, 5)).toBe("none");
  });
});

const row = (project_id: string, citekey: string, project_title: string) => ({ project_id, citekey, project_title }) as PaperRow;

describe("All Papers", () => {
  it("shows a paper once with +N projects", () => {
    const out = dedupeAcrossProjects([row("p1", "lewis", "Master’s Thesis"), row("p2", "x", "Seminar"), row("p2", "lewis", "Seminar")]);
    expect(out.map((r) => r.citekey)).toEqual(["lewis", "x"]);
    expect(out[0]!.other_projects).toEqual(["p2"]);
  });
});

describe("import helpers", () => {
  it("classifies pastes", () => {
    expect(classifyPaste("https://arxiv.org/abs/9912.11370")).toBe("arxiv");
    expect(classifyPaste("9912.11370v2")).toBe("arxiv");
    expect(classifyPaste("https://doi.org/10.5555/2020.1857")).toBe("doi");
    expect(classifyPaste("@article{a, title={x}}")).toBe("bibtex");
    expect(classifyPaste("hello world")).toBeNull();
  });
  it("splits the URL scheme", () => {
    expect(splitScheme("https://arxiv.org/abs/1")).toEqual({ scheme: "https://", rest: "arxiv.org/abs/1" });
    expect(splitScheme("10.1/x")).toEqual({ scheme: "", rest: "10.1/x" });
  });
  it("merges pending deltas and hides finished rows", () => {
    const p = (id: string, state: "fetching" | "done") => ({ id, batch_id: "b", label: id, state, message: null, citekey: null });
    const list = mergePending([p("1", "fetching"), p("2", "fetching")], [p("2", "done"), p("3", "fetching")]);
    expect(list.map((x) => x.state)).toEqual(["fetching", "done", "fetching"]);
    expect(visiblePending(list).map((x) => x.id)).toEqual(["1", "3"]);
  });
  it("counts the Zotero selection as the union of item indices", () => {
    const scan = {
      items: 10,
      pdfs: 8,
      collections: [
        { id: "a", name: "A", count: 4, items: [1, 2, 3, 4] },
        { id: "b", name: "B", count: 3, items: [3, 4, 5] },
        { id: "c", name: "C", count: 5, items: [6, 7, 8, 9, 10] },
      ],
    } as unknown as ImportScan;
    expect(zoteroSelection(scan, new Set(["a", "b"]))).toEqual({ items: 5, pdfs: 4 });
    expect(zoteroSelection(scan, new Set(["a", "b", "c"]))).toEqual({ items: 10, pdfs: 8 });
    expect(zoteroSelection(scan, new Set())).toEqual({ items: 0, pdfs: 0 });
  });
});

describe("bibtex + collections", () => {
  it("tokenizes the BibTeX head and closing brace", () => {
    const t = bibTokens("@inproceedings{dunsmore2023external,\n  year = {2023}\n}");
    expect(t.find((x) => x.kind === "key")?.text).toBe("dunsmore2023external");
    expect(t.at(-1)).toEqual({ text: "}", kind: "punct" });
  });
  it("picks unused colors and unique names", () => {
    expect(nextCollectionColor(["#2F6BEB", null])).toBe("#7FA3F2");
    expect(uniqueName("Retrieval", ["retrieval", "Retrieval 2"])).toBe("Retrieval 3");
  });
});

describe("01S adding-paper row states", () => {
  const row = (state: "fetching" | "failed" | "offline" | "duplicate", message: string | null = null) =>
    ({ id: "x", batch_id: "b", label: "10.1/x", state, message, citekey: state === "duplicate" ? "brattle2024input" : null }) as never;

  it("maps states to the design copy and the inline action", () => {
    expect(pendingStatus(row("fetching"))).toBe("Fetching metadata…");
    expect(pendingAction(row("fetching"))).toBeNull();
    expect(pendingStatus(row("failed", "network"))).toBe("Couldn’t reach Crossref");
    expect(pendingAction(row("failed", "network"))).toBe("retry");
    expect(pendingStatus(row("failed", "No match"))).toBe("No match");
    expect(pendingAction(row("failed", "No match"))).toBe("details");
    expect(pendingStatus(row("offline"))).toBe("Offline · will retry");
    expect(pendingAction(row("offline"))).toBeNull();
    expect(pendingStatus(row("duplicate"))).toBe("Already in Library");
    expect(pendingAction(row("duplicate"))).toBe("show");
  });

  it("keeps duplicate rows visible in the list", () => {
    expect(visiblePending([row("duplicate"), row("fetching"), row("done" as never)])).toHaveLength(2);
  });

  it("shows an em dash for a paper without pages (01S inspector)", () => {
    expect(pagesLabel(null, "2026-10-03T13:36:00Z", new Date("2026-11-05T13:36:00Z"))).toBe("—");
    expect(pagesLabel(19, "2026-10-03T13:36:00Z", new Date("2026-11-05T13:36:00Z"))).toBe("19 · added 3 Oct");
  });
});

describe("filter & sort menu ↔ header sort (05a review)", () => {
  it("ticks a Sort by row only when the header sort matches it", async () => {
    const { librarySortChoice, librarySortChoiceLabel } = await import("../model");
    expect(librarySortChoice(null)).toBe("added");
    expect(librarySortChoiceLabel("added")).toBe("recently added");
    expect(librarySortChoice({ col: "year", dir: "asc" })).toBe("oldest");
    expect(librarySortChoice({ col: "title", dir: "asc" })).toBe("title");
    expect(librarySortChoice({ col: "title", dir: "desc" })).toBeNull();
    expect(librarySortChoice({ col: "read", dir: "desc" })).toBeNull();
  });
});
