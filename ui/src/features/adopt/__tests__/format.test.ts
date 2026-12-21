import { adoptSummary, bibHint, compilerHint, mainFileOptions, ALL_KINDS } from "../format";

describe("Set up LaTeX project formatting (00N-tex)", () => {
  it("writes the summary line from chapters and .bib entries", () => {
    expect(
      adoptSummary({ chapters: ["a.tex", "b.tex", "c.tex", "d.tex"], bib_files: ["refs.bib"], bib_entries: 86 }),
    ).toBe("4 chapters · refs.bib with 86 references will be added to your Library");
    expect(adoptSummary({ chapters: ["a.tex"], bib_files: ["refs.bib"], bib_entries: 1 })).toBe(
      "1 chapter · refs.bib with 1 reference will be added to your Library",
    );
    expect(adoptSummary({ chapters: ["a.tex"], bib_files: [], bib_entries: 0 })).toBe("1 chapter · no references to add");
  });

  it("maps the detected compiler and bibliography to their hints", () => {
    expect(compilerHint("magic-comment")).toBe("Detected from % !TEX program");
    expect(compilerHint("fontspec")).toBe("Detected from fontspec");
    expect(compilerHint("default")).toBe("Default for imported projects");
    expect(bibHint("biber")).toBe("Detected from biblatex");
    expect(bibHint("bibtex")).toBe("Detected from \\bibliography");
    expect(bibHint("none")).toBe("No bibliography found");
  });

  it("offers all kinds and marks only the default main file with its chapter count", () => {
    expect(ALL_KINDS).toHaveLength(6);
    const options = mainFileOptions({
      main_candidates: ["thesis.tex", "expose.tex", "slides.tex"],
      main: "thesis.tex",
      chapters: ["1.tex", "2.tex", "3.tex", "4.tex"],
    });
    expect(options.map((o) => o.trailing)).toEqual(["4 chapters", undefined, undefined]);
  });
});
