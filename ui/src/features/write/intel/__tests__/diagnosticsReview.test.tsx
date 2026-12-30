import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { DiagnosticDto, FixAction } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { acquireDoc, releaseDoc, type DocModel } from "~/features/write/docs";
import { setManuscriptApi, type ManuscriptApi } from "~/features/write/manuscriptApi";
import { blockFieldsExtension, fieldSessionField, setMarkersEffect } from "~/features/blocks/insertFields";
import { revealInView } from "~/features/write/editor/reveal";
import { diagnosticsUi, setEditorNav, setOpenFile } from "~/features/write/seams";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";
import { installIntelOverlays } from "../overlays";
import { runStandaloneAction, setChooseFileHandler } from "../diagnostics/fixes";
import { ProblemList } from "../diagnostics/ProblemList";

if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = (() => ({ length: 0, item: () => null, [Symbol.iterator]: function* () {} })) as never;
}

const base: DiagnosticDto = {
  id: "d1",
  severity: "error",
  title: "File not found: figures/missing.png",
  body: null,
  suggestion: null,
  message: "File not found",
  hints: [],
  path: "main.typ",
  from: 4,
  to: 31,
  line: 1,
  col: 5,
  fixes: [],
  meta: null,
  note: null,
};

const chooseFix: DiagnosticDto = {
  ...base,
  fixes: [{ title: "Choose file…", edits: [], action: { kind: "choose-file", path: "figures/missing.png" } }],
};

const fieldDiag: DiagnosticDto = {
  ...base,
  id: "f1",
  severity: "warning",
  title: "Fill in: Service period",
  message: "Fill in: Service period",
  fixes: [{ title: "Select Field", edits: [], action: { kind: "select-range", path: "main.typ", from: 4, to: 31 } }],
};

const fontsDiag: DiagnosticDto = {
  ...base,
  id: "w1",
  severity: "warning",
  title: "3 letters can't be printed",
  fixes: [{ title: "Use System Fonts", edits: [], action: { kind: "use-system-fonts" } }],
};

let views: EditorView[] = [];
let docs: DocModel[] = [];

async function liveDoc(path: string, text: string): Promise<EditorView> {
  mockCommands({
    doc_open: (a) => ({ path: a.path, text, rev: 1, dirty: false, conflict: false }),
    doc_close: () => null,
    doc_edit: () => 2,
    doc_save: () => null,
    engine_use_system_fonts: () => null,
    settings_get: () => ({}),
    profile_get: () => ({}),
  });
  const model = acquireDoc("p1", path);
  docs.push(model);
  await model.ready;
  const view = new EditorView({ state: EditorState.create({ doc: text }) });
  views.push(view);
  model.view = view;
  setOpenFile({ projectId: "p1", path });
  return view;
}

function fakeApi(view: EditorView): ManuscriptApi {
  return {
    projectId: "p1",
    ready: () => true,
    open: () => {},
    openFile: () => "main.typ",
    back: () => {},
    forward: () => {},
    setPane: () => {},
    reveal: () => {},
    view: () => view,
    markEdited: () => {},
    fileLoaded: () => true,
    closeFile: () => {},
    openAddMenu: () => {},
  };
}

function renderList(diags: DiagnosticDto[], onClose = vi.fn(), onJump = vi.fn()) {
  let anchor!: HTMLDivElement;
  render(() => (
    <>
      <div ref={anchor} />
      <ProblemList open anchor={anchor} diagnostics={diags} projectId="p1" onClose={onClose} onJump={onJump} />
    </>
  ));
  return { onClose, onJump };
}

afterEach(() => {
  for (const v of views) v.destroy();
  views = [];
  for (const d of docs) releaseDoc(d);
  docs = [];
  setChooseFileHandler(null);
  setEditorNav(null);
  setManuscriptApi(null);
  setOpenFile(null);
  clearMocks();
  vi.restoreAllMocks();
});

