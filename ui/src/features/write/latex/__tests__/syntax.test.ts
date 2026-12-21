import { EditorSelection, EditorState } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { toggleComment } from "../../editor/format";
import { environmentAutoClose, latexFoldRanges, setLatexHeading, wrapLatexCommand } from "../syntax";

describe("LaTeX editing aids", () => {
  it("auto-closes \\begin{x} with \\end{x}", () => {
    const state = EditorState.create({ doc: "  \\begin{figure" });
    const at = state.doc.length;
    const r = environmentAutoClose(state, at, at, "}")!;
    expect(r.insert).toBe("}\n    \n  \\end{figure}");
    expect(r.insert.slice(0, r.cursor - at)).toBe("}\n    ");
    expect(environmentAutoClose(state, at, at, "x")).toBeNull();
  });

  it("does not add a second \\end", () => {
    const doc = "\\begin{figure}\n\\end{figure}";
    const state = EditorState.create({
      doc,
      selection: EditorSelection.cursor("\\begin{figure}".length),
    });
    const at = "\\begin{figure".length;
    expect(environmentAutoClose(state, at, at, "}")).toBeNull();
  });

  it("⌘/ toggles % comments", () => {
    const state = EditorState.create({ doc: "  a\n    b", selection: EditorSelection.single(0, 9) });
    const next = state.update(toggleComment(state, "%")!).state;
    expect(next.doc.toString()).toBe("  % a\n  %   b");
    const back = next.update(toggleComment(next, "%")!).state;
    expect(back.doc.toString()).toBe("  a\n    b");
  });

  it("wraps bold/italic selections in LaTeX commands and sets section commands", () => {
    const bold = EditorState.create({ doc: "make bold", selection: EditorSelection.single(5, 9) });
    expect(bold.update(wrapLatexCommand(bold, "textbf")).state.doc.toString()).toBe("make \\textbf{bold}");
    const head = EditorState.create({ doc: "  Intro" });
    expect(head.update(setLatexHeading(head, 2)).state.doc.toString()).toBe("  \\subsection{Intro}");
    const changed = EditorState.create({ doc: "\\chapter{Intro}" });
    expect(changed.update(setLatexHeading(changed, 1)).state.doc.toString()).toBe("\\section{Intro}");
  });

  it("folds environments and section text", () => {
    const text = "\\begin{figure}\nx\n\\end{figure}\n\\section{One}\nbody\n\\section{Two}\nend";
    const folds = latexFoldRanges(text);
    expect(folds).toHaveLength(3);
    expect(text.slice(folds[0]!.from, folds[0]!.to)).toBe("\nx\n");
    expect(text.slice(folds[1]!.from, folds[1]!.to)).toBe("\nbody\n");
  });
});
