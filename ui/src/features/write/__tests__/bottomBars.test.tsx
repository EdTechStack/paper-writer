/**
 * 05a rule 7: the Write status bar and the preview page pill are the same
 * 36 px glass pill on the same bottom line, and the editor leaves room for it.
 */
import { render, screen } from "@solidjs/testing-library";
import { readFileSync } from "node:fs";
import bottom from "~/components/BottomBar.module.css";
import { PagePill } from "~/features/preview/PagePill";
import type { CompileEvent, DiagnosticDto } from "~/ipc/client";
import { StatusBar } from "../StatusBar";

const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8");

function hasBottomLine(el: Element) {
  const classes = [...el.classList];
  return [bottom.bar, bottom.line].every((c) => !!c && classes.includes(c));
}

describe("Write bottom bars (05a rule 7)", () => {
  it("latex package install replaces the compile state (03M)", () => {
    const { unmount } = render(() => (
      <StatusBar
        status="idle"
        compile={null}
        packages={[{ project_id: "p", spec: "algorithm2e", downloaded: 0, total: null, done: false }]}
        words={{ chapter: 4187, total: 12480 }}
        wordsMode="chapter"
        onToggleWords={() => {}}
        cursor={{ line: 26, col: 34 }}
        currentPath={null}
        latex
        onJumpToError={() => {}}
        onOpenDiagnostics={() => {}}
      />
    ));
    expect(screen.getByText("Installing algorithm2e…")).toBeInTheDocument();
    expect(screen.queryByText("Ready")).toBeNull();
    unmount();
  });


  it("joins project warnings with compiler warnings in the status pill", () => {
    const compile: CompileEvent = {
      project_id: "p1",
      rev: 1,
      ok: true,
      duration_ms: 38,
      pages: [],
      diagnostics: [],
      errors: 0,
      warnings: 0,
      stale: false,
      built_at: null,
    };
    const warning = (over: Partial<DiagnosticDto>): DiagnosticDto => ({
      id: "w",
      severity: "warning",
      title: "Fill in: Name",
      body: null,
      suggestion: null,
      message: "Fill in: Name",
      hints: [],
      path: "start.typ",
      from: 0,
      to: 8,
      line: 9,
      col: 1,
      fixes: [],
      meta: null,
      note: null,
      ...over,
    });
    const bar = (projectWarnings: DiagnosticDto[], c = compile) => (
      <StatusBar
        status="idle"
        compile={c}
        projectWarnings={projectWarnings}
        packages={[]}
        words={{ chapter: 56, total: 56 }}
        wordsMode="chapter"
        onToggleWords={() => {}}
        cursor={{ line: 9, col: 1 }}
        currentPath="start.typ"
        onJumpToError={() => {}}
        onOpenDiagnostics={() => {}}
      />
    );
    const fields = render(() =>
      bar([
        warning({ id: "f1", path: "start.typ", line: 9 }),
        warning({ id: "f2", title: "Fill in: Service period", message: "Fill in: Service period", line: 10 }),
      ]),
    );
    expect(screen.getByText("Compiled in 38 ms")).toBeInTheDocument();
    expect(screen.getByText("2 fields to fill")).toBeInTheDocument();
    fields.unmount();

    const mixed = render(() =>
      bar(
        [
          warning({ id: "f2", title: "Fill in: Service period", message: "Fill in: Service period", line: 10 }),
          warning({ id: "c1", title: "3 letters can't be printed", message: "Missing letters: 3 letters (王小明)", line: 9 }),
        ],
        { ...compile, warnings: 1 },
      ),
    );
    expect(screen.getByText("2 warnings · line 9")).toBeInTheDocument();
    expect(screen.queryByText("Compiled in 38 ms")).toBeNull();
    mixed.unmount();
  });
  it("status bar and page pill compose the shared BottomBar line", () => {
    const { unmount } = render(() => (
      <StatusBar
        status="idle"
        compile={null}
        packages={[]}
        words={{ chapter: 3412, total: 12480 }}
        wordsMode="chapter"
        onToggleWords={() => {}}
        cursor={{ line: 24, col: 46 }}
        currentPath={null}
        onJumpToError={() => {}}
        onOpenDiagnostics={() => {}}
      />
    ));
    const status = screen.getByLabelText("Status");
    expect(hasBottomLine(status)).toBe(true);
    expect(status.classList.contains(bottom.left!)).toBe(true);
    unmount();

    render(() => <PagePill index={0} count={2} page={1} total={42} onPrev={() => {}} onNext={() => {}} />);
    const pill = screen.getByRole("toolbar", { name: "Pages" });
    expect(hasBottomLine(pill)).toBe(true);
    expect(pill.classList.contains(bottom.center!)).toBe(true);
  });

  it("editor content leaves at least the pill height plus 12 below the last line", () => {
    const css = read("../ManuscriptView.module.css");
    const match = /:global\(\.cm-content\)\s*\{[^}]*padding-bottom:\s*(\d+)px/s.exec(css);
    expect(match).not.toBeNull();
    expect(Number(match![1])).toBeGreaterThanOrEqual(36 + 12);
  });
});
