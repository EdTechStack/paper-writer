import { describe, expect, it } from "vitest";
import {
  bibliographyPackage,
  citeText,
  escapeLatex,
  latexCiteText,
  latexQuoteText,
  normalizeQuote,
  quoteText,
  stripLatexComments,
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
