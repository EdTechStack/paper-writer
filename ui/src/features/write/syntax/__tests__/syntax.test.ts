import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { foldable } from "@codemirror/language";
import { ChangeSet, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { bytesToUtf16, utf16ToByte, utf8Length } from "../offsets";
import { TypstTree, foldOnLine, loadSyntaxSync, outline, typstSyntax } from "..";

beforeAll(() => {
  loadSyntaxSync(readFileSync(resolve(import.meta.dirname, "../pkg/typst_syntax_bg.wasm")));
});

describe("offset mapping", () => {
  it("measures UTF-8 lengths", () => {
    expect(utf8Length("aä😀€")).toBe(1 + 2 + 4 + 3);
    expect(utf16ToByte("aä😀b", 4)).toBe(7);
  });

  it("maps ascending byte offsets to UTF-16 from an anchor", () => {
    const text = "aä😀b";
    const m = bytesToUtf16(text, [0, 1, 3, 7, 8]);
    expect([...m.values()]).toEqual([0, 1, 2, 4, 5]);
    // Anchored in the middle of a document, reading only a slice.
    const doc = "xxxx" + text;
    const slice = doc.slice(5);
    const m2 = bytesToUtf16(slice, [7, 11], 5, 5, 5);
    expect(m2.get(7)).toBe(6);
    expect(m2.get(11)).toBe(8);
  });
});

const sample = '= Größe 😀 <ch:x>\n\nSee @abernathy2020selecting and $x^2$ // note\n#let n = "ä"\n';

describe("TypstTree", () => {
  it("highlights in UTF-16 offsets", () => {
    const t = new TypstTree(sample);
    const spans = t.highlight(0, sample.length);
    const by = (tag: string) => spans.filter((s) => s.tag === tag).map((s) => sample.slice(s.from, s.to));
    expect(by("heading")).toEqual(["= Größe 😀"]);
    expect(by("label")).toEqual(["<ch:x>"]);
    expect(by("ref")).toEqual(["@abernathy2020selecting"]);
    expect(by("mathDelimiter")).toEqual(["$", "$"]);
    expect(by("comment")).toEqual(["// note"]);
    expect(by("string")).toEqual(['"ä"']);
    expect(by("keyword")).toContain("let");
    t.free();
  });

  it("only reports the requested window", () => {
    const text = Array.from({ length: 300 }, (_, i) => `Line ${i} cites @k${i}.`).join("\n");
    const t = new TypstTree(text);
    const from = text.indexOf("Line 150");
    const to = text.indexOf("Line 152");
    const spans = t.highlight(from, to);
    expect(spans.length).toBeGreaterThan(0);
    expect(spans.length).toBeLessThan(6);
    for (const s of spans) expect(s.to >= from && s.from <= to).toBe(true);
    t.free();
  });

  it("stays in sync with CodeMirror change sets (incremental = full parse)", () => {
    const t = new TypstTree(sample);
    let doc = sample;
    const edits: { from: number; to?: number; insert?: string }[][] = [
      [{ from: 2, insert: "Ä" }],
      [
        { from: 0, to: 1, insert: "==" },
        { from: 20, to: 25, insert: "😀😀" },
      ],
      [{ from: doc.length - 1, insert: "\n= Neu ü\n" }],
    ];
    for (const spec of edits) {
      const cs = ChangeSet.of(spec, doc.length);
      t.applyChanges(cs);
      doc = cs.apply(EditorState.create({ doc }).doc).toString();
      expect(t.getText()).toBe(doc);
      const full = new TypstTree(doc);
      expect(t.highlight(0, doc.length)).toEqual(full.highlight(0, doc.length));
      full.free();
    }
    t.free();
  });

  it("returns fold ranges and an outline", async () => {
    const text = "= Ein ü\nintro\n== Sub\ntext\n\n= Two\n#figure(\n  [x],\n)\n";
    const t = new TypstTree(text);
    const folds = t.foldRanges();
    const bodies = folds.map((f) => text.slice(f.from, f.to));
    expect(bodies).toContain("\nintro\n== Sub\ntext");
    expect(bodies).toContain("\n  [x],\n");
    const line0 = foldOnLine(folds, 0, text.indexOf("\n"));
    expect(line0 && text.slice(line0.from, line0.to)).toBe("\nintro\n== Sub\ntext");
    expect(foldOnLine(folds, text.indexOf("intro"), text.indexOf("intro") + 5)).toBeNull();

    const heads = await outline(text);
    expect(heads.map((h) => [h.level, h.text, h.line])).toEqual([
      [1, "Ein ü", 0],
      [2, "Sub", 2],
      [1, "Two", 5],
    ]);
    expect(text.slice(heads[1]!.bodyFrom, heads[1]!.bodyTo)).toBe("Sub");
    expect(text.slice(heads[2]!.from, heads[2]!.to)).toBe("= Two");
    t.free();
  });
});

describe("typstSyntax() extension", () => {
  it("decorates the document and keeps decorations through edits", () => {
    const parent = document.createElement("div");
    document.body.append(parent);
    const view = new EditorView({
      parent,
      state: EditorState.create({ doc: sample, extensions: [typstSyntax()] }),
    });
    const marked = () => [...view.contentDOM.querySelectorAll("span[class]")].map((e) => e.textContent);
    expect(marked()).toContain("@abernathy2020selecting");
    view.dispatch({ changes: { from: sample.indexOf("@abernathy2020selecting"), insert: "@new " } });
    expect(marked()).toContain("@new");
    expect(marked()).toContain("@abernathy2020selecting");
    // Heading sections fold from the end of the heading line.
    const line = view.state.doc.line(1);
    const range = foldable(view.state, line.from, line.to);
    expect(range?.from).toBe(line.to);
    view.destroy();
    parent.remove();
  });
});
