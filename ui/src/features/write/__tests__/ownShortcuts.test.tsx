import { EditorView } from "@codemirror/view";
import { undo } from "@codemirror/commands";
import { StateEffect, Transaction } from "@codemirror/state";
import { render } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { CompileEvent, DiagnosticDto } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { COMMANDS, COMMAND_BY_ID } from "~/shell/keyboardMap";
import { isMac } from "~/lib/platform";
import { pauseShortcuts, resetShortcutsForTests, setShortcut, resetShortcut } from "~/shell/shortcuts";
import { diagnosticsField } from "../intel/diagnostics/extension";
import { spellField } from "../intel/spell/extension";
import { setEditorNav } from "../seams";
import { setWriteSessionForTests } from "../session";
import { TypstEditor } from "../TypstEditor";
import { pressKey } from "./keyEvents";

vi.mock("../syntax", () => ({ typstSyntax: () => [] }));

const FLUSH = () => new Promise<void>((r) => setTimeout(r, 0));
const platform = isMac ? "mac" : "windows";
const FREE = "shift+f8";

beforeAll(() => {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
});

let pidSeq = 0;
const pids: string[] = [];

type Mounted = {
  view: EditorView;
  unmount: () => void;
  changes: () => number;
  txs: () => number;
  resetChanges: () => void;
  onDocChange: () => void;
  onTx: () => void;
  projectId: string;
};

function mountEditor(
  path: string,
  doc: string,
  opts: { diagnostics?: DiagnosticDto[]; spell?: boolean; initialSelection?: { anchor: number; head?: number } } = {},
): Mounted {
  const projectId = `pk${++pidSeq}`;
  pids.push(projectId);
  const text = doc;
  let rev = 1;
  let spellWords: Array<{ from: number; to: number; word: string }> = [];
  if (opts.spell) {
    const m = /\bteh\b/.exec(doc);
    if (m) spellWords = [{ from: m.index, to: m.index + 3, word: "teh" }];
  }
  mockCommands({
    doc_open: (a) => ({ path: a.path, text, rev, dirty: false, conflict: false }),
    doc_edit: () => ++rev,
    doc_save: () => null,
    doc_close: () => null,
    project_settings_get: () => ({ spell_languages: opts.spell ? ["en_US"] : [] }),
    spell_check: () => spellWords,
    engine_definition: () => ({ kind: "source", path: "other.typ", offset: 2, line: 1, col: 1 }),
    engine_complete: () => null,
    engine_tooltip: () => null,
    shortcuts_set: () => ({}),
    menu_set_shortcuts: () => null,
  });
  const compile: CompileEvent = {
    project_id: projectId,
    rev: 1,
    ok: true,
    duration_ms: 1,
    pages: [],
    diagnostics: opts.diagnostics ?? [],
    errors: 0,
    warnings: 0,
    stale: false,
    built_at: null,
  };
  setWriteSessionForTests(projectId, {
    projectId,
    info: () => ({ project_id: projectId, root: "", main: path, files: [], typst_version: "0.15.1", engine_installed: true, read_only: false, last_compile: null, ui_state: null }),
    error: () => null,
    compile: () => compile,
    status: () => "idle",
    packages: () => [],
    diagnostics: () => compile.diagnostics,
    reload: async () => {},
  });
  let view: EditorView | undefined;
  let changes = 0;
  let txs = 0;
  const r = render(() => (
    <TypstEditor
      projectId={projectId}
      path={path}
      onView={(v) => {
        view = v;
      }}
    />
  ));
  return {
    get view() {
      return view!;
    },
    unmount: () => r.unmount(),
    changes: () => changes,
    txs: () => txs,
    resetChanges: () => {
      changes = 0;
      txs = 0;
    },
    onDocChange: () => {
      changes++;
    },
    onTx: () => {
      txs++;
    },
    projectId,
  } as Mounted;
}

