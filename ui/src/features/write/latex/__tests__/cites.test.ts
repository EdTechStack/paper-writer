import { describe, expect, it, vi } from "vitest";
import type { CiteCandidate, CiteContext } from "~/ipc/client";
import type { LibraryProvider } from "../../intel/completion/libraryProvider";
import { createLatexCitesProvider, latexCitationResponse } from "../../intel/completion/latexCites";

const paper = (citekey: string, title: string): CiteCandidate => ({
  citekey,
  title,
  authors_short: "Corrigan et al.",
  authors: ["Corrigan"],
  venue: "ICLR",
  year: 2024,
  highlight_count: 2,
  has_pdf: true,
  reading: "done",
});

const list = [paper("corrigan2024segmentlevel", "Tessera"), paper("abernathy2020selecting", "Retrieval-Grounded Generation")];

function contextFor(pkg: "biblatex" | "natbib" | "none"): CiteContext {
  return {
    syntax: "latex",
    bib_package: pkg,
    csquotes: pkg === "biblatex",
    style: pkg === "biblatex" ? "apa" : "plainnat",
    page_wording: pkg === "biblatex" ? "bare" : "labelled",
    language: "en",
  };
}

function provider(pkg: "biblatex" | "natbib" | "none" = "biblatex") {
  const library = {
    load: async () => list,
  } as unknown as LibraryProvider;
  return createLatexCitesProvider(library, { context: async () => contextFor(pkg) });
}

const req = (lineBefore: string, over: Partial<Parameters<ReturnType<typeof provider>["complete"]>[0]> = {}) => ({
  projectId: "p",
  path: "chapters/03-dense-retrieval.tex",
  offset: lineBefore.length,
  lineBefore,
  docText: lineBefore,
  explicit: false,
  signal: new AbortController().signal,
  ...over,
});

describe("LaTeX citations (D5, Issue 11 §1)", () => {
  it("inserts the package's command at @ and an alternative with a page", () => {
    const r = latexCitationResponse(4, "cor", list, contextFor("natbib"), "prose")!;
    expect(r.from).toBe(4);
    expect(r.rows[0]!.apply).toBe("\\citep{corrigan2024segmentlevel}");
    expect(r.rows[0]!.alternatives?.alt).toBe("\\citep[p.~${}]{corrigan2024segmentlevel}");
    expect(r.rows[0]!.alternatives?.mod).toBe("\\citep{corrigan2024segmentlevel}");
    expect(r.groups?.[0]?.label).toBe("From your Library");
  });

  it("falls back to plain \\cite when the context command fails", async () => {
    const library = { load: async () => list } as unknown as LibraryProvider;
    const p = createLatexCitesProvider(library, { context: async () => null });
    const r = await p.complete(req("See @cor"));
    expect(r?.rows[0]?.apply).toBe("\\cite{corrigan2024segmentlevel}");
    expect(r?.rows[0]?.alternatives?.alt).toBe("\\cite[p.~${}]{corrigan2024segmentlevel}");
  });

  it("shares the highlight picker's ⌘↩ handler with the LaTeX picker", () => {
    const handler = vi.fn(() => true);
    const library = { load: async () => list, onAlternative: handler } as unknown as LibraryProvider;
    const p = createLatexCitesProvider(library, { context: async () => contextFor("natbib") });
    expect(p.onAlternative).toBe(handler);
  });

  it("uses a bare page for biblatex and a labelled page for plain BibTeX", () => {
    const biblatex = latexCitationResponse(4, "cor", list, contextFor("biblatex"), "prose")!;
    expect(biblatex.rows[0]!.apply).toBe("\\autocite{corrigan2024segmentlevel}");
    expect(biblatex.rows[0]!.alternatives?.alt).toBe("\\autocite[${}]{corrigan2024segmentlevel}");
    const plain = latexCitationResponse(4, "cor", list, contextFor("none"), "prose")!;
    expect(plain.rows[0]!.apply).toBe("\\cite{corrigan2024segmentlevel}");
    expect(plain.rows[0]!.alternatives?.alt).toBe("\\cite[p.~${}]{corrigan2024segmentlevel}");
  });

  it("completes keys inside \\cite{…} without replacing the command", () => {
    const r = latexCitationResponse(10, "cor", list, contextFor("biblatex"), "command")!;
    expect(r.rows[0]!.apply).toBe("corrigan2024segmentlevel");
    expect(r.rows[0]!.subtitle).toBe("corrigan2024segmentlevel");
  });

  it("asks the @ picker only in prose", async () => {
    const p = provider();
    const at = await p.complete(req("See @cor"));
    expect(at?.rows[0]?.apply).toBe("\\autocite{corrigan2024segmentlevel}");
    const math = await p.complete(req("$@cor", { offset: 5, docText: "$@cor$" }));
    expect(math).toBeNull();
    const comment = await p.complete(req("% @cor"));
    expect(comment).toBeNull();
  });

  it("works inside a citation command and ignores Typst labels", async () => {
    const p = provider();
    const inside = await p.complete(req("\\autocite{cor"));
    expect(inside?.from).toBe(10);
    expect(inside?.rows[0]?.apply).toBe("corrigan2024segmentlevel");
    const label = await p.complete(req("See @fig:one"));
    expect(label).toBeNull();
  });
});
