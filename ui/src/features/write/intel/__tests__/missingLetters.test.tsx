import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { DiagnosticDto } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setEditorNav } from "../../seams";
import { DiagnosticCard, cardCopy } from "../diagnostics/card";
import { entriesForPath, missingLettersOf } from "../diagnostics/model";
import { runStandaloneAction } from "../diagnostics/fixes";
import { actionFixes, ProblemList, problemMeta, sortProblems } from "../diagnostics/ProblemList";

const PATH = "chapters/03-retrieval.typ";

const missingOff: DiagnosticDto = {
  id: "w1",
  severity: "warning",
  title: "3 letters can't be printed with the installed fonts",
  body: null,
  suggestion: null,
  message: "Missing letters: 3 letters (王小明)",
  hints: ["System fonts are off."],
  path: PATH,
  from: 10,
  to: 13,
  line: 9,
  col: 10,
  fixes: [{ title: "Use System Fonts", edits: [], action: { kind: "use-system-fonts" } }],
  meta: "王小明 · line 9",
  note: "The document may look different on another computer.",
};

const missingOn: DiagnosticDto = {
  ...missingOff,
  id: "w2",
  title: "3 letters can't be printed: 王小明",
  body: "No font on this computer has them. Install a font that has them.",
  fixes: [],
  meta: "Line 9",
  note: null,
};

const selectRange: DiagnosticDto = {
  ...missingOff,
  id: "w3",
  title: "Fill in: Service period",
  body: "Nobody has typed this yet. It would be printed as it is.",
  message: "Fill in: Service period",
  fixes: [{ title: "Select Field", edits: [], action: { kind: "select-range", path: PATH, from: 20, to: 36 } }],
  meta: "Line 10",
  note: null,
};

afterEach(() => {
  clearMocks();
  setEditorNav(null);
});

describe("missing letters copy", () => {
  it("reads count and letters from the compiler message", () => {
    expect(missingLettersOf(missingOff)).toEqual({ count: 3, letters: "王小明" });
    expect(missingLettersOf({ message: "Missing letters (pdfLaTeX): 1 letter (王)" })).toEqual({
      count: 1,
      letters: "王",
    });
    expect(missingLettersOf({ message: "Something else" })).toBeNull();
  });

  it("the inline card shortens the title and explains the cause (19D side frame)", () => {
    expect(cardCopy(missingOff)).toEqual({
      title: "3 letters can't be printed",
      body: "The installed fonts don't have 王小明. With your computer's fonts they print, but the document may look different on another computer.",
      suggestion: null,
    });
    expect(cardCopy(missingOn).title).toBe("3 letters can't be printed: 王小明");
  });

  it("the diagnostic card shows the short title, body and Use System Fonts", () => {
    const view = new EditorView({ state: EditorState.create({ doc: "x" }) });
    const [entry] = entriesForPath([missingOff], PATH, 200);
    const widget = new DiagnosticCard(entry!, "王", false, {
      fix: vi.fn(),
      toggleDetails: vi.fn(),
      showLog: vi.fn(),
      retry: vi.fn(),
    }, false);
    const row = widget.toDOM(view);
    expect(row.querySelector(".tw-diag-cardTitle")?.textContent).toBe("3 letters can't be printed");
    expect(row.querySelector(".tw-diag-cardBody")?.textContent).toContain("The installed fonts don't have 王小明.");
    expect(row.querySelector("button")?.textContent).toBe("Use System Fonts");
    view.destroy();
  });
});

