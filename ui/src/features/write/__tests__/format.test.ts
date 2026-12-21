import { EditorSelection, EditorState, type TransactionSpec } from "@codemirror/state";
import { setHeading, toggleLineComment, toggleWrap, wrapFigure } from "../editor/format";

function run(doc: string, sel: [number, number], f: (s: EditorState) => TransactionSpec | null) {
  const state = EditorState.create({ doc, selection: EditorSelection.single(sel[0], sel[1]) });
  const spec = f(state);
  const next = spec ? state.update(spec).state : state;
  const r = next.selection.main;
  return { text: next.doc.toString(), sel: [r.anchor, r.head] };
}

describe("format commands", () => {
  it("⌘B wraps and unwraps *strong*", () => {
    expect(run("make bold here", [5, 9], (s) => toggleWrap(s, "*"))).toEqual({ text: "make *bold* here", sel: [6, 10] });
    expect(run("make *bold* here", [6, 10], (s) => toggleWrap(s, "*"))).toEqual({ text: "make bold here", sel: [5, 9] });
    expect(run("make *bold* here", [5, 11], (s) => toggleWrap(s, "*"))).toEqual({ text: "make bold here", sel: [5, 9] });
  });
  it("⌘I on an empty selection inserts a pair with the cursor inside", () => {
    expect(run("ab", [1, 1], (s) => toggleWrap(s, "_"))).toEqual({ text: "a__b", sel: [2, 2] });
  });
  it("sets and toggles the heading level", () => {
    expect(run("Intro", [0, 0], (s) => setHeading(s, 2)).text).toBe("== Intro");
    expect(run("= Intro", [3, 3], (s) => setHeading(s, 2)).text).toBe("== Intro");
    expect(run("== Intro", [3, 3], (s) => setHeading(s, 2)).text).toBe("Intro");
  });
  it("wraps a selection in #figure with the cursor in the caption", () => {
    const r = run('#image("a.png")', [0, 15], wrapFigure);
    expect(r.text).toBe('#figure(\n  image("a.png"),\n  caption: [],\n)');
    expect(r.text.slice(r.sel[0]! - 10, r.sel[0])).toBe("caption: [");
  });
  it("⌘/ toggles line comments at the common indent", () => {
    expect(run("  a\n    b", [0, 9], toggleLineComment).text).toBe("  // a\n  //   b");
    expect(run("  // a\n  //   b", [0, 15], toggleLineComment).text).toBe("  a\n    b");
  });
});
