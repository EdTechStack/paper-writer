import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { loadSyntaxSync } from "~/features/write/syntax";
import { latexPasteAllowed, notePasteAllowed, pasteAllowedAt, typstPasteAllowed } from "../pasteContext";

beforeAll(() => {
  loadSyntaxSync(readFileSync(resolve(import.meta.dirname, "../../write/syntax/pkg/typst_syntax_bg.wasm")));
});

/** Is the caret at `|` (removed from the doc) allowed? */
const at = (doc: string, allowed: (text: string, offset: number) => boolean) => {
  const offset = doc.indexOf("|");
  return allowed(doc.slice(0, offset) + doc.slice(offset + 1), offset);
};
const typst = (doc: string) => at(doc, typstPasteAllowed);
const latex = (doc: string) => at(doc, latexPasteAllowed);
const note = (doc: string) => at(doc, notePasteAllowed);

describe("quote paste only in prose (Issue 11 §4)", () => {
  it("allows ordinary Typst prose", () => {
    expect(typst("Khan writes |here.")).toBe(true);
    expect(typst("Khan writes |.")).toBe(true);
    expect(typst('"A quote" |here')).toBe(true);
    expect(typst("text @khan2018 |more")).toBe(true);
    expect(typst('#figure(table(columns: 3), caption: [Model.])\n\n|Prose')).toBe(true);
    // Escapes, URLs and prose inside a content block (#footnote).
    expect(typst("\\$ and \\# and \\` |here")).toBe(true);
    expect(typst("https://example.org |here")).toBe(true);
    expect(typst("#footnote[note |text]")).toBe(true);
  });

  it("keeps Typst code, math, comments, cite commands and headings plain", () => {
    expect(typst("#figure(table(columns: 3, |[Model]))")).toBe(false);
    expect(typst("#let config = (\n  title: |\"x\",\n)")).toBe(false);
    expect(typst('#import "template.typ": |*')).toBe(false);
    expect(typst("use `let |x = 1` here")).toBe(false);
    expect(typst("```typ\nlet |x = 1\n```")).toBe(false);
    expect(typst("math $x |+ y$ here")).toBe(false);
    expect(typst("text // comment |here\ntext")).toBe(false);
    expect(typst("text /* block |comment */ text")).toBe(false);
    expect(typst("See @khan|2018 here")).toBe(false);
    expect(typst("See @khan2018[|p. 4] here")).toBe(false);
    expect(typst("See #cite(<khan|2018>) here")).toBe(false);
    expect(typst("= My |Heading")).toBe(false);
    // Multi-line code and title fields (named-argument content blocks).
    expect(typst("#show: template.with(\n  |title: [x],\n)")).toBe(false);
    expect(typst("#show: template.with(\n  title: [|x],\n)")).toBe(false);
    expect(typst("#set page(\n  |paper: \"a4\",\n)")).toBe(false);
  });

  it("keeps LaTeX code, math, comments, cite commands, preamble and title fields plain", () => {
    expect(latex("Khan writes |here.")).toBe(true);
    expect(latex("A chapter file has |no preamble command.")).toBe(true);
    expect(latex("\\begin{document}\nKhan writes |here.\n\\end{document}")).toBe(true);
    expect(latex("\\usepackage{x}\nKhan |preamble\n\\begin{document}\nbody")).toBe(false);
    expect(latex("\\title{My |Title}\n\\begin{document}\nbody")).toBe(false);
    expect(latex("\\begin{document}\n\\section{My |Heading}\nbody")).toBe(false);
    expect(latex("\\begin{document}\nText $x |+ y$ text")).toBe(false);
    expect(latex("\\begin{document}\n% comment |here\ntext")).toBe(false);
    expect(latex("\\begin{document}\n\\begin{verbatim}\ncode |here\n\\end{verbatim}")).toBe(false);
    expect(latex("\\begin{document}\n\\autocite[|p.~4]{khan2018}")).toBe(false);
    expect(latex("\\begin{document}\n\\cite{khan|2018}")).toBe(false);
  });

  it("keeps notes code blocks and inline code plain", () => {
    expect(note("Compare with |what Lewis says.")).toBe(true);
    expect(note("`inline |code` and text")).toBe(false);
    expect(note("```\nlet |x = 1\n```")).toBe(false);
    expect(note("<!-- |comment -->")).toBe(false);
  });

  it("dispatches by file extension and never into other files", () => {
    expect(pasteAllowedAt("Khan ", 5, "chapters/03-retrieval.typ")).toBe(true);
    expect(pasteAllowedAt("Khan ", 5, "chapters/03-dense-retrieval.tex")).toBe(true);
    expect(pasteAllowedAt("Khan ", 5, "refs.bib")).toBe(false);
  });
});
