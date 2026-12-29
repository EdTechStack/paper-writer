import { describe, expect, it } from "vitest";
import type { NoteListItem } from "~/ipc/client";
import {
  cardAtCursor,
  chapterChip,
  citedLine,
  dayLabel,
  editedLabel,
  findMatches,
  firstQuote,
  noteQuoteSource,
  groupNotes,
  kindChip,
  listTime,
  sortNotes,
  sourceDetail,
  splitMatches,
  usageLabel,
} from "../model";

// Thu 5 Nov 2026, 10:00 local (the demo's frozen "now").
const NOW = new Date(2026, 10, 5, 10, 0);
const at = (d: number, h = 9, m = 0, mo = 10) => new Date(2026, mo, d, h, m).toISOString();

function item(p: Partial<NoteListItem>): NoteListItem {
  return {
    project_id: "p",
    id: p.id ?? "n",
    title: "T",
    kind: "general",
    pinned: false,
    bucket: "earlier",
    updated: at(1),
    excerpt: "",
    paper: null,
    anchor: null,
    title_matches: [],
    excerpt_matches: [],
    project_title: null,
    ...p,
  };
}

describe("notes list times (07A)", () => {
  it("uses minutes/hours today, weekdays this week, days within a week, else dates", () => {
    expect(listTime(new Date(2026, 10, 5, 9, 59, 30).toISOString(), NOW)).toBe("now");
    expect(listTime(at(5, 9, 30), NOW)).toBe("30m");
    expect(listTime(at(5, 8, 0), NOW)).toBe("2h");
    expect(listTime(at(3, 9), NOW)).toBe("Tue");
    expect(listTime(at(2, 9), NOW)).toBe("Mon");
    expect(listTime(at(31, 9, 0, 9), NOW)).toBe("5d");
    expect(listTime(at(28, 9, 0, 9), NOW)).toBe("Oct 28");
    expect(listTime(new Date(2025, 11, 1).toISOString(), NOW)).toBe("Dec 1, 2025");
  });

  it("03D day labels and edited labels", () => {
    expect(dayLabel(at(2), NOW)).toBe("Mon");
    expect(dayLabel(at(31, 9, 0, 9), NOW)).toBe("31 Oct");
    expect(editedLabel(at(5, 8), NOW)).toBe("edited 2h ago");
    expect(editedLabel(at(3, 9), NOW)).toBe("edited 2 days ago");
    expect(editedLabel(at(5, 9, 58), NOW)).toBe("edited 2 min ago");
  });
});

describe("grouping and chips", () => {
  it("groups by bucket in order, one result group while searching", () => {
    const items = [
      item({ id: "a", bucket: "pinned" }),
      item({ id: "b", bucket: "earlier" }),
      item({ id: "c", bucket: "this-week" }),
    ];
    expect(groupNotes(items, false).map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
      ["Pinned", ["a"]],
      ["This week", ["c"]],
      ["Earlier", ["b"]],
    ]);
    expect(groupNotes(items, true).map((g) => g.label)).toEqual(["3 notes"]);
    expect(groupNotes(items.slice(0, 1), true)[0]!.label).toBe("1 note");
  });

  it("shows kind chips only for notes without a paper", () => {
    expect(kindChip({ kind: "supervisor", paper: null })).toBe("Supervisor");
    expect(kindChip({ kind: "idea", paper: null })).toBe("Idea");
    expect(kindChip({ kind: "general", paper: null })).toBeNull();
    expect(kindChip({ kind: "idea", paper: { citekey: "k", title: "", short: "", page: null } })).toBeNull();
  });

  it("labels sources and anchors", () => {
    expect(sourceDetail({ citekey: "abernathy2020selecting", title: "RAG", short: "Abernathy et al. 2020", page: 3 })).toBe(
      "Abernathy et al. 2020, p. 4",
    );
    const u = { label: "Ch 3 · §3.1", file: "chapters/03.typ", line: 42, offset: 10, lost: false };
    expect(usageLabel(u)).toBe("Ch 3 · §3.1, line 42");
    expect(chapterChip(u)).toBe("Ch 3");
    expect(chapterChip({ ...u, lost: true })).toBeNull();
  });
});

