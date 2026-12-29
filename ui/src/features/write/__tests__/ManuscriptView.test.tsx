import { render, screen, waitFor, fireEvent, within } from "@solidjs/testing-library";
import { emit } from "@tauri-apps/api/event";
import { createSignal } from "solid-js";
import { motionIdle, setReducedMotionOverride, tapMotion } from "~/design/motion";
import type { CompileEvent, DocChange, EngineState, OutlineDto, WriteSession } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { toast } from "~/components";
import { Toolbar } from "~/shell/Toolbar";
import { projectNav } from "~/shell/projectNav";
import { dispatch } from "~/shell/actions";
import { setSidebarCollapsed, sidebarCollapsed } from "~/shell/ui";
import { setWriteSessionForTests, type WriteSessionStore } from "../session";
import ManuscriptView from "../ManuscriptView";
import { manuscriptApi } from "../manuscriptApi";
import { pendingBlockSheet, takeBlockSheetRequest } from "~/features/blocks/seams";
import { openInEditor } from "../nav";
import { openFile, registerFileViewer } from "../seams";
import { setPreviewWindowOpen } from "../previewWindow";

// The wasm parser is tested by the syntax slice; jsdom cannot fetch it.
vi.mock("../syntax", () => ({ typstSyntax: () => [] }));

// jsdom has no text layout; CodeMirror measures it when an editor scrolls to a target.
if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = (() => ({ length: 0, item: () => null, [Symbol.iterator]: function* () {} })) as never;
}

const PID = "p1";
const CH3 = "chapters/03-retrieval.typ";
const TEXT: Record<string, string> = {
  "main.typ": '#include "chapters/03-retrieval.typ"\n',
  [CH3]: '#import "../template.typ": *\n\n= Retrieval Strategies <ch:retrieval>\n\nLarge language models store knowledge.\n',
  "refs.bib": "@article{corrigan2024segmentlevel,\n  title = {Tessera},\n}\n",
};
const RENAMED = "chapters/03-renamed.typ";
TEXT[RENAMED] = TEXT[CH3]!;

const OUTLINE: OutlineDto = {
  total_words: 12480,
  parts_before: [],
  parts_after: [],
  top_level: 1,
  chapters: [
    { file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 2100, done: true, sections: [], missing: false },
    {
      file: CH3,
      title: "Retrieval Strategies",
      number: 2,
      target_words: 5000,
      words: 3412,
      done: false,
      sections: [{ title: "Sequence vs. token", level: 2, line: 11, offset: 80 }],
      missing: false,
    },
  ],
};

/** Issue 2 blob (tabs): migrates to "the active tab is the open file". */
const V1_UI_STATE = JSON.stringify({ tabs: ["main.typ", CH3], active: CH3, pane: "preview" });

function fakeSession(compile: CompileEvent | null, state: EngineState = "idle", uiState: string | null = V1_UI_STATE): WriteSessionStore {
  const info: WriteSession = {
    project_id: PID,
    root: "/tmp/p1",
    main: "main.typ",
    files: [
      { path: "main.typ", kind: "typ", chapter: false },
      { path: CH3, kind: "typ", chapter: true },
      { path: "refs.bib", kind: "bib", chapter: false },
      { path: "figures/arch.png", kind: "image", chapter: false },
    ],
    typst_version: "0.14.1",
    engine_installed: true,
    read_only: false,
    last_compile: compile,
    ui_state: uiState,
  };
  const [st] = createSignal(state);
  return {
    projectId: PID,
    info: () => info,
    error: () => null,
    compile: () => compile,
    status: st,
    packages: () => [],
    diagnostics: () => compile?.diagnostics ?? [],
    reload: async () => {},
  };
}

