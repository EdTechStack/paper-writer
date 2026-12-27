import { afterEach, describe, expect, it, vi } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";

const FREE = "shift+f8";

afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  clearMocks();
});

describe("editor shortcuts on Windows/Linux", () => {
  it("old standard key is dead for every changeable command that runs in the editor", async () => {
    vi.resetModules();
    vi.stubEnv("VITE_TW_PLATFORM", "windows");
    vi.stubGlobal("navigator", { ...navigator, platform: "Win32", userAgent: "Mozilla/5.0 (Windows NT 10.0)" });
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const [{ EditorState }, { EditorView }, { EditorSelection }, { COMMANDS }, { resetShortcutsForTests, setShortcut, resetShortcut, matchCommand }, { editorKeys }, { baseExtensions }, { pressKey }] =
      await Promise.all([
        import("@codemirror/state"),
        import("@codemirror/view"),
        import("@codemirror/state"),
        import("~/shell/keyboardMap"),
        import("~/shell/shortcuts"),
        import("~/shell/shortcuts"),
        import("../editor/setup"),
        import("./keyEvents"),
      ]);
    resetShortcutsForTests({});
    Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
    Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
    const commands = COMMANDS.filter((c) => !c.locked && (c.place === "editor" || c.place === "everywhere"));
    const ran: string[] = [];
    const handlers = Object.fromEntries(commands.map((c) => [c.id, () => (ran.push(c.id), true)]));
    const view = new EditorView({
      state: EditorState.create({
        doc: "hello world",
        selection: EditorSelection.range(2, 5),
        extensions: [baseExtensions(), editorKeys("editor", handlers)],
      }),
      parent: document.body,
    });
    for (const cmd of commands) {
      await setShortcut(cmd.id, FREE);
      // The new free key runs the command exactly once.
      ran.length = 0;
      const fresh = pressKey(view.contentDOM, FREE);
      expect(fresh.defaultPrevented, `${cmd.id} new`).toBe(true);
      expect(ran, `${cmd.id} new runs once`).toEqual([cmd.id]);
      for (const oldKey of cmd.defaults.windows ?? []) {
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: "hello world" },
          selection: { anchor: 2, head: 5 },
        });
        const before = view.state.selection.main;
        ran.length = 0;
        const e = pressKey(view.contentDOM, oldKey);
        expect(ran, `${cmd.id} old ${oldKey} handler`).toEqual([]);
        expect(matchCommand(e, "editor"), `${cmd.id} old ${oldKey} match`).toBeUndefined();
        expect(e.defaultPrevented, `${cmd.id} old ${oldKey} prevented`).toBe(false);
        expect(view.state.doc.toString(), `${cmd.id} old ${oldKey} doc`).toBe("hello world");
        expect(view.state.selection.main.anchor, `${cmd.id} old ${oldKey} anchor`).toBe(before.anchor);
        expect(view.state.selection.main.head, `${cmd.id} old ${oldKey} head`).toBe(before.head);
      }
      await resetShortcut(cmd.id);
      ran.length = 0;
      pressKey(view.contentDOM, FREE);
      expect(ran, `${cmd.id} reset new key dead`).toEqual([]);
    }
    view.destroy();
  });
});
