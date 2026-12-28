import { EditorView } from "@codemirror/view";
import { StateEffect, Transaction } from "@codemirror/state";
import { undo } from "@codemirror/commands";
import { render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { pauseShortcuts, resetShortcutsForTests, resetShortcut, setShortcut, SHORTCUTS } from "~/shell/shortcuts";
import { FormatBar } from "../FormatBar";
import { NoteBody } from "../NoteBody";
import { NotesList } from "../NotesList";
import { pressKey } from "../../write/__tests__/keyEvents";

const FREE = "shift+f8";

beforeAll(() => {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
});

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  vi.restoreAllMocks();
});

function mountNote(body = "word") {
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  let view: EditorView | undefined;
  let txs = 0;
  const r = render(() => (
    <NoteBody
      doc={{ key: "n1", body, rev: 1 }}
      onChange={() => {}}
      onView={(v) => {
        view = v;
        if (!v) return;
        v.dispatch({
          effects: StateEffect.appendConfig.of(
            EditorView.updateListener.of((u) => {
              txs += u.transactions.length;
            }),
          ),
        });
      }}
    />
  ));
  return {
    r,
    view: () => view!,
    txs: () => txs,
    resetTxs: () => {
      txs = 0;
    },
  };
}

describe("note editor shortcuts", () => {
  for (const [id, marker] of [
    ["editor.bold", "**"],
    ["editor.italic", "*"],
  ] as const) {
    it(`${id}: follows the map, old key dead, reset restores, undo works`, async () => {
      const n = mountNote("word");
      const view = n.view();
      view.dispatch({ selection: { anchor: 0, head: 4 }, annotations: Transaction.addToHistory.of(false) });
      const oldKey = id === "editor.bold" ? "mod+b" : "mod+i";
      await setShortcut(id, FREE);
      n.resetTxs();
      pressKey(view.contentDOM, FREE);
      expect(view.state.doc.toString()).toBe(`${marker}word${marker}`);
      expect(n.txs()).toBe(1);
      const before = view.state.selection.main;
      n.resetTxs();
      const old = pressKey(view.contentDOM, oldKey);
      expect(old.defaultPrevented).toBe(false);
      expect(view.state.doc.toString()).toBe(`${marker}word${marker}`);
      expect(view.state.selection.main.anchor).toBe(before.anchor);
      expect(view.state.selection.main.head).toBe(before.head);
      expect(n.txs()).toBe(0);
      expect(undo(view)).toBe(true);
      expect(view.state.doc.toString()).toBe("word");
      await resetShortcut(id);
      view.dispatch({ selection: { anchor: 0, head: 4 }, annotations: Transaction.addToHistory.of(false) });
      n.resetTxs();
      pressKey(view.contentDOM, oldKey);
      expect(view.state.doc.toString()).toBe(`${marker}word${marker}`);
      expect(n.txs()).toBe(1);
      n.r.unmount();
    });
  }

  it("an editor command notes do not have does nothing in notes", async () => {
    const n = mountNote("word");
    const view = n.view();
    view.dispatch({ selection: { anchor: 0, head: 4 }, annotations: Transaction.addToHistory.of(false) });
    // Mod+/ (comment) is stock in CodeMirror but notes have no comment command.
    n.resetTxs();
    const stock = pressKey(view.contentDOM, "mod+/");
    expect(stock.defaultPrevented).toBe(false);
    expect(view.state.doc.toString()).toBe("word");
    expect(n.txs()).toBe(0);
    // A key the user gives to that editor command also does nothing in notes.
    await setShortcut("editor.comment", FREE);
    n.resetTxs();
    const e = pressKey(view.contentDOM, FREE);
    expect(e.defaultPrevented).toBe(false);
    expect(view.state.doc.toString()).toBe("word");
    expect(n.txs()).toBe(0);
    await resetShortcut("editor.comment");
    n.r.unmount();
  });

  it("paused shortcuts run no note command", async () => {
    const n = mountNote("word");
    const view = n.view();
    view.dispatch({ selection: { anchor: 0, head: 4 }, annotations: Transaction.addToHistory.of(false) });
    const resume = pauseShortcuts();
    expect(pressKey(view.contentDOM, "mod+b").defaultPrevented).toBe(false);
    expect(view.state.doc.toString()).toBe("word");
    resume();
    pressKey(view.contentDOM, "mod+b");
    expect(view.state.doc.toString()).toBe("**word**");
    n.r.unmount();
  });

  it("format bar hints follow the store and disappear with no key", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    render(() => <FormatBar view={() => undefined} />);
    const bold = () => screen.getByRole("button", { name: /Bold/ });
    expect(bold().getAttribute("title")).toBe(`Bold (${SHORTCUTS["editor.bold"]})`);
    await setShortcut("editor.bold", "mod+shift+b");
    expect(bold().getAttribute("title")).toBe(`Bold (${SHORTCUTS["editor.bold"]})`);
    expect(bold().getAttribute("title")).not.toContain(SHORTCUTS["editor.italic"]!);
    await setShortcut("editor.bold", []);
    expect(bold().getAttribute("title")).toBe("Bold");
    await resetShortcut("editor.bold");
  });

  it("empty notes hint names reader.note from the store and drops it without a key", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const props = {
      title: "Notes",
      subtitle: "",
      onNew: () => {},
      search: "",
      onSearch: () => {},
      searchPlaceholder: "Search notes",
      filter: "all" as const,
      onFilter: () => {},
      counts: { all: 0, on_papers: 0, ideas: 0, supervisor: 0, linked_to_papers: 0, this_chapter: 0 },
      sort: "recent" as const,
      onSort: () => {},
      items: [],
      selected: null,
      onSelect: () => {},
      loading: false,
    };
    render(() => <NotesList {...props} />);
    expect(screen.getByText(/select text in a paper and press N/)).toBeTruthy();
    await setShortcut("reader.note", "mod+alt+shift+n");
    expect(screen.getByText(new RegExp(`select text in a paper and press ${SHORTCUTS["reader.note"]!.replace(/[+]/g, "\\+")}`))).toBeTruthy();
    await setShortcut("reader.note", []);
    const plain = screen.getByText(/No notes yet/).textContent ?? "";
    expect(plain).toBe("No notes yet. Write down what a paper means for your thesis, or select text in a paper.");
    await resetShortcut("reader.note");
  });
});