describe("Manuscript view", () => {
  let edits: Array<{ path: string; baseRev: number; changes: DocChange[] }>;
  let uiSaves: string[];
  beforeEach(() => {
    edits = [];
    uiSaves = [];
    mockCommands({
      doc_open: (a) => ({ path: a.path, text: TEXT[a.path as string] ?? "", rev: 1, dirty: false, conflict: false }),
      doc_edit: (a) => {
        edits.push(a as never);
        return (a.baseRev as number) + 1;
      },
      doc_save: () => null,
      doc_close: () => null,
      outline_get: () => OUTLINE,
      engine_document_info: () => ({ page_count: 1, headings: [], labels: [], figures: [], cited_keys: [], front_matter_pages: 0, body_words: 0 }),
      write_ui_state_set: (a) => {
        uiSaves.push(a.uiState as string);
        return null;
      },
      preview_window_is_open: () => false,
      files_open_default: () => null,
    });
  });
  afterEach(() => {
    clearMocks();
    setWriteSessionForTests(PID, null);
    setSidebarCollapsed(false);
    setReducedMotionOverride(null);
    tapMotion(null);
    vi.restoreAllMocks();
  });

  // "Go to First Field" on the Export page: the jump waits until the Manuscript is there.
  it.each(["ready", "late"] as const)("selects the target of a jump from another page (session %s)", async (when) => {
    const session = fakeSession(null);
    const [info, setInfo] = createSignal(when === "ready" ? session.info() : undefined);
    setWriteSessionForTests(PID, { ...session, info });
    const from = TEXT[CH3]!.indexOf("language");
    openInEditor({ path: CH3, select: { from, to: from + "language".length }, center: true, flash: true }, PID);
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    if (when === "late") {
      await new Promise((r) => setTimeout(r, 50));
      setInfo(session.info());
    }
    await waitFor(() => {
      const view = manuscriptApi()?.view();
      const sel = view?.state.selection.main;
      expect(view && sel && view.state.sliceDoc(sel.from, sel.to)).toBe("language");
      expect(view!.contentDOM.contains(document.activeElement)).toBe(true);
    });
  });

  it("migrates the tab state to one open file: document bar, heading, status bar and outline", async () => {
    setSidebarCollapsed(true);
    setWriteSessionForTests(PID, fakeSession({ project_id: PID, rev: 1, ok: true, duration_ms: 38, pages: [], diagnostics: [], errors: 0, warnings: 0, stale: false, built_at: null }));
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    const bar = await screen.findByRole("toolbar", { name: "Document" });
    await waitFor(() => expect(bar).toHaveTextContent("Chapter 2·Retrieval Strategies"));
    expect(screen.queryByRole("tab")).toBeNull();
    expect(screen.queryByRole("tablist")).toBeNull();
    expect(openFile()).toEqual({ projectId: PID, path: CH3 });
    expect(screen.getByRole("button", { name: "Back to previous file" })).toBeDisabled();
    const add = screen.getByRole("button", { name: "Add" });
    expect(add).toBeEnabled();
    expect(add).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(add);
    expect(add).toHaveAttribute("aria-expanded", "true");
    expect(await screen.findByRole("button", { name: "New Chapter" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Add Figure…" })).not.toHaveAttribute("aria-disabled");
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(add).toHaveAttribute("aria-expanded", "false"));
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Retrieval Strategies"));
    expect(screen.getByText("Compiled in 38 ms")).toBeInTheDocument();
    expect(screen.getByText("No errors")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("3,412 words")).toBeInTheDocument());
    await waitFor(() => expect(projectNav.outline.find((c) => c.current)?.sections).toEqual(["2.1 Sequence vs. token"]));
    // Word count toggles chapter ⇄ total.
    fireEvent.click(screen.getByText("3,412 words"));
    expect(screen.getByText(/12,480 words/)).toBeInTheDocument();
    // Toolbar subtitle is the chapter, never a file path (after the A4 ghost settles).
    await motionIdle();
    const toolbar = document.querySelector("[data-toolbar]")!;
    expect(toolbar).toHaveTextContent("Chapter 2");
    expect(toolbar).not.toHaveTextContent(".typ");
    expect(toolbar).not.toHaveTextContent("/");
    // Icon-only right-pane toggle group: Preview · Notes · Paper · Folder · Focus.
    const group = screen.getByRole("group", { name: "Right pane" });
    const toggles = within(group).getAllByRole("button");
    expect(toggles.map((r) => r.getAttribute("aria-label"))).toEqual(["Preview", "Notes", "Paper", "Folder", "Focus"]);
    expect(toggles.map((r) => r.getAttribute("aria-pressed"))).toEqual(["true", "false", "false", "false", "false"]);
    expect(group).not.toHaveTextContent(/Preview|Notes|Paper|Folder|Focus/);
    // Focus is writing only: while it is on, it is the only selected item.
    fireEvent.click(toggles[4]!);
    const after = within(screen.getByRole("group", { name: "Right pane" })).getAllByRole("button");
    expect(after.map((r) => r.getAttribute("aria-pressed"))).toEqual(["false", "false", "false", "false", "true"]);
    // Picking a pane leaves focus and shows that pane.
    fireEvent.click(after[1]!);
    const back = within(screen.getByRole("group", { name: "Right pane" })).getAllByRole("button");
    expect(back.map((r) => r.getAttribute("aria-pressed"))).toEqual(["false", "true", "false", "false", "false"]);
    expect(screen.getByRole("button", { name: "Export PDF" })).toBeInTheDocument();
  });

  it("steps back and forward through opened files (‹ ›, go.file-back / go.file-forward) and saves no tabs", async () => {
    setSidebarCollapsed(true);
    setWriteSessionForTests(PID, fakeSession(null));
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    const bar = await screen.findByRole("toolbar", { name: "Document" });
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));
    manuscriptApi()!.open("refs.bib");
    await waitFor(() => expect(bar).toHaveTextContent("refs.bib"));
    expect(bar).not.toHaveTextContent("Chapter");
    // Add Figure and the blocks need a .typ or .tex file.
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect(await screen.findByRole("button", { name: "Add Figure…" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Open a text file first")).toBeInTheDocument();
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(manuscriptApi()!.view()?.state.doc.toString()).toBe(TEXT["refs.bib"]));

    fireEvent.click(screen.getByRole("button", { name: "Back to previous file" }));
    await waitFor(() => expect(bar).toHaveTextContent("Retrieval Strategies"));
    expect(screen.getByRole("button", { name: "Back to previous file" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Forward to next file" })).toBeEnabled();

    dispatch("go.file-forward");
    await waitFor(() => expect(manuscriptApi()!.openFile()).toBe("refs.bib"));
    dispatch("go.file-back");
    await waitFor(() => expect(manuscriptApi()!.openFile()).toBe(CH3));

    await waitFor(() => expect(uiSaves.length).toBeGreaterThan(0), { timeout: 2000 });
    const saved = JSON.parse(uiSaves[uiSaves.length - 1]!);
    expect(saved).not.toHaveProperty("tabs");
    expect(saved).not.toHaveProperty("active");
    expect(saved.history).toEqual({ entries: [CH3, "refs.bib"], index: 0 });
  });

  it("follows a renamed open file and steps back when it is deleted (Issue 4b)", async () => {
    setWriteSessionForTests(PID, fakeSession(null));
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    await waitFor(() => expect(openFile()).toEqual({ projectId: PID, path: CH3 }));
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));

    // Outline rename / Folder pane rename: `deleted` + a snapshot at the new path.
    await emit("doc://external", {
      project_id: PID,
      path: CH3,
      kind: "deleted",
      snapshot: { path: RENAMED, text: TEXT[RENAMED]!, rev: 2, dirty: false, conflict: false },
    });
    await waitFor(() => expect(openFile()).toEqual({ projectId: PID, path: RENAMED }));
    await waitFor(() => expect(manuscriptApi()!.view()?.state.doc.toString()).toBe(TEXT[CH3]));

    // Deleting the open chapter shows the previous file, not a dead editor.
    await emit("doc://external", { project_id: PID, path: RENAMED, kind: "deleted", snapshot: null });
    await waitFor(() => expect(openFile()).toEqual({ projectId: PID, path: "main.typ" }));
    await waitFor(() => expect(screen.getByRole("toolbar", { name: "Document" })).toHaveTextContent("main.typ"));
  });

  it("shows non-text files in the registered file viewer instead of the editor", async () => {
    setWriteSessionForTests(PID, fakeSession(null, "idle", null));
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));
    manuscriptApi()!.open("figures/arch.png");
    await waitFor(() => expect(screen.getByText("arch.png can't be edited as text")).toBeInTheDocument());
    expect(manuscriptApi()!.view()).toBeUndefined();
    registerFileViewer((p) => <div data-testid="viewer">{p.path}</div>);
    await waitFor(() => expect(screen.getByTestId("viewer")).toHaveTextContent("figures/arch.png"));
    expect(screen.getByRole("toolbar", { name: "Document" })).toHaveTextContent("arch.png");
  });

  it("defaults the right pane to Folder while the preview window is open", async () => {
    setWriteSessionForTests(PID, fakeSession(null));
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));
    const toggle = (name: string) => screen.getByRole("button", { name });
    expect(toggle("Preview")).toHaveAttribute("aria-pressed", "true");
    setPreviewWindowOpen(PID, true);
    await waitFor(() => expect(toggle("Folder")).toHaveAttribute("aria-pressed", "true"));
    // The user can switch back while the window stays open.
    fireEvent.click(toggle("Preview"));
    expect(toggle("Preview")).toHaveAttribute("aria-pressed", "true");
    setPreviewWindowOpen(PID, false);
    setPreviewWindowOpen(PID, true);
    await waitFor(() => expect(toggle("Folder")).toHaveAttribute("aria-pressed", "true"));
    setPreviewWindowOpen(PID, false);
    await waitFor(() => expect(toggle("Preview")).toHaveAttribute("aria-pressed", "true"));
  });

  it("sends typing as one doc_edit batch per frame", async () => {
    setWriteSessionForTests(PID, fakeSession(null));
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    await waitFor(() => expect(manuscriptApi()?.view()?.state.doc.length).toBe(TEXT[CH3]!.length));
    const view = manuscriptApi()!.view()!;
    for (const ch of "abc") {
      const at = view.state.doc.length;
      view.dispatch({ changes: { from: at, insert: ch }, userEvent: "input.type" });
    }
    expect(edits).toHaveLength(0);
    await waitFor(() => expect(edits).toHaveLength(1));
    expect(edits[0]).toMatchObject({ path: CH3, baseRev: 1, changes: [{ from: TEXT[CH3]!.length, to: TEXT[CH3]!.length, insert: "abc" }] });
    // Unsaved dot in the document bar.
    await waitFor(() => expect(screen.getByLabelText("Changed since the last version")).toBeInTheDocument());
  });

  it("cross-dissolves the right pane with a direction hint (C3)", async () => {
    setSidebarCollapsed(true);
    setWriteSessionForTests(PID, fakeSession(null));
    const taps: Record<string, unknown>[] = [];
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));

    fireEvent.click(screen.getByRole("button", { name: "Folder" }));
    await waitFor(() => expect(screen.getByText("Folder is loading…")).toBeInTheDocument());
    const entrance = taps.find((to) => Array.isArray(to.x));
    // Folder sits right of Preview: the new pane enters from +8 px.
    expect(entrance).toMatchObject({ x: [8, 0] });
    // No opacity animation on the new pane (it stays opaque under the ghost).
    expect(entrance).not.toHaveProperty("opacity");

    taps.length = 0;
    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await waitFor(() => expect(taps.some((to) => Array.isArray(to.x) && (to.x as number[])[0] === -8)).toBe(true));
  });

  it("focus collapses the sidebar and re-centres the editor on one spring (C4)", async () => {
    setSidebarCollapsed(false);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1240);
    setWriteSessionForTests(PID, fakeSession(null));
    const taps: Record<string, unknown>[] = [];
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    await waitFor(() => expect(manuscriptApi()?.ready()).toBe(true));

    fireEvent.click(screen.getByRole("button", { name: "Focus" }));
    await waitFor(() => expect(sidebarCollapsed()).toBe(true));
    expect(taps.some((to) => "--editor-w" in to)).toBe(true);
    expect(taps.some((to) => to.x === 16 && to.opacity === 0)).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Focus" }));
    await waitFor(() => expect(sidebarCollapsed()).toBe(false));
    // Reversed mid-exit: it settles back to rest from where it is (never re-enters from +16).
    await waitFor(() => expect(taps.some((to) => to.x === 0 && to.opacity === 1)).toBe(true));
  });

  it("block.insert opens the menu with the cursor in search; + opens it without; block.save checks the selection", async () => {
    setSidebarCollapsed(true);
    setWriteSessionForTests(PID, fakeSession(null));
    const check = vi.fn(() => ({
      complete: true,
      range: { from: 0, to: 5 },
      syntax: "plain",
      text: "Large",
      suggested_name: "Large",
      needs: { citations: [], images: [], labels: [], commands: [] },
      fields: [],
    }));
    mockCommands({
      doc_open: (a) => ({ path: a.path, text: TEXT[a.path as string] ?? "", rev: 1, dirty: false, conflict: false }),
      doc_edit: (a) => (a.baseRev as number) + 1,
      doc_save: () => null,
      doc_close: () => null,
      outline_get: () => OUTLINE,
      engine_document_info: () => ({ page_count: 1, headings: [], labels: [], figures: [], cited_keys: [], front_matter_pages: 0, body_words: 0 }),
      write_ui_state_set: () => null,
      preview_window_is_open: () => false,
      files_open_default: () => null,
      blocks_list: () => [],
      blocks_text_markers: () => [],
      blocks_check: check,
    });
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    await waitFor(() => expect(manuscriptApi()?.view()?.state.doc.length).toBeGreaterThan(10));

    // + opens the menu without the cursor in the search field.
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    const search = await screen.findByPlaceholderText("Search blocks");
    expect(search).not.toHaveFocus();
    expect(document.activeElement).not.toBe(search);
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByPlaceholderText("Search blocks")).toBeNull());

    // Insert Block… (Edit menu / ⌘K) opens the same menu with the cursor there.
    dispatch("block.insert");
    const search2 = await screen.findByPlaceholderText("Search blocks");
    await waitFor(() => expect(search2).toHaveFocus());
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(screen.queryByPlaceholderText("Search blocks")).toBeNull());

    // Save as Block… without a selection says what is missing.
    dispatch("block.save");
    expect(toast.list().at(-1)?.title).toBe("Select some text first");
    expect(check).not.toHaveBeenCalled();
    expect(pendingBlockSheet()).toBeNull();

    // With a selection: blocks_check runs and the sheet receives the check.
    const v = manuscriptApi()!.view()!;
    v.dispatch({ selection: { anchor: 0, head: 5 } });
    dispatch("block.save");
    await waitFor(() => expect(check).toHaveBeenCalledWith({ request: { project_id: PID, file: CH3, from: 0, to: 5 } }));
    await waitFor(() => expect(pendingBlockSheet()).not.toBeNull());
    expect(pendingBlockSheet()).toMatchObject({ mode: "new", projectId: PID, file: CH3, language: "en" });
    takeBlockSheetRequest();
  });

  it("shows the red error counter and hides 'No errors' (03E)", async () => {
    setWriteSessionForTests(
      PID,
      fakeSession({
        project_id: PID,
        rev: 2,
        ok: false,
        duration_ms: 20,
        pages: [],
        errors: 1,
        warnings: 0,
        stale: true,
        built_at: null,
        diagnostics: [
          { id: "1", severity: "error", title: "Unknown citation key", body: null, suggestion: null, message: "", hints: [], path: CH3, from: 5, to: 9, line: 24, col: 3, fixes: [] },
        ],
      }),
    );
    render(() => <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />);
    await waitFor(() => expect(screen.getByText("1 error · line 24")).toBeInTheDocument());
    expect(screen.queryByText("No errors")).toBeNull();
  });
});
