import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { history, undo } from "@codemirror/commands";
import { afterEach, describe, expect, it } from "vitest";
import type { BlockPart } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { EditorContext } from "../../write/seams";
import { buildInsertion, insertBlockIntoView, insertParts, ownLinesPadding } from "../insert";
import { blockFieldsExtension, endFieldSession, fieldSessionField, fieldStatus, stepField } from "../insertFields";

// jsdom has no Range layout; CodeMirror measures text after a frame.
if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = (() => ({ length: 0, item: () => null, [Symbol.iterator]: function* () {} })) as never;
}
if (typeof Range !== "undefined" && !Range.prototype.getBoundingClientRect) {
  Range.prototype.getBoundingClientRect = (() => ({
    x: 0,
    y: 0,
    width: 0,
    height: 0,
    top: 0,
    left: 0,
    right: 0,
    bottom: 0,
    toJSON: () => ({}),
  })) as never;
}

function makeView(doc: string, cursor = doc.length, path = "main.typ"): EditorView {
  const ctx: EditorContext = {
    projectId: "p1",
    path: () => path,
    view: () => view,
    rev: () => 1,
  };
  const view = new EditorView({
    state: EditorState.create({
      doc,
      selection: { anchor: cursor },
      extensions: [history(), blockFieldsExtension(ctx)],
    }),
  });
  return view;
}

const text = (t: string): BlockPart => ({ kind: "text", text: t });
const field = (name: string, value: string | null, shown: string): BlockPart => ({
  kind: "field",
  name,
  default: value,
  text: shown,
});

const docText = (view: EditorView) => view.state.doc.toString();
const selectedTexts = (view: EditorView) => view.state.selection.ranges.map((r) => view.state.sliceDoc(r.from, r.to));

describe("block insertion text", () => {
  it("puts blank lines around own-lines blocks only where they are missing", () => {
    expect(ownLinesPadding("Para.\n\n", "\n\nPara.")).toEqual({ prefix: "", suffix: "" });
    expect(ownLinesPadding("Para.", "Para.")).toEqual({ prefix: "\n\n", suffix: "\n\n" });
    expect(ownLinesPadding("Para.\n", "\nPara.")).toEqual({ prefix: "\n", suffix: "\n" });
    expect(ownLinesPadding("", "")).toEqual({ prefix: "", suffix: "" });
  });

  it("builds from parts: same field name links, no marker replacing", () => {
    const parts: BlockPart[] = [
      text("A "),
      field("Name", null, "⟦Name⟧"),
      text(" / "),
      field("Name", null, "⟦Name⟧"),
      text(" done"),
    ];
    const built = buildInsertion("", "", "inline", parts);
    expect(built.insert).toBe("A ⟦Name⟧ / ⟦Name⟧ done");
    expect(built.groups).toHaveLength(1);
    expect(built.groups[0]!.ranges).toEqual([
      { from: 2, to: 8 },
      { from: 11, to: 17 },
    ]);
  });
});