describe("matches (07B)", () => {
  it("splits text at UTF-16 ranges", () => {
    expect(splitMatches("…Granularity decides", [[1, 12]])).toEqual([
      { text: "…", match: false },
      { text: "Granularity", match: true },
      { text: " decides", match: false },
    ]);
    expect(splitMatches("abc", [])).toEqual([{ text: "abc", match: false }]);
  });

  it("finds every word case-insensitively, merged", () => {
    const body = "Granularity decides when.\n- [x] Add Table 3.1 comparing granularity";
    expect(findMatches(body, "granularity")).toEqual([
      [0, 11],
      [body.length - 11, body.length],
    ]);
    expect(findMatches("token tokens", "token tok")).toEqual([
      [0, 5],
      [6, 11],
    ]);
    expect(findMatches("x", "  ")).toEqual([]);
  });
});

describe("07A filter & sort", () => {
  const a = item({ id: "01A", title: "Banana" });
  const b = item({
    id: "01B",
    title: "Apple",
    paper: { citekey: "zeta", title: "Zeta", short: "Zeta 2020", page: null },
  });
  const c = item({ id: "01C", title: "Cherry" });

  it("sorts recently created by ULID id, title A–Z, and paper title with no-paper last", () => {
    expect(sortNotes([a, c, b], "created").map((n) => n.id)).toEqual(["01C", "01B", "01A"]);
    expect(sortNotes([a, c, b], "title").map((n) => n.title)).toEqual(["Apple", "Banana", "Cherry"]);
    expect(sortNotes([a, c, b], "paper").map((n) => n.id)).toEqual(["01B", "01A", "01C"]);
    expect(sortNotes([a, c, b], "recent").map((n) => n.id)).toEqual(["01A", "01C", "01B"]);
  });
});

describe("03B helpers", () => {
  const chapter = "chapters/03-retrieval.typ";
  const lewis = item({
    id: "lewis",
    paper: { citekey: "abernathy2020selecting", title: "RAG", short: "Abernathy et al. 2020", page: 3 },
    anchor: { label: "Ch 3 · §3.1", file: chapter, line: 24, offset: 900, lost: false },
  });
  const selfrag = item({
    id: "self",
    paper: { citekey: "corrigan2024segmentlevel", title: "Tessera", short: "Corrigan et al. 2024", page: 2 },
  });

  it("selects the card anchored on the cursor line, else a paper cited there", () => {
    expect(
      cardAtCursor([selfrag, lewis], chapter, 24, "the whole output @abernathy2020selecting, Tessera @asa")?.id,
    ).toBe("lewis");
    expect(cardAtCursor([selfrag, lewis], chapter, 30, "critique @corrigan2024segmentlevel.")?.id).toBe("self");
    expect(cardAtCursor([selfrag, lewis], chapter, 31, "no cites")).toBeNull();
  });

  it("finds the first citation line and the first quote", () => {
    expect(citedLine("a\nb @bellweather2020hidden.\nc", "bellweather2020hidden")).toBe(2);
    expect(citedLine("@bellweather2020hiddenx", "bellweather2020hidden")).toBeNull();
    expect(firstQuote("Intro\n\n> “The Lattice-Sequence model\n> uses one document.”\n\nAfter")).toBe(
      "The Lattice-Sequence model uses one document.",
    );
    expect(firstQuote("no quote")).toBeNull();
  });

  it("keeps a pasted quote's key and page out of the quoted text", () => {
    const body = "Intro\n\n> “A letter from an office is never only a message.”\n>\n> — @khan2018, p. 4\n\nAfter";
    expect(firstQuote(body)).toBe("A letter from an office is never only a message.");
    expect(noteQuoteSource(body)).toEqual({ citekey: "khan2018", page: "p. 4" });
    expect(noteQuoteSource("Intro\n\n> plain quote")).toBeNull();
    expect(firstQuote("> — @khan2018, p. 4")).toBeNull();
  });
});
