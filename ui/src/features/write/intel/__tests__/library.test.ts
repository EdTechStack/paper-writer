import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { BibEntryDto, CiteCandidate, HighlightDto } from "~/ipc/client";
import type { CompletionRequest } from "../../seams";
import { citeKeyAt } from "../citeKey";
import {
  candidateMeta,
  createLibraryProvider,
  LIBRARY_GROUP,
  libraryResponse,
  libraryRow,
} from "../completion/libraryProvider";
import { createRefsProvider } from "../completion/refsProvider";
import { resolveCompletion } from "../completion/registry";
import { applyAlternative } from "../completion/extension";

const cand = (citekey: string, title: string, authors: string[], extra: Partial<CiteCandidate> = {}): CiteCandidate => ({
  citekey,
  title,
  authors_short: authors.length > 2 ? `${authors[0]} et al.` : authors.join(" and "),
  authors,
  venue: null,
  year: null,
  highlight_count: 0,
  has_pdf: true,
  reading: "unread",
  ...extra,
});

const LIB: CiteCandidate[] = [
  cand("corrigan2024segmentlevel", "Segment-Level Checking for Grounded Answer Generation", ["Corrigan", "Vogel", "Costa"], {
    venue: "ICLR",
    year: 2024,
    highlight_count: 12,
    reading: "done",
  }),
  cand("elmsley2024grounded", "Grounded Assistants with Honest Failure Modes", ["Corrigan", "Duarte", "Vogel"], {
    venue: "arXiv",
    year: 2024,
  }),
  cand("abernathy2020selecting", "Selecting Evidence before Writing Grounded Answers", ["Abernathy", "Ferraro", "Hargrove"], {
    venue: "NeurIPS",
    year: 2020,
    highlight_count: 3,
  }),
  cand("ballard2020twotower", "Two-Tower Models for Open-Domain Passage Search", ["Ballard", "Rothwell", "Underhill"]),
];

const CTX = {
  syntax: "typst" as const,
  bib_package: null,
  csquotes: false,
  style: "apa",
  page_wording: "labelled" as const,
  language: "en",
};
const context = async () => CTX;
const req = (lineBefore: string, extra: Partial<CompletionRequest> = {}): CompletionRequest => ({
  projectId: "p",
  path: "chapters/03-retrieval.typ",
  offset: lineBefore.length,
  lineBefore,
  explicit: false,
  signal: new AbortController().signal,
  ...extra,
});