describe("problem list", () => {
  it("sorts errors first, hides the row-click action pill, and shows meta/body", () => {
    const sorted = sortProblems([selectRange, missingOff, missingOn]);
    // Sorted by line within the same file.
    expect(sorted.map((d) => d.id)).toEqual(["w3", "w1", "w2"]);
    expect(actionFixes(missingOff).map((f) => f.title)).toEqual(["Use System Fonts"]);
    expect(actionFixes(selectRange).map((f) => f.title)).toEqual(["Select Field"]);
    expect(problemMeta(missingOff)).toBe("王小明 · line 9");
    expect(problemMeta(missingOn)).toBe("Line 9");
    expect(problemMeta({ ...missingOff, meta: null })).toBe(`${PATH} · line 9`);
  });

  it("renders the 19D row: title, letters and line, button and quiet note", () => {
    let anchor!: HTMLDivElement;
    render(() => (
      <>
        <div ref={anchor} />
        <ProblemList
          open
          anchor={anchor}
          diagnostics={[missingOff]}
          projectId="p1"
          onClose={() => {}}
          onJump={() => {}}
        />
      </>
    ));
    expect(screen.getByText("Problems")).toBeInTheDocument();
    expect(screen.getByText(missingOff.title)).toBeInTheDocument();
    expect(screen.getByText("王小明 · line 9")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use System Fonts" })).toBeInTheDocument();
    expect(screen.getByText("The document may look different on another computer.")).toBeInTheDocument();
  });

  it("clicking Use System Fonts calls engine_use_system_fonts", async () => {
    const fonts = vi.fn(() => ({}));
    mockCommands({
      engine_use_system_fonts: fonts,
      settings_get: () => ({}),
      profile_get: () => ({}),
    });
    let anchor!: HTMLDivElement;
    render(() => (
      <>
        <div ref={anchor} />
        <ProblemList open anchor={anchor} diagnostics={[missingOff]} projectId="p1" onClose={() => {}} onJump={() => {}} />
      </>
    ));
    fireEvent.click(screen.getByRole("button", { name: "Use System Fonts" }));
    await waitFor(() => expect(fonts).toHaveBeenCalledWith({ projectId: "p1" }));
  });

  it("row click on a project warning selects its range", () => {
    const open = vi.fn();
    setEditorNav({ open });
    let anchor!: HTMLDivElement;
    render(() => (
      <>
        <div ref={anchor} />
        <ProblemList open anchor={anchor} diagnostics={[selectRange]} projectId="p1" onClose={() => {}} onJump={() => {}} />
      </>
    ));
    fireEvent.click(screen.getByText("Fill in: Service period"));
    expect(open).toHaveBeenCalledWith({
      path: PATH,
      select: { from: 20, to: 36 },
      center: true,
      flash: true,
    });
  });

  it("the empty-field row has a Select Field button and the list walks with arrows and Return", async () => {
    const open = vi.fn();
    setEditorNav({ open });
    let anchor!: HTMLDivElement;
    render(() => (
      <>
        <div ref={anchor} />
        <ProblemList
          open
          anchor={anchor}
          diagnostics={[missingOff, selectRange]}
          projectId="p1"
          onClose={() => {}}
          onJump={() => {}}
        />
      </>
    ));
    expect(screen.getByRole("button", { name: "Select Field" })).toBeInTheDocument();
    const first = screen.getByText("Fill in: Service period").closest('[role="button"]') as HTMLElement;
    const second = screen.getByText(missingOff.title).closest('[role="button"]') as HTMLElement;
    first.focus();
    fireEvent.keyDown(first, { key: "ArrowDown" });
    expect(document.activeElement).toBe(second);
    fireEvent.keyDown(second, { key: "ArrowUp" });
    expect(document.activeElement).toBe(first);
    fireEvent.keyDown(first, { key: "Enter" });
    expect(open).toHaveBeenCalledWith({ path: PATH, select: { from: 20, to: 36 }, center: true, flash: true });
  });
});

describe("fix actions", () => {
  it("Use System Fonts turns the setting on through the command", async () => {
    const fonts = vi.fn(() => ({}));
    mockCommands({
      engine_use_system_fonts: fonts,
      settings_get: () => ({}),
      profile_get: () => ({}),
    });
    await runStandaloneAction("p1", { kind: "use-system-fonts" });
    expect(fonts).toHaveBeenCalledWith({ projectId: "p1" });
  });

  it("Switch to LuaLaTeX keeps the project's other compiler settings", async () => {
    let written: unknown = null;
    mockCommands({
      frontmatter_get: () => ({
        template: { id: "t", name: "T", version: "1", kind: "latex" },
        fields: [],
        front_matter: [],
        chapter_count: 1,
        typography: {},
        template_file_missing: false,
        typography_locked: false,
        latex: {
          spec: { compiler: "pdflatex", bibliography: "biber", shell_escape: false },
          version: "tex-2026",
          versions: ["tex-2026"],
        },
      }),
      frontmatter_set_compiler: (args: Record<string, unknown>) => {
        written = args.spec;
        return {};
      },
    });
    await runStandaloneAction("p1", { kind: "switch-to-lua-latex" });
    expect(written).toEqual({ compiler: "lualatex", bibliography: "biber", shell_escape: false });
  });
});
