import { describe, expect, it } from "vitest";
import type { CiteContext } from "~/ipc/client";
import {
  BLOCK_QUOTE_WORDS,
  citationText,
  escapeLatex,
  fallbackCiteContext,
  normalizeQuote,
  pagesFromLabels,
  type CitationPages,
} from "../format";

describe("research format", () => {
  it("normalizes ligatures and hyphenation and escapes markup", () => {
    expect(normalizeQuote("ﬁne-\ngrained  re-\n trieval")).toBe("finegrained retrieval");
    expect(escapeLatex("a_b#c")).toBe("a\\_b\\#c");
    expect(escapeLatex("a\\b^c~d_e%f#g&h{i}$j")).toBe(
      "a\\textbackslash{}b\\textasciicircum{}c\\textasciitilde{}d\\_e\\%f\\#g\\&h\\{i\\}\\$j",
    );
    const context: CiteContext = {
      syntax: "typst",
      bib_package: null,
      csquotes: false,
      style: "apa",
      page_wording: "labelled",
      language: "en",
    };
    expect(citationText({ context, keys: ["k"], pages: { from: "1" }, quote: "uses #set and @key" })).toBe(
      '#quote[uses \\#set and \\@key] @k[p. 1]',
    );
  });

  it("maps a PDF page range to printed labels, and no label to no page", () => {
    const labels = ["i", "ii", "4455", "4456"];
    expect(pagesFromLabels(labels, 2)).toEqual({ from: "4455" });
    expect(pagesFromLabels(labels, 1, 3)).toEqual({ from: "ii", to: "4456" });
    expect(pagesFromLabels(labels, 2, 2)).toEqual({ from: "4455" });
    expect(pagesFromLabels([], 0)).toBeNull();
    expect(pagesFromLabels(labels, 9)).toBeNull();
  });

  it("treats an empty label as no printed page, also across two pages", () => {
    // Cover sheets before printed page 1 (backend sends "").
    const labels = ["", "", "1", "2"];
    expect(pagesFromLabels(labels, 0)).toBeNull();
    expect(pagesFromLabels(labels, 0, 1)).toBeNull();
    expect(pagesFromLabels(labels, 2)).toEqual({ from: "1" });
    // Two-page selection where only one end has a number.
    expect(pagesFromLabels(["", "4"], 0, 1)).toEqual({ from: "4" });
    expect(pagesFromLabels(["4", ""], 0, 1)).toEqual({ from: "4" });
    expect(pagesFromLabels(["", ""], 0, 1)).toBeNull();
    // Non-numeric labels keep working; an empty middle page is no page.
    const custom = ["A-3", "iv", "", "e1005"];
    expect(pagesFromLabels(custom, 2)).toBeNull();
    expect(pagesFromLabels(custom, 0, 1)).toEqual({ from: "A-3", to: "iv" });
    expect(pagesFromLabels(custom, 1, 3)).toEqual({ from: "iv", to: "e1005" });
  });
});

