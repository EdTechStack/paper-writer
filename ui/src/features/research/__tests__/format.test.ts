import { describe, expect, it } from "vitest";
import type { CiteContext } from "~/ipc/client";
import {
  bibliographyPackage,
  BLOCK_QUOTE_WORDS,
  citationText,
  citeText,
  escapeLatex,
  latexCiteText,
  latexQuoteText,
  normalizeQuote,
  quoteText,
  stripLatexComments,
  type CitationPages,
} from "../format";

describe("research format", () => {
  it("cites one or several keys, with a 1-based page", () => {
    expect(citeText(["abernathy2020selecting"])).toBe("@abernathy2020selecting");
    expect(citeText(["abernathy2020selecting"], 3)).toBe("@abernathy2020selecting[p. 4]");
    expect(citeText(["a", "b"])).toBe("@a @b");
  });

  it("quotes inline up to 140 chars, as a block beyond", () => {
    expect(quoteText("the whole output", "abernathy2020selecting", 3)).toBe('"the whole output" @abernathy2020selecting[p. 4]');
    const long = "x".repeat(141);
    expect(quoteText(long, "k", 0)).toBe(`#quote(attribution: [@k[p. 1]], block: true)[${long}]`);
  });

  it("normalizes ligatures, hyphenation and escapes markup", () => {
    expect(normalizeQuote("ﬁne-\ngrained  re-\n trieval")).toBe("finegrained retrieval");
    expect(quoteText("uses #set and @key", "k", 0)).toBe('"uses \\#set and \\@key" @k[p. 1]');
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
    ["typst en quote", typst("en"), null, "the whole output", '"the whole output" @k'],
    ["typst en quote page", typst("en"), page, "the whole output", '"the whole output" @k[p. 4]'],
    ["typst de cite", typst("de"), null, null, "@k"],
    ["typst de cite page", typst("de"), page, null, "@k[S. 4]"],
    ["typst de quote page", typst("de"), page, "the whole output", '"the whole output" @k[S. 4]'],
    // Typst bare (Chicago).
    ["typst bare en cite page", typst("en", "chicago-author-date", "bare"), page, null, "@k[4]"],
    ["typst bare en quote page", typst("en", "chicago-author-date", "bare"), page, "text", '"text" @k[4]'],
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
      '"he said \'hi\'" @k[p. 4]',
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
      `\\begin{quote}\n\\enquote{${long}}~\\autocite[4]{k}\n\\end{quote}`,
    );
    // Block quotes keep their double quotes.
    const blockWithQuotes = words(39) + ' "kept"';
    expect(citationText({ context: typst("en"), keys: ["k"], quote: blockWithQuotes })).toContain('"kept"');
    // One word less stays inline.
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, quote: words(39) })).toBe(
      `"${words(39)}" @k[p. 4]`,
    );
  });

  it("writes a citation inside a sentence in prose form", () => {
    expect(citationText({ context: typst("en"), keys: ["k"], form: "prose" })).toBe('#cite(<k>, form: "prose")');
    expect(citationText({ context: typst("en"), keys: ["k"], pages: page, form: "prose" })).toBe(
      '#cite(<k>, form: "prose", supplement: [p. 4])',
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
});

describe("LaTeX citations (D5)", () => {
  it("detects biblatex, natbib and plain bibliography setups", () => {
    expect(bibliographyPackage("\\usepackage[backend=biber]{biblatex}\n\\addbibresource{refs.bib}")).toBe("biblatex");
    expect(bibliographyPackage("\\usepackage[round]{natbib}")).toBe("natbib");
    expect(bibliographyPackage("\\citep{x}")).toBe("natbib");
    expect(bibliographyPackage("\\usepackage{graphicx}\n\\bibliography{refs}")).toBe("none");
    // A commented-out package does not count.
    expect(bibliographyPackage("% \\usepackage{biblatex}\n\\usepackage{natbib}")).toBe("natbib");
    expect(stripLatexComments("a 100\\% b % comment")).toBe("a 100\\% b ");
  });

  it("inserts the command the package understands, with a 1-based page", () => {
    expect(latexCiteText(["abernathy2020selecting"], null, "biblatex")).toBe("\\autocite{abernathy2020selecting}");
    expect(latexCiteText(["abernathy2020selecting"], 3, "biblatex")).toBe("\\autocite[p.~4]{abernathy2020selecting}");
    expect(latexCiteText(["a", "b"], null, "biblatex")).toBe("\\autocite{a,b}");
    expect(latexCiteText(["a"], 0, "natbib")).toBe("\\citep[p.~1]{a}");
    expect(latexCiteText(["a"], 0, "none")).toBe("\\cite{a}");
  });

  it("quotes with csquotes or plain TeX quotes", () => {
    expect(latexQuoteText("uses $x$ & 50%", "k", 2, "biblatex")).toBe(
      '\\enquote{uses \\$x\\$ \\& 50\\%}~\\autocite[p.~3]{k}',
    );
    expect(latexQuoteText("plain", "k", 0, "none", false)).toBe("``plain''~\\cite{k}");
    expect(escapeLatex("a_b#c")).toBe("a\\_b\\#c");
  });
});