describe("library @ provider (03I)", () => {
  it("rows: title, meta with highlights or Unread, key, highlighted thumb", () => {
    expect(candidateMeta(LIB[0]!)).toBe("Corrigan et al. · ICLR 2024 · 12 highlights");
    expect(candidateMeta(LIB[1]!)).toBe("Corrigan et al. · arXiv 2024 · Unread");
    const row = libraryRow(LIB[0]!);
    expect(row).toMatchObject({
      subtitle: "@corrigan2024segmentlevel",
      apply: "@corrigan2024segmentlevel",
      thumb: { kind: "paper", highlighted: true },
      group: LIBRARY_GROUP,
      alternatives: { alt: "@corrigan2024segmentlevel[p. ${}]" },
    });
    expect(libraryRow(LIB[1]!).thumb).toEqual({ kind: "paper", highlighted: false });
  });

  it("builds the page alternative from the context (bare / German)", () => {
    const bare = libraryRow(LIB[0]!, { ...CTX, style: "chicago-author-date", page_wording: "bare" });
    expect(bare.alternatives?.alt).toBe("@corrigan2024segmentlevel[${}]");
    const de = libraryRow(LIB[0]!, { ...CTX, language: "de" });
    expect(de.alternatives?.alt).toBe("@corrigan2024segmentlevel[S. ${}]");
  });

  it("@cor → the two Corrigan papers, footer total = library size", () => {
    const r = libraryResponse({ offset: 4 }, "cor", LIB)!;
    expect(r.rows.map((x) => x.apply)).toEqual(["@corrigan2024segmentlevel", "@elmsley2024grounded"]);
    expect(r.groups).toEqual([{ label: LIBRARY_GROUP, total: 4 }]);
    expect(r.from).toBe(0);
  });

  it("matches titles and later authors as secondary", () => {
    expect(libraryResponse({ offset: 0 }, "tower", LIB)!.rows[0]!.apply).toBe("@ballard2020twotower");
    expect(libraryResponse({ offset: 0 }, "ferraro", LIB)!.rows[0]!.apply).toBe("@abernathy2020selecting");
  });

  it("is above References and a key in both shows once (in the library group)", async () => {
    const lib = createLibraryProvider({ candidates: async () => LIB, context });
    const bib: BibEntryDto[] = [
      { key: "corrigan2024segmentlevel", authors: ["Corrigan"], year: "2024", title: "Tessera", venue: null, entry_type: "inproceedings", file: "refs.bib" },
      { key: "hollister2023tutorial", authors: ["Corrigan", "Hollister"], year: "2023", title: "Retrieval-based LMs", venue: null, entry_type: "misc", file: "refs.bib" },
    ];
    const refs = createRefsProvider({ bibEntries: async () => bib, documentInfo: async () => null, compileRev: () => 1 });
    const r = (await resolveCompletion([refs, lib], req("Tessera @cor")))!;
    expect(r.groups!.map((g) => g.label)).toEqual([LIBRARY_GROUP, "References"]);
    expect(r.rows.map((x) => x.apply)).toEqual(["@corrigan2024segmentlevel", "@elmsley2024grounded", "@hollister2023tutorial"]);
  });

  it("labels and the autocomplete setting", async () => {
    let on = false;
    const lib = createLibraryProvider({ candidates: async () => LIB, autocomplete: () => on, context });
    expect(await lib.complete(req("@cor"))).toBeNull();
    expect(await lib.complete(req("@cor", { explicit: true }))).not.toBeNull();
    on = true;
    expect(await lib.complete(req("see @ch:ret"))).toBeNull();
    expect(await lib.complete(req("mail@cor"))).toBeNull();
  });

  async function medianMs(size: number): Promise<number> {
    const big: CiteCandidate[] = Array.from({ length: size - LIB.length }, (_, i) =>
      cand(`author${i}20${i % 25}topic${i % 97}`, `A study of retrieval topic ${i} for language models`, [`Author${i}`, "Smith", "Lee"]),
    );
    big.push(...LIB);
    const lib = createLibraryProvider({ candidates: async () => big, autocomplete: () => true, context });
    lib.prefetch("p");
    await new Promise((r) => setTimeout(r, 0));
    const samples: number[] = [];
    for (let i = 0; i < 7; i++) {
      const t = performance.now();
      const r = await lib.complete(req("@cor"));
      samples.push(performance.now() - t);
      expect(r!.rows[0]!.apply).toBe("@corrigan2024segmentlevel");
    }
    samples.sort((a, b) => a - b);
    const m = samples[3]!;
    console.info(`[perf] library @asa over ${size} candidates: median ${m.toFixed(2)} ms`);
    return m;
  }

  it("falls back to a plain citation when the context command fails", async () => {
    const lib = createLibraryProvider({ candidates: async () => LIB, context: async () => null, autocomplete: () => true });
    const r = await lib.complete(req("@cor"));
    expect(r?.rows[0]?.apply).toBe("@corrigan2024segmentlevel");
    expect(r?.rows[0]?.alternatives?.alt).toBe("@corrigan2024segmentlevel[p. ${}]");
  });

  it("answers @asa within 30 ms on the reference library (128 papers)", async () => {
    expect(await medianMs(128)).toBeLessThan(30);
  });

  it("stays usable on a 10k-paper library (reported; jsdom under parallel load)", async () => {
    expect(await medianMs(10_000)).toBeLessThan(250);
  });
});

