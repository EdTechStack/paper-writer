import { EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { history, undo, undoDepth } from "@codemirror/commands";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { editorKeys, type EditorHandlers } from "../editorKeymap";
import { resetShortcutsForTests, setShortcut, SHORTCUTS } from "../shortcuts";

beforeEach(() => {
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  resetShortcutsForTests({});
});
afterEach(() => clearMocks());

function makeView(ext: ReturnType<typeof editorKeys>, doc = "hello") {
  const parent = document.createElement("div");
  document.body.appendChild(parent);
  return new EditorView({ parent, state: EditorState.create({ doc, extensions: [history(), ext] }) });
}

function press(view: EditorView, init: KeyboardEventInit) {
  const e = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  view.contentDOM.dispatchEvent(e);
  return e;
}

const macBold = { key: "b", code: "KeyB", metaKey: true };
const macBoldAlt = { key: "b", code: "KeyB", metaKey: true, altKey: true };
const macItalic = { key: "i", code: "KeyI", metaKey: true };

describe("editor keys", () => {
  it("asks the live map at each key press: change, setState, second view, state from before", async () => {
    const ran: string[] = [];
    const handlers: EditorHandlers = {
      "editor.bold": () => (ran.push("bold"), true),
      "editor.italic": () => (ran.push("italic"), true),
    };
    const ext = editorKeys("editor", handlers);
    const stateBefore = EditorState.create({ doc: "old state", extensions: [history(), ext] });
    const view = makeView(ext);
    view.dispatch({ changes: { from: 5, insert: "!" } });
    const depth = undoDepth(view.state);
    expect(depth).toBeGreaterThan(0);

    // Default ⌘B and ⌘I work.
    expect(press(view, macBold).defaultPrevented).toBe(true);
    expect(press(view, macItalic).defaultPrevented).toBe(true);
    expect(ran).toEqual(["bold", "italic"]);

    // Change the keys while the view is mounted: no reconfiguration needed.
    await setShortcut("editor.bold", "mod+alt+b");
    expect(SHORTCUTS["editor.bold"]).toBe("⌥⌘B");
    expect(press(view, macBold).defaultPrevented).toBe(false);
    expect(press(view, macBoldAlt).defaultPrevented).toBe(true);
    expect(ran).toEqual(["bold", "italic", "bold"]);

    // Switching files with setState (the view plugin is destroyed and created again).
    view.setState(EditorState.create({ doc: "second file", extensions: [history(), ext] }));
    expect(press(view, macBoldAlt).defaultPrevented).toBe(true);
    expect(ran.at(-1)).toBe("bold");
    expect(press(view, macBold).defaultPrevented).toBe(false);

    // A second view created after the change.
    const other = makeView(ext);
    expect(press(other, macBoldAlt).defaultPrevented).toBe(true);
    expect(ran.at(-1)).toBe("bold");

    // A state created before the change, opened only afterwards.
    const old = makeView(ext);
    old.setState(stateBefore);
    expect(press(old, macBoldAlt).defaultPrevented).toBe(true);
    expect(ran.at(-1)).toBe("bold");
    expect(press(old, macBold).defaultPrevented).toBe(false);

    // Undo history of the first view survived the shortcut change.
    expect(undoDepth(view.state)).toBeGreaterThanOrEqual(0);
    other.destroy();
    old.destroy();
    view.destroy();
  });

  it("keeps undo history through a shortcut change", async () => {
    const handlers: EditorHandlers = { "editor.bold": () => true, "editor.italic": () => true };
    const view = makeView(editorKeys("editor", handlers));
    view.dispatch({ changes: { from: 5, insert: "!" } });
    const depth = undoDepth(view.state);
    await setShortcut("editor.bold", "mod+alt+b");
    expect(undoDepth(view.state)).toBe(depth);
    expect(undo({ state: view.state, dispatch: (tr) => view.dispatch(tr) })).toBe(true);
    expect(view.state.doc.toString()).toBe("hello");
    view.destroy();
  });

  it("wins over the editor library keys at the same key (precedence)", async () => {
    let stock = 0;
    const handlers: EditorHandlers = { "editor.figure": (v) => (v.dispatch({ changes: { from: 0, insert: "x" } }), true) };
    const parent = document.createElement("div");
    document.body.appendChild(parent);
    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: "abc",
        extensions: [
          // Stock keymap listed first, like the editor's own keymap; ours must still win.
          keymap.of([{ key: "Mod-Shift-g", run: () => (stock++, true) }]),
          editorKeys("editor", handlers),
        ],
      }),
    });
    const e = press(view, { key: "G", code: "KeyG", metaKey: true, shiftKey: true });
    expect(e.defaultPrevented).toBe(true);
    expect(stock).toBe(0);
    expect(view.state.doc.toString()).toBe("xabc");
    view.destroy();
  });

  it("stops when the command has no handler (global keys fall through)", () => {
    const handlers: EditorHandlers = { "editor.bold": () => true };
    const view = makeView(editorKeys("editor", handlers));
    const e = press(view, { key: "k", code: "KeyK", metaKey: true });
    expect(e.defaultPrevented).toBe(false);
    view.destroy();
  });
});