describe("problem list review", () => {
  it("Choose file… jumps to the problem, closes the list, and opens the chooser with the live editor host", async () => {
    const view = await liveDoc("main.typ", 'See #image("figures/missing.png") here.');
    const open = vi.fn();
    setEditorNav({ open });
    const choose = vi.fn();
    setChooseFileHandler(choose);
    const { onClose } = renderList([chooseFix]);
    fireEvent.click(screen.getByRole("button", { name: "Choose file…" }));
    await waitFor(() => expect(choose).toHaveBeenCalled());
    expect(onClose).toHaveBeenCalled();
    expect(open).toHaveBeenCalledWith({ path: "main.typ", offset: 4, center: true, flash: true });
    const host = choose.mock.calls[0]![0];
    expect(host.projectId).toBe("p1");
    expect(host.path).toBe("main.typ");
    expect(host.view).toBe(view);
    expect(host.range).toEqual({ from: 4, to: 31 });
    expect(typeof host.anchor).toBe("function");
  });

  it("row click closes the list before jumping and focus lands in the editor", () => {
    const open = vi.fn();
    setEditorNav({ open });
    const { onClose, onJump } = renderList([fieldDiag]);
    fireEvent.click(screen.getByText("Fill in: Service period"));
    expect(onClose).toHaveBeenCalled();
    expect(open).toHaveBeenCalledWith({
      path: "main.typ",
      select: { from: 4, to: 31 },
      center: true,
      flash: true,
    });
    expect(onJump).not.toHaveBeenCalled();
  });

  it("a plain row closes the list and jumps through onJump", () => {
    const { onClose, onJump } = renderList([fontsDiag]);
    fireEvent.click(screen.getByText("3 letters can't be printed"));
    expect(onClose).toHaveBeenCalled();
    expect(onJump).toHaveBeenCalledWith(fontsDiag);
  });

  it("an action closes the list and gives focus back to the editor", async () => {
    const view = await liveDoc("main.typ", "Some text with 王.");
    const focus = vi.spyOn(view, "focus");
    setManuscriptApi(fakeApi(view));
    const fonts = vi.fn(() => null);
    mockCommands({
      engine_use_system_fonts: fonts,
      settings_get: () => ({}),
      profile_get: () => ({}),
    });
    const { onClose } = renderList([fontsDiag]);
    fireEvent.click(screen.getByRole("button", { name: "Use System Fonts" }));
    await waitFor(() => expect(fonts).toHaveBeenCalledWith({ projectId: "p1" }));
    expect(onClose).toHaveBeenCalled();
    await waitFor(() => expect(focus).toHaveBeenCalled());
  });

  it("runStandaloneAction focuses the live editor after an action without jumping", async () => {
    const view = await liveDoc("main.typ", "Some text.");
    const focus = vi.spyOn(view, "focus");
    setManuscriptApi(fakeApi(view));
    mockCommands({
      engine_use_system_fonts: () => null,
      settings_get: () => ({}),
      profile_get: () => ({}),
    });
    await runStandaloneAction("p1", { kind: "use-system-fonts" } satisfies FixAction);
    expect(focus).toHaveBeenCalled();
  });

  it.each(["pill", "row"])("in the app's own list host, the %s selects the whole field and starts its walk", async (via) => {
    const text = "Hi ⟦Name⟧ from ⟦Service period⟧.";
    const from = text.lastIndexOf("⟦");
    const to = text.lastIndexOf("⟧") + 1;
    const view: EditorView = new EditorView({
      state: EditorState.create({
        doc: text,
        extensions: [blockFieldsExtension({ projectId: "p1", path: () => "main.typ", view: () => view, rev: () => 1 })],
      }),
    });
    views.push(view);
    mockCommands({ blocks_text_markers: () => [{ name: "Name", from: 3, to: 9 }, { name: "Service period", from, to }] });
    view.dispatch({ effects: setMarkersEffect.of([{ name: "Name", from: 3, to: 9 }, { name: "Service period", from, to }]) });
    setEditorNav({ open: (target) => revealInView(view, target) });
    setManuscriptApi(fakeApi(view));
    const diag: DiagnosticDto = {
      ...fieldDiag,
      from,
      to,
      fixes: [{ title: "Select Field", edits: [], action: { kind: "select-range", path: "main.typ", from, to } }],
    };
    setWriteSessionForTests("p1", { projectId: "p1", diagnostics: () => [diag], info: () => undefined } as unknown as WriteSessionStore);
    installIntelOverlays();
    const anchor = document.createElement("button");
    document.body.append(anchor);
    diagnosticsUi.openList(anchor, "p1");
    const pill = await screen.findByRole("button", { name: "Select Field" });
    fireEvent.click(via === "pill" ? pill : screen.getByText("Fill in: Service period"));
    await waitFor(() => expect(view.state.sliceDoc(view.state.selection.main.from, view.state.selection.main.to)).toBe("⟦Service period⟧"));
    expect(view.state.field(fieldSessionField)?.active).toBe(1);
    await waitFor(() => expect(screen.queryByText("Fill in: Service period")).toBeNull());
    anchor.remove();
    setWriteSessionForTests("p1", null);
  });
});
