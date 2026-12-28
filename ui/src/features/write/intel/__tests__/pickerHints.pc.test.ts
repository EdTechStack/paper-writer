/** Key names on Windows/Linux for the 03I hints (Issue 11 §6). */
type Provider = typeof import("../completion/libraryProvider");
type Latex = typeof import("../completion/latexCites");
let provider: Provider;
let latex: Latex;

beforeAll(async () => {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", "windows");
  provider = await import("../completion/libraryProvider");
  latex = await import("../completion/latexCites");
});
afterAll(() => vi.unstubAllEnvs());

const cand = {
  citekey: "khan2018",
  title: "On Office Letters",
  authors_short: "Khan",
  authors: ["Khan"],
  venue: null,
  year: 2018,
  highlight_count: 0,
  has_pdf: true,
  reading: "unread" as const,
};

describe("@ picker key names on Windows and Linux", () => {
  it("library hints use Enter, Alt+Enter, Ctrl+Enter and Shift+Enter", () => {
    expect(provider.LIBRARY_HINTS).toBe(
      "Enter cite · Alt+Enter page · Ctrl+Enter quote · Shift+Enter in the sentence",
    );
  });

  it("plain BibTeX has three hints; biblatex adds the sentence hint", () => {
    const ctx = {
      syntax: "latex" as const,
      bib_package: "none" as const,
      csquotes: false,
      style: "plain",
      page_wording: "labelled" as const,
      language: "en",
    };
    const plain = latex.latexCitationResponse(0, "khan", [cand], ctx, "prose")!;
    expect(plain.rows[0]!.hints).toBe("Enter cite · Alt+Enter page · Ctrl+Enter quote");
    expect(plain.rows[0]!.alternatives?.shift).toBeUndefined();

    const bib = latex.latexCitationResponse(0, "khan", [cand], { ...ctx, bib_package: "biblatex", page_wording: "bare" }, "prose")!;
    expect(bib.rows[0]!.hints).toBe("Enter cite · Alt+Enter page · Ctrl+Enter quote · Shift+Enter in the sentence");
    expect(bib.rows[0]!.alternatives?.shift).toBe("\\textcite{khan2018}");
  });
});
