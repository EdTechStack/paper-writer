import type { CompileEvent, DiagnosticDto, OutlineDto } from "~/ipc/client";
import {
  breadcrumb,
  breadcrumbLabel,
  canGoBack,
  canGoForward,
  compileStatus,
  compileStatusLabel,
  diagnosticsLabel,
  dragWidth,
  emptyHistory,
  firstHeading,
  formatSeconds,
  historyCurrent,
  historyPrune,
  historyRename,
  historyStep,
  historyVisit,
  HISTORY_LIMIT,
  initialFile,
  isLatexFile,
  isTextFile,
  isTypFile,
  packageLabel,
  parseUiState,
  PANES,
  renameUiPaths,
  ratioFor,
  sectionLabel,
  SPLIT,
  splitWidth,
  toOutlineChapters,
  toOutlineParts,
} from "../model";

const CH3 = "chapters/03-retrieval.typ";

describe("file history", () => {
  const visitAll = (...paths: string[]) => paths.reduce(historyVisit, emptyHistory());
  it("visits push and drop the forward entries; revisiting the current file is a no-op", () => {
    const h = visitAll("main.typ", CH3, "refs.bib");
    expect(h).toEqual({ entries: ["main.typ", CH3, "refs.bib"], index: 2 });
    expect(historyVisit(h, "refs.bib")).toBe(h);
    const back = historyStep(historyStep(h, -1), -1);
    expect(historyCurrent(back)).toBe("main.typ");
    expect(historyVisit(back, "template.typ")).toEqual({ entries: ["main.typ", "template.typ"], index: 1 });
  });
  it("steps back and forward, stopping at both ends", () => {
    const h = visitAll("a.typ", "b.typ");
    expect(canGoBack(h)).toBe(true);
    expect(canGoForward(h)).toBe(false);
    const b = historyStep(h, -1);
    expect(historyCurrent(b)).toBe("a.typ");
    expect(canGoBack(b)).toBe(false);
    expect(canGoForward(b)).toBe(true);
    expect(historyStep(b, -1)).toBe(b);
    expect(historyCurrent(historyStep(b, 1))).toBe("b.typ");
    expect(canGoBack(emptyHistory())).toBe(false);
    expect(canGoForward(emptyHistory())).toBe(false);
    expect(historyCurrent(emptyHistory())).toBeNull();
  });
  it("is capped", () => {
    const h = visitAll(...Array.from({ length: HISTORY_LIMIT + 5 }, (_, i) => `f${i}.typ`));
    expect(h.entries).toHaveLength(HISTORY_LIMIT);
    expect(historyCurrent(h)).toBe(`f${HISTORY_LIMIT + 4}.typ`);
  });
  it("prunes deleted files and follows renames", () => {
    const h = { entries: ["a.typ", "gone.typ", "a.typ", "b.typ", "c.typ"], index: 3 };
    const p = historyPrune(h, (f) => f !== "gone.typ");
    expect(p).toEqual({ entries: ["a.typ", "b.typ", "c.typ"], index: 1 });
    expect(historyPrune({ entries: ["x"], index: 0 }, () => false)).toEqual(emptyHistory());
    expect(historyRename(p, "b.typ", "chapters/b.typ").entries).toEqual(["a.typ", "chapters/b.typ", "c.typ"]);
  });
});

