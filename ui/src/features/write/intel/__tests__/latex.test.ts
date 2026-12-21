import { EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import type { DiagnosticDto } from "~/ipc/client";
import { packageNeed, presentLatexDiagnostic, withDocPositions } from "../diagnostics/latex";

const diag = (over: Partial<DiagnosticDto> = {}): DiagnosticDto => ({
  id: "1-0",
  severity: "error",
  title: "",
  body: null,
  suggestion: null,
  message: "",
  hints: [],
  path: "chapters/03-dense-retrieval.tex",
  from: 0,
  to: 1,
  line: 20,
  col: 1,
  fixes: [],
  ...over,
});

describe("LaTeX error card copy", () => {
  it("turns the package sentence into the 03M two-line card", () => {
    const d = diag({
      title: "Package siunitx is needed. Connect to the internet to install it.",
      message: "Package siunitx is needed. Connect to the internet to install it.",
    });
    expect(packageNeed(d)).toEqual({ name: "siunitx", offline: true });
    const shown = presentLatexDiagnostic(d);
    expect(shown.title).toBe("Package siunitx is needed");
    expect(shown.body).toBe("Connect to the internet to install it.");
  });

  it("keeps the suggestion on the second line only", () => {
    const d = diag({
      title: "\\autocitee is not a known command. Did you mean \\autocite?",
      body: "Did you mean",
      suggestion: "\\autocite",
    });
    expect(presentLatexDiagnostic(d).title).toBe("\\autocitee is not a known command");
  });

  it("places a line/column-only error in the open document", () => {
    const doc = EditorState.create({ doc: "one\ntwo\nthree" }).doc;
    const d = withDocPositions(diag({ line: 2, col: 2, from: 0, to: 0 }), doc);
    expect(d.from).toBe(5);
    expect(doc.lineAt(d.from).text).toBe("two");
  });
});