describe("citationText (Issue 11 §1)", () => {
  const ctx = (over: Partial<CiteContext>): CiteContext => ({
    syntax: "typst",
    bib_package: null,
    csquotes: false,
    style: "apa",
    page_wording: "labelled",
    language: "en",
    ...over,
  });
  const typst = (language: string, style = "apa", page_wording: CiteContext["page_wording"] = "labelled") =>
    ctx({ language, style, page_wording });
  const biblatex = (language: string, csquotes = true) =>
    ctx({ syntax: "latex", bib_package: "biblatex", csquotes, style: "apa", page_wording: "bare", language });
  const natbib = (language: string, csquotes = false) =>
    ctx({ syntax: "latex", bib_package: "natbib", csquotes, style: "plainnat", page_wording: "labelled", language });
  const plain = (language: string, csquotes = false) =>
    ctx({ syntax: "latex", bib_package: "none", csquotes, style: "plain", page_wording: "labelled", language });
  const page = { from: "4" };
  const words = (n: number) => Array(n).fill("word").join(" ");

  const cases: Array<[string, CiteContext, CitationPages, string | null, string]> = [
    // Typst labelled (APA).
    ["typst en cite", typst("en"), null, null, "@k"],
    ["typst en cite page", typst("en"), page, null, "@k[p. 4]"],
    ["typst en quote", typst("en"), null, "the whole output", '#quote[the whole output] @k'],
    ["typst en quote page", typst("en"), page, "the whole output", '#quote[the whole output] @k[p. 4]'],
    ["typst de cite", typst("de"), null, null, "@k"],
    ["typst de cite page", typst("de"), page, null, "@k[S. 4]"],
    ["typst de quote page", typst("de"), page, "the whole output", '#quote[the whole output] @k[S. 4]'],
    // Typst bare (Chicago).
    ["typst bare en cite page", typst("en", "chicago-author-date", "bare"), page, null, "@k[4]"],
    ["typst bare en quote page", typst("en", "chicago-author-date", "bare"), page, "text", '#quote[text] @k[4]'],
    ["typst bare de cite page", typst("de", "chicago-author-date", "bare"), page, null, "@k[4]"],
    // biblatex: always a bare page; biblatex adds p. / S. itself.
    ["biblatex en cite", biblatex("en"), null, null, "\\autocite{k}"],
    ["biblatex en cite page", biblatex("en"), page, null, "\\autocite[4]{k}"],
    ["biblatex en quote", biblatex("en"), null, "text", "\\enquote{text}~\\autocite{k}"],
    ["biblatex en quote page", biblatex("en"), page, "text", "\\enquote{text}~\\autocite[4]{k}"],
    ["biblatex de cite page", biblatex("de"), page, null, "\\autocite[4]{k}"],
    ["biblatex de quote page", biblatex("de"), page, "text", "\\enquote{text}~\\autocite[4]{k}"],
    ["biblatex without csquotes", biblatex("en", false), page, "text", "``text''~\\autocite[4]{k}"],
    // natbib: prints what it gets.
    ["natbib en cite", natbib("en"), null, null, "\\citep{k}"],
    ["natbib en cite page", natbib("en"), page, null, "\\citep[p.~4]{k}"],
    ["natbib en quote", natbib("en"), null, "text", "``text''~\\citep{k}"],
    ["natbib en quote page", natbib("en"), page, "text", "``text''~\\citep[p.~4]{k}"],
    ["natbib de cite page", natbib("de"), page, null, "\\citep[S.~4]{k}"],
    ["natbib de quote page", natbib("de"), page, "text", "``text''~\\citep[S.~4]{k}"],
    ["natbib with csquotes", natbib("en", true), page, "text", "\\enquote{text}~\\citep[p.~4]{k}"],
    // Plain BibTeX takes a page too.
    ["plain en cite", plain("en"), null, null, "\\cite{k}"],
    ["plain en cite page", plain("en"), page, null, "\\cite[p.~4]{k}"],
    ["plain en quote", plain("en"), null, "text", "``text''~\\cite{k}"],
    ["plain en quote page", plain("en"), page, "text", "``text''~\\cite[p.~4]{k}"],
    ["plain de cite page", plain("de"), page, null, "\\cite[S.~4]{k}"],
    ["plain de quote page", plain("de"), page, "text", "``text''~\\cite[S.~4]{k}"],
  ];

  it.each(cases)("%s", (_name, context, pages, quote, expected) => {
    expect(citationText({ context, keys: ["k"], pages, quote, form: "normal" })).toBe(expected);
  });

  it("writes ranges with an en dash in Typst and -- in LaTeX", () => {
    const range = { from: "4455", to: "4456" };
    expect(citationText({ context: typst("en"), keys: ["k"], pages: range })).toBe("@k[pp. 4455–4456]");
    expect(citationText({ context: typst("de"), keys: ["k"], pages: range })).toBe("@k[S. 4455–4456]");
    expect(citationText({ context: typst("en", "mla", "bare"), keys: ["k"], pages: range })).toBe("@k[4455–4456]");
    expect(citationText({ context: biblatex("en"), keys: ["k"], pages: range })).toBe("\\autocite[4455--4456]{k}");
    expect(citationText({ context: natbib("en"), keys: ["k"], pages: range })).toBe("\\citep[pp.~4455--4456]{k}");
    expect(citationText({ context: plain("de"), keys: ["k"], pages: range })).toBe("\\cite[S.~4455--4456]{k}");
  });

  it("quotes of 40 words or more become block quotes; inline quotes turn inner double quotes into single", () => {
    const short = "he said \"hi\"";
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, quote: short })).toBe(
      '#quote[he said \'hi\'] @k[p. 4]',
    );
    expect(citationText({ context: biblatex("en"), keys: ["k"], pages: page, quote: short })).toBe(
      "\\enquote{he said 'hi'}~\\autocite[4]{k}",
    );
    const long = words(BLOCK_QUOTE_WORDS);
    expect(BLOCK_QUOTE_WORDS).toBe(40);
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, quote: long })).toBe(
      `#quote(attribution: [@k[p. 4]], block: true)[${long}]`,
    );
    expect(citationText({ context: biblatex("en"), keys: ["k"], pages: page, quote: long })).toBe(
      `\\begin{quote}\n${long}~\\autocite[4]{k}\n\\end{quote}`,
    );
    // Block quotes keep their quotes (and add no quotation marks around the block).
    const blockWithQuotes = words(39) + ' "kept"';
    expect(citationText({ context: typst("en"), keys: ["k"], quote: blockWithQuotes })).toContain('"kept"');
    const latexBlock = citationText({ context: biblatex("en"), keys: ["k"], pages: page, quote: blockWithQuotes });
    expect(latexBlock).toBe(`\\begin{quote}\n${words(39)} \`\`kept''~\\autocite[4]{k}\n\\end{quote}`);
    expect(latexBlock).not.toContain("\\enquote");
    expect(latexBlock).not.toContain('"');
    // German babel treats a straight " as a shorthand; use TeX quote ligatures in block quotes.
    const germanLong = words(39) + ' the "archive" word';
    const germanBlock = citationText({ context: biblatex("de"), keys: ["k"], pages: page, quote: germanLong });
    expect(germanBlock).toBe(`\\begin{quote}\n${words(39)} the \`\`archive'' word~\\autocite[4]{k}\n\\end{quote}`);
    expect(germanBlock).not.toContain('"');
    // German and French double quotes become single marks too; English “…” still works.
    expect(citationText({ context: typst("de"), keys: ["k"], quote: "„Hallo“ und «Welt» und “Hi”" })).toBe(
      '#quote[‚Hallo‘ und ‹Welt› und ‘Hi’] @k',
    );
    expect(
      citationText({ context: biblatex("de"), keys: ["k"], pages: page, quote: "„Hallo“ und «Welt» und “Hi”" }),
    ).toBe("\\enquote{‚Hallo‘ und ‹Welt› und ‘Hi’}~\\autocite[4]{k}");
    // One word less stays inline.
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, quote: words(39) })).toBe(
      `#quote[${words(39)}] @k[p. 4]`,
    );
  });

  it("writes a citation inside a sentence in prose form", () => {
    expect(citationText({ context: typst("en"), keys: ["k"], form: "prose" })).toBe('#cite(<k>, form: "prose")');
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, form: "prose" })).toBe(
      '#cite(<k>, form: "prose", supplement: [p. 4])',
    );
    expect(citationText({ context: typst("en"), keys: ["a", "b"], form: "prose" })).toBe(
      '#cite(<a>, form: "prose") #cite(<b>, form: "prose")',
    );
    expect(citationText({ context: biblatex("en"), keys: ["k"], pages: page, form: "prose" })).toBe(
      "\\textcite[4]{k}",
    );
    expect(citationText({ context: natbib("en"), keys: ["k"], pages: page, form: "prose" })).toBe(
      "\\citet[p.~4]{k}",
    );
    expect(citationText({ context: plain("en"), keys: ["k"], pages: page, form: "prose" })).toBe(
      "\\cite[p.~4]{k}",
    );
  });

  it("writes several keys without a page and treats an empty quote as a citation", () => {
    expect(citationText({ context: typst("en"), keys: ["a", "b"], pages: page })).toBe("@a @b");
    expect(citationText({ context: biblatex("en"), keys: ["a", "b"], pages: page })).toBe("\\autocite{a,b}");
    expect(citationText({ context: biblatex("en"), keys: ["k"], pages: page, quote: "  " })).toBe(
      "\\autocite[4]{k}",
    );
  });

  it("falls back to a plain citation of the file's syntax", () => {
    expect(fallbackCiteContext("chapters/03.typ")).toMatchObject({ syntax: "typst", page_wording: "labelled" });
    expect(fallbackCiteContext("chapters/03.tex")).toMatchObject({
      syntax: "latex",
      bib_package: "none",
      page_wording: "labelled",
    });
    expect(citationText({ context: fallbackCiteContext("a.tex"), keys: ["k"], pages: { from: "4" } })).toBe(
      "\\cite[p.~4]{k}",
    );
  });
});