describe("document bar & open file", () => {
  const outline = {
    total_words: 0,
    top_level: 1,
    chapters: [{ file: CH3, title: "Retrieval Strategies", number: 3, done: false, missing: false }],
  } as unknown as OutlineDto;
  it("breadcrumb: chapter number + title, else the file name", () => {
    expect(breadcrumb(CH3, outline)).toEqual({ prefix: "Chapter 3", title: "Retrieval Strategies" });
    expect(breadcrumbLabel(breadcrumb(CH3, outline))).toBe("Chapter 3 · Retrieval Strategies");
    expect(breadcrumb("refs.bib", outline)).toEqual({ prefix: null, title: "refs.bib" });
    expect(breadcrumb("figures/arch.png", null)).toEqual({ prefix: null, title: "arch.png" });
    expect(breadcrumb(CH3, null)).toEqual({ prefix: null, title: "03-retrieval.typ" });
    expect(breadcrumb(null, outline)).toBeNull();
  });
  it("breadcrumb uses Section for article-class LaTeX", () => {
    const article = { ...outline, top_level: 2 } as OutlineDto;
    expect(breadcrumb(CH3, article)).toEqual({ prefix: "Section 3", title: "Retrieval Strategies" });
  });
  it("text files open in the editor, everything else in the viewer", () => {
    for (const f of ["main.typ", "main.tex", "preamble.sty", "thesis.cls", "refs.bst", "refs.bib", "thesis.toml", "dictionary.txt", "notes/a.md", "data/t.CSV", "ci.yml"]) expect(isTextFile(f)).toBe(true);
    for (const f of ["figures/arch.png", "paper.pdf", "Makefile", "x.docx"]) expect(isTextFile(f)).toBe(false);
    expect(isTypFile(CH3)).toBe(true);
    expect(isTypFile("refs.bib")).toBe(false);
    expect(isTypFile(null)).toBe(false);
    expect(isLatexFile("chapters/03-dense-retrieval.tex")).toBe(true);
    expect(isLatexFile("main.typ")).toBe(false);
  });
  it("initial file: first unfinished chapter, else another .typ, else main", () => {
    const o = {
      total_words: 0,
      chapters: [
        { file: "chapters/01.typ", done: true, missing: false },
        { file: "chapters/02.typ", done: false, missing: false },
      ],
    } as unknown as OutlineDto;
    expect(initialFile([], "main.typ", o)).toBe("chapters/02.typ");
    expect(initialFile([{ path: "main.typ", kind: "typ", chapter: false }, { path: "x.typ", kind: "typ", chapter: false }], "main.typ", null)).toBe("x.typ");
    expect(initialFile([], "main.typ", null)).toBe("main.typ");
  });
  it("right pane order: Preview · Notes · Paper · Folder (Focus is an independent toggle)", () => {
    expect(PANES).toEqual(["preview", "notes", "paper", "folder"]);
  });
});

describe("split", () => {
  it("clamps the editor to 420 and the pane to 360", () => {
    expect(splitWidth(1240, SPLIT.defaultRatio)).toBe(610);
    expect(splitWidth(1240, 0.1)).toBe(420);
    expect(splitWidth(1240, 0.95)).toBe(1240 - 360);
    // Too narrow for both minimums: keep the ratio.
    expect(splitWidth(700, 0.5)).toBe(350);
  });
  it("rubber-bands past the limits while dragging", () => {
    expect(dragWidth(1240, 600)).toBe(600);
    const past = dragWidth(1240, 300);
    expect(past).toBeLessThan(420);
    expect(past).toBeGreaterThan(300);
    const beyond = dragWidth(1240, 1100);
    expect(beyond).toBeGreaterThan(880);
    expect(beyond).toBeLessThan(1100);
  });
  it("ratio of a committed width is clamped", () => {
    expect(ratioFor(1000, 100)).toBeCloseTo(0.42);
    expect(ratioFor(1000, 500)).toBeCloseTo(0.5);
  });
});