describe("⌥↩ with page", () => {
  it("applies @key[p. ] with the cursor inside the brackets", async () => {
    const { completionExtension } = await import("../completion/extension");
    const { startCompletion, completionStatus } = await import("@codemirror/autocomplete");
    const lib = createLibraryProvider({ candidates: async () => LIB, autocomplete: () => true, context });
    const ctx = { projectId: "p", path: () => "ch.typ", view: () => undefined, rev: () => 0 };
    const view = new EditorView({
      state: EditorState.create({ doc: "x @cor", selection: { anchor: 6 }, extensions: [completionExtension(ctx)] }),
      parent: document.body,
    });
    const { registerCompletionProvider } = await import("../../seams");
    const off = registerCompletionProvider(lib);
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++) await new Promise((r) => setTimeout(r, 10));
    expect(completionStatus(view.state)).toBe("active");
    expect(applyAlternative(view, "alt")).toBe(true);
    expect(view.state.doc.toString()).toBe("x @corrigan2024segmentlevel[p. ]");
    expect(view.state.selection.main.head).toBe("x @corrigan2024segmentlevel[p. ".length);
    off();
    view.destroy();
  });
});

describe("insertQuote with a context captured by the picker", () => {
  it("replaces the typed query synchronously, even if the buffer moved on", async () => {
    const { insertQuote } = await import("../library");
    const { EditorView } = await import("@codemirror/view");
    const { EditorState } = await import("@codemirror/state");
    const view = new EditorView({ state: EditorState.create({ doc: "x @cor" }) });
    const context = { ...CTX, style: "chicago-author-date", page_wording: "bare" as const };
    const highlight = {
      id: "h1",
      citekey: "corrigan2024segmentlevel",
      page: 1,
      color: "yellow",
      kind: "text",
      text: "the whole output",
      rects: [],
      section: null,
      note: null,
      note_cites: [],
      used_in: [],
      created: "2026-11-10T10:00:00Z",
      edited: null,
      not_found: false,
    } as HighlightDto;
    insertQuote(
      { view, projectId: "p", context, citekey: "corrigan2024segmentlevel", from: 2, to: 6 },
      highlight,
    );
    expect(view.state.doc.toString()).toBe('x #quote[the whole output] @corrigan2024segmentlevel[2]');
    view.destroy();
  });

  it("uses printed pages already loaded by the picker, synchronously, and no page on an empty label", async () => {
    const { insertQuote } = await import("../library");
    const { EditorView } = await import("@codemirror/view");
    const { EditorState } = await import("@codemirror/state");
    const context = { ...CTX, style: "chicago-author-date", page_wording: "bare" as const };
    const highlight = (page: number) =>
      ({
        id: "h1",
        citekey: "corrigan2024segmentlevel",
        page,
        color: "yellow",
        kind: "text",
        text: "the whole output",
        rects: [],
        section: null,
        note: null,
        note_cites: [],
        used_in: [],
        created: "2026-11-10T10:00:00Z",
        edited: null,
        not_found: false,
      }) as HighlightDto;
    const labels = ["", "", "10", "11"];

    const view = new EditorView({ state: EditorState.create({ doc: "x @cor" }) });
    insertQuote(
      { view, projectId: "p", context, labels, citekey: "corrigan2024segmentlevel", from: 2, to: 6 },
      highlight(3),
    );
    expect(view.state.doc.toString()).toBe('x #quote[the whole output] @corrigan2024segmentlevel[11]');
    view.destroy();

    const cover = new EditorView({ state: EditorState.create({ doc: "x @cor" }) });
    insertQuote(
      { view: cover, projectId: "p", context, labels, citekey: "corrigan2024segmentlevel", from: 2, to: 6 },
      highlight(0),
    );
    expect(cover.state.doc.toString()).toBe('x #quote[the whole output] @corrigan2024segmentlevel');
    cover.destroy();
  });
});

describe("@key hover target", () => {
  it("finds cite keys, not labels or emails", () => {
    const line = "see @abernathy2020selecting, mail@x.org and @ch:intro.";
    expect(citeKeyAt(line, 100, 100 + 6)).toEqual({ key: "abernathy2020selecting", from: 104, to: 104 + "@abernathy2020selecting".length });
    expect(citeKeyAt(line, 0, line.indexOf("x.org"))).toBeNull();
    expect(citeKeyAt(line, 0, line.indexOf("ch:intro"))).toBeNull();
  });
});