describe("inserting into CodeMirror", () => {
  let views: EditorView[] = [];
  afterEach(() => {
    for (const v of views) v.destroy();
    views = [];
    clearMocks();
  });

  it("inserts tricky text once and selects the first field", () => {
    const parts: BlockPart[] = [
      text("Start "),
      field("1st", "2024", "2024"),
      text(" | "),
      field("Code", "${x}$", "${x}$\\"),
      text(" | "),
      field("Code", "${x}$", "${x}$\\"),
      text(" end {a} $5 \\ ${y}$"),
    ];
    const view = makeView("before\n");
    views.push(view);
    insertParts(view, parts, "inline", { from: 7, to: 7 });
    const expected = "before\nStart 2024 | ${x}$\\ | ${x}$\\ end {a} $5 \\ ${y}$";
    expect(docText(view)).toBe(expected);
    expect(selectedTexts(view)).toEqual(["2024"]);
    // Typing replaces the first (digit-named) field only.
    view.dispatch(view.state.replaceSelection("1999"));
    expect(docText(view)).toContain("Start 1999 |");
    expect(docText(view)).toContain("${x}$\\ | ${x}$\\");
  });

  it("types the same field once and fills both places; Tab, Shift-Tab, Esc walk the fields", () => {
    const parts: BlockPart[] = [
      field("Name", null, "⟦Name⟧"),
      text(" served as "),
      field("Designation", "Assistant Teacher", "Assistant Teacher"),
      text(" from "),
      field("Name", null, "⟦Name⟧"),
      text("."),
    ];
    const view = makeView("");
    views.push(view);
    insertParts(view, parts, "inline");
    expect(view.state.field(fieldSessionField)?.groups.map((g) => g.name)).toEqual(["Name", "Designation"]);
    expect(selectedTexts(view)).toEqual(["⟦Name⟧", "⟦Name⟧"]);

    view.dispatch(view.state.replaceSelection("Anna Weber"));
    expect(docText(view)).toBe("Anna Weber served as Assistant Teacher from Anna Weber.");
    // Both linked places now carry the typed text; the two cursors sit at their ends.
    expect(view.state.selection.ranges.map((r) => r.empty)).toEqual([true, true]);

    expect(stepField(view, 1)).toBe(true);
    expect(selectedTexts(view)).toEqual(["Assistant Teacher"]);
    expect(view.state.field(fieldSessionField)?.active).toBe(1);
    expect(stepField(view, -1)).toBe(true);
    expect(selectedTexts(view)).toEqual(["Anna Weber", "Anna Weber"]);

    expect(endFieldSession(view)).toBe(true);
    expect(view.state.field(fieldSessionField)).toBeNull();
    expect(view.state.selection.main.empty).toBe(true);
    expect(view.state.selection.main.head).toBe(docText(view).length - 1);
  });

  it("Tab after the last field leaves it; a block without fields puts the cursor behind it", () => {
    const two: BlockPart[] = [field("A", null, "⟦A⟧"), text(" and "), field("B", null, "⟦B⟧")];
    const view = makeView("");
    views.push(view);
    insertParts(view, two, "inline");
    stepField(view, 1);
    expect(stepField(view, 1)).toBe(true);
    expect(view.state.field(fieldSessionField)).toBeNull();
    expect(view.state.selection.main.head).toBe(docText(view).length);

    const plain = makeView("x");
    views.push(plain);
    insertParts(plain, [text("block")], "inline");
    expect(docText(plain)).toBe("xblock");
    expect(plain.state.field(fieldSessionField)).toBeNull();
    expect(plain.state.selection.main.head).toBe(6);
  });

  it("an emptied field stays in the walk, and neighbouring fields don't grow into each other", () => {
    const view = makeView("");
    views.push(view);
    insertParts(view, [field("First", null, "⟦First⟧"), field("Last", null, "⟦Last⟧")], "inline");
    // Backspace over the selected field, then typing.
    view.dispatch({ ...view.state.replaceSelection(""), userEvent: "delete.backward" });
    expect(view.state.field(fieldSessionField)).not.toBeNull();
    view.dispatch(view.state.replaceSelection("Anna"));
    expect(stepField(view, 1)).toBe(true);
    expect(selectedTexts(view)).toEqual(["⟦Last⟧"]);
    view.dispatch(view.state.replaceSelection(" Weber"));
    expect(docText(view)).toBe("Anna Weber");
    expect(stepField(view, -1)).toBe(true);
    expect(selectedTexts(view)).toEqual(["Anna"]);
  });

  it("one undo removes the whole block, also after Tab was used", () => {
    const parts: BlockPart[] = [field("Name", null, "⟦Name⟧"), text(" served as "), field("Role", null, "⟦Role⟧")];
    const view = makeView("Intro.\n\n");
    views.push(view);
    insertParts(view, parts, "inline", { from: 8, to: 8 });
    expect(docText(view)).toBe("Intro.\n\n⟦Name⟧ served as ⟦Role⟧");
    stepField(view, 1);
    expect(undo(view)).toBe(true);
    expect(docText(view)).toBe("Intro.\n\n");
    expect(view.state.field(fieldSessionField)).toBeNull();
  });

  it("a field with an escaped name counts as empty until it is filled", () => {
    const view = makeView("");
    insertParts(view, [text("Staff "), field("employee_id", null, String.raw`⟦employee\_id⟧`), text(".")], "inline");
    expect(view.state.field(fieldSessionField)!.groups[0]!.marker).toBe(String.raw`⟦employee\_id⟧`);
    expect(fieldStatus().empty).toBe(1);
    view.dispatch(view.state.replaceSelection("4711"));
    expect(docText(view)).toBe("Staff 4711.");
    expect(fieldStatus().empty).toBe(0);
    view.destroy();
  });

  it("counts empty fields for the status pill while filling", async () => {
    mockCommands({
      blocks_text_markers: (args) => {
        const text = args.text as string;
        const out: { name: string; from: number; to: number }[] = [];
        for (const name of ["Designation", "Service period"]) {
          const marker = `⟦${name}⟧`;
          const at = text.indexOf(marker);
          if (at >= 0) out.push({ name, from: at, to: at + marker.length });
        }
        return out;
      },
    });
    const parts: BlockPart[] = [
      field("Name", null, "⟦Name⟧"),
      text(" as "),
      field("Designation", "Assistant Teacher", "Assistant Teacher"),
      text(" from "),
      field("Service period", null, "⟦Service period⟧"),
    ];
    const view = makeView("");
    views.push(view);
    insertParts(view, parts, "inline");
    expect(fieldStatus()).toEqual({ empty: 2, filling: true });
    view.dispatch(view.state.replaceSelection("Anna Weber"));
    expect(fieldStatus()).toEqual({ empty: 1, filling: true });
    stepField(view, 1);
    stepField(view, 1);
    stepField(view, 1);
    expect(fieldStatus().filling).toBe(false);
    // Service period is still an empty marker in the text: the Rust rule reports it.
    await new Promise((r) => setTimeout(r, 20));
    expect(fieldStatus().empty).toBe(1);
  });

  it("walks fields with real Tab, Shift-Tab and Escape keys", () => {
    const parts: BlockPart[] = [field("Name", null, "⟦Name⟧"), text(" as "), field("Role", null, "⟦Role⟧")];
    const view = makeView("");
    views.push(view);
    insertParts(view, parts, "inline");
    const press = (key: string, shiftKey = false) =>
      view.contentDOM.dispatchEvent(new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true }));
    press("Tab");
    expect(selectedTexts(view)).toEqual(["⟦Role⟧"]);
    press("Tab", true);
    expect(selectedTexts(view)).toEqual(["⟦Name⟧"]);
    press("Escape");
    expect(view.state.field(fieldSessionField)).toBeNull();
  });

  it("blocks_render drives insertBlockIntoView: parts go in at the cursor", async () => {
    let got: unknown;
    mockCommands({
      blocks_render: (args) => {
        got = args;
        return {
          placement: "own-lines",
          parts: [text("A ⟦Name⟧ B")],
          text: "A ⟦Name⟧ B",
        };
      },
      blocks_text_markers: () => [],
    });
    const view = makeView("Intro.\n", 7);
    document.body.append(view.dom);
    views.push(view);
    const res = await insertBlockIntoView(view, "p1", "main.typ", "b1");
    expect(res).toEqual({ ok: true });
    expect(got).toEqual({ request: { block_id: "b1", project_id: "p1", file: "main.typ", cursor: 7 } });
    expect(docText(view)).toBe("Intro.\n\nA ⟦Name⟧ B");
  });

  it("marks empty ⟦Name⟧ with the Rust placeholders rule and keeps amber after reload", async () => {
    mockCommands({
      blocks_text_markers: (args) => {
        expect(args.syntax).toBe("typst");
        return [{ name: "Name", from: 2, to: 8 }];
      },
    });
    const view = makeView("x ⟦Name⟧", 2);
    views.push(view);
    await new Promise((r) => setTimeout(r, 20));
    expect(view.dom.querySelectorAll(".tw-block-field-empty").length).toBe(1);
    expect(fieldStatus()).toEqual({ empty: 1, filling: false });
  });
});
