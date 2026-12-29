import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { NoteDetail } from "~/ipc/client";
import { insertQuote } from "../actions";

const detail = (body: string): NoteDetail => ({
  item: {
    project_id: "p1",
    id: "n1",
    title: "Why letters repeat themselves",
    kind: "general",
    pinned: false,
    bucket: "earlier",
    updated: "2026-12-01T10:00:00Z",
    excerpt: "",
    paper: null,
    anchor: null,
    title_matches: [],
    excerpt_matches: [],
    project_title: null,
  },
  path: "notes/n1.md",
  body,
  tags: [],
  created: "2026-12-01T10:00:00Z",
  links: [],
  backlinks: [],
  highlight: null,
});

afterEach(() => clearMocks());

describe("Insert quote from a pasted note quote (Issue 11 §4)", () => {
  it("uses the key and page from the quote block and leaves the source line out", async () => {
    const replaced: Array<{ text: string }> = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      outline_get: () => ({
        total_words: 0,
        parts_before: [],
        parts_after: [],
        top_level: 1,
        chapters: [
          { file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 0, done: false, sections: [], missing: false },
        ],
      }),
      citations_context: () => ({
        syntax: "typst",
        bib_package: null,
        csquotes: false,
        style: "apa",
        page_wording: "labelled",
        language: "en",
      }),
      doc_replace_text: (a) => {
        replaced.push({ text: a.text as string });
        return { path: a.path, from: 0, to: 1, line: 1, rev: 1 };
      },
    });
    const body = "Compare with Lewis.\n\n> “A letter from an office is never only a message.”\n>\n> — @khan2018, p. 4\n";
    await insertQuote(detail(body));
    expect(replaced).toHaveLength(1);
    expect(replaced[0]!.text).toBe('#quote[A letter from an office is never only a message.] @khan2018[p. 4]');
    expect(replaced[0]!.text).not.toContain("—");
    expect(replaced[0]!.text).not.toContain("Khan 2018");
  });

  it("cites without a page when the note quote has no page", async () => {
    const replaced: Array<{ text: string }> = [];
    mockCommands({
      library_printed_pages: (a) => {
        throw new Error(`no page lookup expected: ${a.citekey}`);
      },
      cite_candidates: () => [{ citekey: "khan2018" }],
      outline_get: () => ({
        total_words: 0,
        parts_before: [],
        parts_after: [],
        top_level: 1,
        chapters: [
          { file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 0, done: false, sections: [], missing: false },
        ],
      }),
      citations_context: () => ({
        syntax: "typst",
        bib_package: null,
        csquotes: false,
        style: "apa",
        page_wording: "labelled",
        language: "en",
      }),
      doc_replace_text: (a) => {
        replaced.push({ text: a.text as string });
        return { path: a.path, from: 0, to: 1, line: 1, rev: 1 };
      },
    });
    await insertQuote(detail("> “Quote.”\n>\n> — @khan2018\n"));
    expect(replaced).toHaveLength(1);
    expect(replaced[0]!.text).toBe('#quote[Quote.] @khan2018');
    expect(replaced[0]!.text).not.toContain("p.");
  });

  it("keeps both ends of a printed page range", async () => {
    const replaced: Array<{ text: string }> = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["i", "ii", "4455", "4456"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      outline_get: () => ({
        total_words: 0,
        parts_before: [],
        parts_after: [],
        top_level: 1,
        chapters: [
          { file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 0, done: false, sections: [], missing: false },
        ],
      }),
      citations_context: () => ({
        syntax: "typst",
        bib_package: null,
        csquotes: false,
        style: "apa",
        page_wording: "labelled",
        language: "en",
      }),
      doc_replace_text: (a) => {
        replaced.push({ text: a.text as string });
        return { path: a.path, from: 0, to: 1, line: 1, rev: 1 };
      },
    });
    await insertQuote(detail("> “Quote.”\n>\n> — @khan2018, pp. 4455–4456\n"));
    expect(replaced).toHaveLength(1);
    expect(replaced[0]!.text).toBe('#quote[Quote.] @khan2018[pp. 4455–4456]');
  });

  it("never inserts a key that is not in this project's library", async () => {
    let replaced = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: [], source: null }),
      cite_candidates: () => [],
      outline_get: () => ({ total_words: 0, parts_before: [], parts_after: [], top_level: 1, chapters: [] }),
      citations_context: () => {
        throw new Error("should not be called");
      },
      doc_replace_text: () => {
        replaced++;
        return { path: "x", from: 0, to: 0, line: 1, rev: 1 };
      },
    });
    await insertQuote(detail("> “Quote.”\n>\n> — @other2020, p. 2\n"));
    expect(replaced).toBe(0);
  });
});