describe("ui state", () => {
  it("parses saved state defensively", () => {
    const st = parseUiState(
      JSON.stringify({
        v: 2,
        history: { entries: ["a.typ", "b.typ", 3, "@preview"], index: 0 },
        split: 0.6,
        pane: "folder",
        files: { "a.typ": { anchor: 1, head: 2, top: 0 }, bad: { anchor: -1 } },
        words: "total",
      }),
    );
    expect(st.history).toEqual({ entries: ["a.typ", "b.typ"], index: 0 });
    expect(st.split).toBe(0.6);
    expect(st.pane).toBe("folder");
    expect(st.focus).toBe(false);
    expect(Object.keys(st.files)).toEqual(["a.typ"]);
    expect(st.words).toBe("total");
    expect(parseUiState("{oops").history).toEqual(emptyHistory());
    expect(parseUiState(JSON.stringify({ split: 5, pane: "x" }))).toMatchObject({ split: null, pane: "preview", focus: false });
    expect(parseUiState(JSON.stringify({ pane: "notes", focus: true }))).toMatchObject({ pane: "notes", focus: true });
    // Older blobs stored Focus as a fifth pane.
    expect(parseUiState(JSON.stringify({ pane: "focus" }))).toMatchObject({ pane: "preview", focus: true });
    expect(parseUiState(JSON.stringify({ history: { entries: ["a", "b"], index: 9 } })).history.index).toBe(1);
  });
  it("follows a renamed file in the history and its cursor/scroll memo", () => {
    const ui = parseUiState(
      JSON.stringify({
        v: 2,
        history: { entries: ["main.typ", CH3, "refs.bib"], index: 1 },
        files: { [CH3]: { anchor: 5, head: 5, top: 0 } },
      }),
    );
    const moved = "chapters/04-retrieval-v2.typ";
    const next = renameUiPaths(ui, CH3, moved);
    expect(next.history).toEqual({ entries: ["main.typ", moved, "refs.bib"], index: 1 });
    expect(next.files).toEqual({ [moved]: { anchor: 5, head: 5, top: 0 } });
    expect(renameUiPaths(next, moved, moved)).toBe(next);
  });
  it("migrates Issue 2 tab state: the active file becomes the open file", () => {
    const v1 = parseUiState(
      JSON.stringify({ v: 1, tabs: ["main.typ", CH3, "refs.bib"], active: CH3, split: 0.5, pane: "preview", files: { [CH3]: { anchor: 5, head: 5, top: 0 } }, words: "chapter" }),
    );
    expect(v1).toEqual({ v: 2, history: { entries: [CH3], index: 0 }, split: 0.5, pane: "preview", focus: false, files: { [CH3]: { anchor: 5, head: 5, top: 0 } }, words: "chapter" });
    expect(v1).not.toHaveProperty("tabs");
    // The Preview tab was active: the first file tab opens.
    expect(parseUiState(JSON.stringify({ tabs: ["main.typ", "@preview"], active: "@preview" })).history).toEqual({ entries: ["main.typ"], index: 0 });
    expect(parseUiState(JSON.stringify({ tabs: [], active: null })).history).toEqual(emptyHistory());
  });
});

const diag = (over: Partial<DiagnosticDto>): DiagnosticDto => ({
  id: "d",
  severity: "error",
  title: "Unknown citation key corrigan2024sirg",
  body: null,
  suggestion: null,
  message: "",
  hints: [],
  path: "chapters/03-retrieval.typ",
  from: 10,
  to: 20,
  line: 24,
  col: 30,
  fixes: [],
  ...over,
});
const compiled = (over: Partial<CompileEvent> = {}): CompileEvent => ({
  project_id: "p",
  rev: 1,
  ok: true,
  duration_ms: 38,
  pages: [],
  diagnostics: [],
  errors: 0,
  warnings: 0,
  stale: false,
  built_at: null,
  ...over,
});

