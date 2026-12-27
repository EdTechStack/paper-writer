import { EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { history, undo, undoDepth } from "@codemirror/commands";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { editorKeyBindings, editorKeySpec, editorKeys } from "../editorKeymap";
import { resetShortcutsForTests, setShortcut, SHORTCUTS } from "../shortcuts";

beforeEach(() => {
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  resetShortcutsForTests({});
});
afterEach(() => clearMocks());

describe("editor keys", () => {
  it("writes CodeMirror key specs from key text", () => {
    expect(editorKeySpec("mod+shift+e")).toBe("Mod-Shift-e");
    expect(editorKeySpec("mod+alt+1")).toBe("Mod-Alt-1");
    expect(editorKeySpec("alt+1")).toBe("Alt-1");
    expect(editorKeySpec("mod+[")).toBe("Mod-[");
    expect(editorKeySpec("mod+alt+\\")).toBe("Mod-Alt-\\");
    expect(editorKeySpec("f12")).toBe("F12");
    expect(editorKeySpec("ctrl+tab")).toBe("Ctrl-Tab");
    expect(editorKeySpec("alt+up")).toBe("Alt-ArrowUp");
    expect(editorKeySpec("nope+")).toBeNull();
  });

  it("builds only the commands of the place (or everywhere) that have handlers", () => {
    const handler = () => true;
    const editor = editorKeyBindings("editor", {
      "editor.bold": handler,
      "editor.italic": handler,
      "notes.bold": handler,
      "search.palette": handler,
    });
    expect(editor.map((b) => b.key).sort()).toEqual(["Mod-b", "Mod-i", "Mod-k"]);
    const notes = editorKeyBindings("notes", { "editor.bold": handler, "notes.bold": handler, "notes.italic": handler });
    expect(notes.map((b) => b.key).sort()).toEqual(["Mod-b", "Mod-i"]);
    // The same key can mean editor bold and notes bold.
    expect(editorKeyBindings("editor", { "editor.bold": handler })[0]!.key).toBe("Mod-b");
    expect(editorKeyBindings("notes", { "notes.bold": handler })[0]!.key).toBe("Mod-b");
    expect(editorKeyBindings("editor", { "notes.bold": handler })).toEqual([]);
  });

  it("follows shortcut changes in a compartment without losing undo history", async () => {
    const ran: string[] = [];
    const handlers = {
      "editor.bold": () => {
        ran.push("bold");
        return true;
      },
      "editor.italic": () => {
        ran.push("italic");
        return true;
      },
    };
    const parent = document.createElement("div");
    document.body.appendChild(parent);
    const view = new EditorView({
      parent,
      state: EditorState.create({ doc: "hello", extensions: [history(), editorKeys("editor", handlers)] }),
    });
    const keys = () => view.state.facet(keymap).flat().map((b) => b.key ?? "");
    expect(keys()).toContain("Mod-b");
    expect(keys()).toContain("Mod-i");

    // One user edit: history has something to keep.
    view.dispatch({ changes: { from: 5, insert: "!" } });
    expect(view.state.doc.toString()).toBe("hello!");
    expect(undoDepth(view.state)).toBeGreaterThan(0);
    const depth = undoDepth(view.state);

    await setShortcut("editor.bold", "mod+alt+b");
    expect(SHORTCUTS["editor.bold"]).toBe("⌥⌘B");
    expect(keys()).toContain("Mod-Alt-b");
    expect(keys()).not.toContain("Mod-b");
    expect(undoDepth(view.state)).toBe(depth);

    // The new key runs its handler; the old key no longer does.
    const binding = view.state.facet(keymap).flat().find((b) => b.key === "Mod-Alt-b")!;
    const run = binding.run as (v: EditorView) => boolean;
    expect(run(view)).toBe(true);
    expect(ran).toEqual(["bold"]);
    const old = view.state.facet(keymap).flat().find((b) => b.key === "Mod-b");
    expect(old).toBeUndefined();

    // Undo still reaches the edit made before the shortcut change.
    expect(undo({ state: view.state, dispatch: (tr) => view.dispatch(tr) })).toBe(true);
    expect(view.state.doc.toString()).toBe("hello");
    view.destroy();
    parent.remove();
  });
});