async function waitView(m: Mounted): Promise<EditorView> {
  await vi.waitFor(() => expect(m.view?.state.doc.toString()).toBeTruthy());
  const view = m.view;
  view.dispatch({
    effects: StateEffect.appendConfig.of(
      EditorView.updateListener.of((u) => {
        for (const tr of u.transactions) {
          m.onTx();
          if (tr.docChanged) m.onDocChange();
        }
      }),
    ),
  });
  return view;
}

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  setEditorNav(null);
  for (const p of pids.splice(0)) setWriteSessionForTests(p, null);
  vi.restoreAllMocks();
});

describe("editor shortcuts from the map", () => {
  const typstCases: Array<{ id: string; doc: string; sel: [number, number]; expected: string }> = [
    { id: "editor.bold", doc: "word", sel: [0, 4], expected: "*word*" },
    { id: "editor.italic", doc: "word", sel: [0, 4], expected: "_word_" },
    { id: "editor.comment", doc: "word", sel: [0, 4], expected: "// word" },
    { id: "editor.heading-1", doc: "word", sel: [0, 4], expected: "= word" },
    { id: "editor.heading-2", doc: "word", sel: [0, 4], expected: "== word" },
    { id: "editor.heading-3", doc: "word", sel: [0, 4], expected: "=== word" },
    { id: "editor.heading-4", doc: "word", sel: [0, 4], expected: "==== word" },
    { id: "editor.figure", doc: "#image(\"a.png\")", sel: [0, 15], expected: "#figure(\n  image(\"a.png\"),\n  caption: [],\n)" },
  ];

  const latexCases: Array<{ id: string; doc: string; sel: [number, number]; expected: string }> = [
    { id: "editor.bold", doc: "word", sel: [0, 4], expected: "\\textbf{word}" },
    { id: "editor.italic", doc: "word", sel: [0, 4], expected: "\\emph{word}" },
    { id: "editor.comment", doc: "word", sel: [0, 4], expected: "% word" },
    { id: "editor.heading-1", doc: "word", sel: [0, 4], expected: "\\section{word}" },
    { id: "editor.heading-2", doc: "word", sel: [0, 4], expected: "\\subsection{word}" },
    { id: "editor.heading-3", doc: "word", sel: [0, 4], expected: "\\subsubsection{word}" },
    { id: "editor.heading-4", doc: "word", sel: [0, 4], expected: "\\paragraph{word}" },
    {
      id: "editor.figure",
      doc: "image",
      sel: [0, 5],
      expected: "\\begin{figure}\n  \\centering\n  image\n  \\caption{}\n\\end{figure}",
    },
  ];

  for (const [label, path, cases] of [
    ["Typst", "chapters/03.typ", typstCases],
    ["LaTeX", "chapters/03.tex", latexCases],
  ] as const) {
    it(`${label}: new key runs once, old key does nothing, reset restores, undo still works`, async () => {
      const m = mountEditor(path, "word");
      const view = await waitView(m);
      for (const c of cases) {
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: c.doc },
          selection: { anchor: c.sel[0], head: c.sel[1] },
          annotations: Transaction.addToHistory.of(false),
        });
        await setShortcut(c.id, FREE);
        m.resetChanges();
        const fresh = pressKey(view.contentDOM, FREE);
        expect(fresh.defaultPrevented, `${c.id} new`).toBe(true);
        expect(view.state.doc.toString(), `${c.id} new doc`).toBe(c.expected);
        expect(m.changes(), `${c.id} runs once`).toBe(1);
        // Old standard key changes neither text nor selection.
        const oldKey = COMMAND_BY_ID.get(c.id)!.defaults[platform]![0]!;
        const before = view.state.selection.main;
        m.resetChanges();
        const old = pressKey(view.contentDOM, oldKey);
        expect(old.defaultPrevented, `${c.id} old dead`).toBe(false);
        expect(view.state.doc.toString(), `${c.id} old doc`).toBe(c.expected);
        expect(view.state.selection.main.anchor, `${c.id} old anchor`).toBe(before.anchor);
        expect(view.state.selection.main.head, `${c.id} old head`).toBe(before.head);
        // Undo returns to the text before the key change.
        expect(undo(view)).toBe(true);
        expect(view.state.doc.toString(), `${c.id} undo`).toBe(c.doc);
        // Reset brings the old key back.
        await resetShortcut(c.id);
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: c.doc },
          selection: { anchor: c.sel[0], head: c.sel[1] },
          annotations: Transaction.addToHistory.of(false),
        });
        m.resetChanges();
        pressKey(view.contentDOM, oldKey);
        expect(view.state.doc.toString(), `${c.id} reset old`).toBe(c.expected);
        expect(m.changes(), `${c.id} reset runs once`).toBe(1);
      }
      m.unmount();
    });
  }

  it("paused shortcuts (recording) run no editor command", async () => {
    const m = mountEditor("chapters/03.typ", "word");
    const view = await waitView(m);
    view.dispatch({ selection: { anchor: 0, head: 4 } });
    const resume = pauseShortcuts();
    const e = pressKey(view.contentDOM, "mod+b");
    expect(e.defaultPrevented).toBe(false);
    expect(view.state.doc.toString()).toBe("word");
    resume();
    pressKey(view.contentDOM, "mod+b");
    expect(view.state.doc.toString()).toBe("*word*");
    m.unmount();
  });

  it("typing before a changed key can still be undone (Typst and LaTeX)", async () => {
    for (const path of ["chapters/03.typ", "chapters/03.tex"]) {
      const m = mountEditor(path, "hello");
      const view = await waitView(m);
      view.dispatch({ changes: { from: 5, insert: "!" }, userEvent: "input.type" });
      expect(view.state.doc.toString()).toBe("hello!");
      await setShortcut("editor.bold", "mod+alt+b");
      expect(undo(view)).toBe(true);
      expect(view.state.doc.toString(), path).toBe("hello");
      await resetShortcut("editor.bold");
      m.unmount();
    }
  });

  it("old standard key is dead for every changeable command that runs in the editor (Mac)", async () => {
    const m = mountEditor("chapters/03.typ", "hello world");
    const view = await waitView(m);
    const inEditor = COMMANDS.filter((c) => !c.locked && (c.place === "editor" || c.place === "everywhere"));
    for (const cmd of inEditor) {
      await setShortcut(cmd.id, FREE);
      for (const oldKey of cmd.defaults[platform] ?? []) {
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: "hello world" },
          selection: { anchor: 2, head: 5 },
          annotations: Transaction.addToHistory.of(false),
        });
        const before = view.state.selection.main;
        m.resetChanges();
        const e = pressKey(view.contentDOM, oldKey);
        expect(e.defaultPrevented, `${cmd.id} old ${oldKey} prevented`).toBe(false);
        expect(view.state.doc.toString(), `${cmd.id} old ${oldKey} doc`).toBe("hello world");
        expect(view.state.selection.main.anchor, `${cmd.id} old ${oldKey} anchor`).toBe(before.anchor);
        expect(view.state.selection.main.head, `${cmd.id} old ${oldKey} head`).toBe(before.head);
        expect(m.txs(), `${cmd.id} old ${oldKey} tx`).toBe(0);
      }
      await resetShortcut(cmd.id);
    }
    m.unmount();
  });

  const fixDiag = (path: string): DiagnosticDto => ({
    id: "d1",
    severity: "error",
    title: "bad is not a word",
    body: null,
    suggestion: "good",
    message: "bad",
    hints: [],
    path,
    from: 0,
    to: 3,
    line: 1,
    col: 1,
    fixes: [{ title: "Fix", edits: [{ path, from: 0, to: 3, insert: "good" }], action: null }],
  });

  for (const path of ["chapters/03.typ", "chapters/03.tex"]) {
    it(`${path.endsWith(".typ") ? "Typst" : "LaTeX"}: quick fix follows the map, old key dead, undo works`, async () => {
      const m = mountEditor(path, "bad word", { diagnostics: [fixDiag(path)] });
      const view = await waitView(m);
      await vi.waitFor(() => expect(view.state.field(diagnosticsField, false)?.entries.length).toBe(1));
      view.dispatch({ selection: { anchor: 1 }, annotations: Transaction.addToHistory.of(false) });
      await setShortcut("editor.quick-fix", FREE);
      m.resetChanges();
      const fresh = pressKey(view.contentDOM, FREE);
      expect(fresh.defaultPrevented).toBe(true);
      expect(view.state.doc.toString()).toBe("good word");
      expect(m.changes()).toBe(1);
      const before = view.state.selection.main;
      m.resetChanges();
      const old = pressKey(view.contentDOM, COMMAND_BY_ID.get("editor.quick-fix")!.defaults[platform]![0]!);
      expect(old.defaultPrevented).toBe(false);
      expect(view.state.doc.toString()).toBe("good word");
      expect(view.state.selection.main.anchor).toBe(before.anchor);
      expect(view.state.selection.main.head).toBe(before.head);
      expect(m.changes()).toBe(0);
      expect(undo(view)).toBe(true);
      expect(view.state.doc.toString()).toBe("bad word");
      await resetShortcut("editor.quick-fix");
      view.dispatch({ selection: { anchor: 1 }, annotations: Transaction.addToHistory.of(false) });
      m.resetChanges();
      pressKey(view.contentDOM, "mod+.");
      expect(view.state.doc.toString()).toBe("good word");
      expect(m.changes()).toBe(1);
      m.unmount();
    });

    it(`${path.endsWith(".typ") ? "Typst" : "LaTeX"}: go to definition follows the map`, async () => {
      const open = vi.fn();
      setEditorNav({ open });
      const m = mountEditor(path, "see figure here");
      const view = await waitView(m);
      view.dispatch({ selection: { anchor: 4 }, annotations: Transaction.addToHistory.of(false) });
      await setShortcut("editor.definition", FREE);
      pressKey(view.contentDOM, FREE);
      await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
      expect(open).toHaveBeenCalledWith({ path: "other.typ", offset: 2, flash: true });
      const old = pressKey(view.contentDOM, COMMAND_BY_ID.get("editor.definition")!.defaults[platform]![0]!);
      expect(old.defaultPrevented).toBe(false);
      await flushWrites();
      expect(open).toHaveBeenCalledTimes(1);
      await resetShortcut("editor.definition");
      pressKey(view.contentDOM, "f12");
      await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(2));
      m.unmount();
    });
  }

  it("Typst: spelling follows the map, old key dead, reset restores", async () => {
    if (typeof globalThis.requestAnimationFrame !== "function") {
      vi.stubGlobal("requestAnimationFrame", (fn: FrameRequestCallback) => setTimeout(() => fn(0), 0));
    }
    const m = mountEditor("chapters/03.typ", "teh cat", { spell: true });
    const view = await waitView(m);
    await vi.waitFor(() => expect(view.state.field(spellField).size).toBe(1), { timeout: 2000 });
    view.dispatch({ selection: { anchor: 1 }, annotations: Transaction.addToHistory.of(false) });
    await setShortcut("editor.spelling", FREE);
    m.resetChanges();
    pressKey(view.contentDOM, FREE);
    expect(view.state.selection.main.anchor).toBe(0);
    expect(view.state.selection.main.head).toBe(3);
    expect(m.txs()).toBe(1);
    // Old ⌘; does nothing now.
    view.dispatch({ selection: { anchor: 1 }, annotations: Transaction.addToHistory.of(false) });
    m.resetChanges();
    const old = pressKey(view.contentDOM, "mod+;");
    expect(old.defaultPrevented).toBe(false);
    expect(view.state.selection.main.anchor).toBe(1);
    expect(view.state.selection.main.head).toBe(1);
    expect(m.txs()).toBe(0);
    await resetShortcut("editor.spelling");
    m.resetChanges();
    pressKey(view.contentDOM, "mod+;");
    expect(view.state.selection.main.anchor).toBe(0);
    expect(view.state.selection.main.head).toBe(3);
    expect(m.txs()).toBe(1);
    m.unmount();
  });
});

async function flushWrites() {
  await FLUSH();
  await FLUSH();
}