describe("status bar", () => {
  it("compiled / errors / warnings", () => {
    expect(compileStatusLabel(compileStatus("idle", compiled(), 0))).toBe("Compiled in 38 ms");
    expect(diagnosticsLabel(compiled())).toBe("No errors");
    const err = compiled({ ok: false, errors: 1, diagnostics: [diag({})] });
    expect(compileStatusLabel(compileStatus("idle", err, 0))).toBe("1 error · line 24");
    expect(diagnosticsLabel(err)).toBeNull(); // 03E: only the red counter
    const warn = compiled({ warnings: 2, diagnostics: [diag({ severity: "warning" }), diag({ severity: "warning" })] });
    expect(diagnosticsLabel(warn)).toBe("2 warnings · line 24");
    expect(compileStatusLabel(compileStatus("idle", compiled({ errors: 3, diagnostics: [diag({}), diag({}), diag({ path: null })] }), 0))).toBe(
      "3 errors · line 24",
    );
  });
  it("lists errors of the current file first, names other files", () => {
    const c = compiled({ errors: 2, diagnostics: [diag({ path: "main.typ", line: 4 }), diag({})] });
    expect(compileStatusLabel(compileStatus("idle", c, 0, "chapters/03-retrieval.typ"))).toBe("2 errors · line 24");
    expect(compileStatusLabel(compileStatus("idle", c, 0, "refs.bib"))).toBe("2 errors · main.typ:4");
  });
  it("shows Compiling… only after 400 ms (quick compiles keep the last result)", () => {
    expect(compileStatus("compiling", compiled(), 0).kind).toBe("compiled");
    expect(compileStatus("compiling", compiled(), 399).kind).toBe("compiled");
    expect(compileStatus("compiling", compiled(), 400).kind).toBe("compiling");
    expect(compileStatus("compiling", null, 0).kind).toBe("compiling");
  });
  it("LaTeX status names the engine and seconds (Typst keeps its copy)", () => {
    const c = compiled({ duration_ms: 912, engine_label: "pdfLaTeX" });
    expect(compileStatusLabel(compileStatus("idle", c, 0, null, "pdfLaTeX"))).toBe("Compiled with pdfLaTeX in 0.9 s");
    expect(compileStatusLabel(compileStatus("idle", c, 0))).toBe("Compiled in 912 ms");
    expect(formatSeconds(38)).toBe("0.0 s");
  });
  it("engine states", () => {
    expect(compileStatusLabel(compileStatus("restarting", compiled(), 0))).toBe("Restarting compiler…");
    expect(compileStatus("not-installed", null, 0).kind).toBe("not-installed");
    expect(compileStatus("starting", null, 0).kind).toBe("starting");
  });
  it("package downloads", () => {
    expect(packageLabel([{ project_id: "p", spec: "@preview/cetz:0.3.1", downloaded: 50, total: 200, done: false }])).toBe(
      "Downloading package cetz 0.3.1… 25%",
    );
    expect(packageLabel([])).toBeNull();
    expect(packageLabel([{ project_id: "p", spec: "siunitx", downloaded: 0, total: null, done: false }], true)).toBe(
      "Installing siunitx…",
    );
  });
});

describe("outline mapping", () => {
  const dto: OutlineDto = {
    total_words: 12480,
    parts_before: [],
    parts_after: [],
    top_level: 1,
    chapters: [
      { file: "chapters/01-intro.typ", title: "Introduction", number: 1, target_words: null, words: 2000, done: true, sections: [], missing: false },
      {
        file: "chapters/03-retrieval.typ",
        title: "Retrieval Strategies",
        number: 3,
        target_words: 5000,
        words: 3000,
        done: false,
        sections: [
          { title: "Sequence vs. token", level: 2, line: 10, offset: 300 },
          { title: "Detail", level: 3, line: 12, offset: 400 },
          { title: "Critique & filtering", level: 2, line: 30, offset: 900 },
        ],
        missing: false,
      },
    ],
  };
  it("highlights the current chapter with its level-2 sections and progress", () => {
    const rows = toOutlineChapters(dto, "chapters/03-retrieval.typ");
    expect(rows[0]).toMatchObject({ number: 1, title: "Introduction", done: true, current: false, progress: null, sections: undefined });
    expect(rows[1]).toMatchObject({ current: true, progress: 0.6, sections: ["3.1 Sequence vs. token", "3.2 Critique & filtering"] });
    expect(toOutlineChapters(dto, "main.typ").every((r) => !r.current)).toBe(true);
  });
  it("keeps headings that are already numbered", () => {
    expect(sectionLabel(3, 0, "3.1 Sequence vs. token")).toBe("3.1 Sequence vs. token");
  });
  it("toolbar title = first heading without its label", () => {
    expect(firstHeading('#import "../template.typ": *\n\n= Retrieval Strategies <ch:retrieval>\n== Sub')).toBe("Retrieval Strategies");
    expect(firstHeading("no heading")).toBeNull();
  });
});

describe("outline document parts", () => {
  it("maps written parts; languages as sub-rows while current", () => {
    const parts = toOutlineParts(
      [
        {
          key: "abstract",
          label: "Abstract",
          files: [
            { path: "abstract.typ", label: "English", offset: null },
            { path: "abstract-de.typ", label: "Deutsch", offset: null },
          ],
        },
        { key: "acknowledgements", label: "Acknowledgements", files: [{ path: "acknowledgements.typ", label: null, offset: null }] },
      ],
      "abstract-de.typ",
    );
    expect(parts).toEqual([
      { key: "abstract", title: "Abstract", current: true, sections: ["English", "Deutsch"] },
      { key: "acknowledgements", title: "Acknowledgements", current: false, sections: undefined },
    ]);
  });
});
