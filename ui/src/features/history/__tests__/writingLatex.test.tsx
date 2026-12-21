import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { HistoryEntry, ProjectSummary } from "~/ipc/client";
import { setProjectsForTests } from "~/shell/stores";
import { WritingCompare } from "../WritingCompare";
import { holdPreparingForScreen, resetHistoryStore } from "../store";

const h = vi.hoisted(() => ({ loadRendered: vi.fn() }));

vi.mock("../compare", () => ({
  loadRendered: h.loadRendered,
  loadSource: async () => ({
    ok: true as const,
    dto: {
      path: "chapters/01-introduction.tex",
      status: "modified",
      base_text: "\\section{Introduction}\nOld",
      target_text: "\\section{Introduction}\nNew",
      words_added: 2,
      words_removed: 0,
    },
  }),
  changeAt: () => null,
  scrollTargetFor: () => 0,
}));

const latex: ProjectSummary = {
  id: "p",
  path: "/tmp/sparse",
  title: "Sparse vs. Dense Retrieval",
  short_title: "Seminar paper",
  kind: "seminar-report",
  status: "writing",
  engine: "latex",
  engine_version: "tex-2026",
  template_id: "latex-blank",
  template_variant: null,
  language: "en",
  field: null,
  due: null,
  last_opened: null,
  last_edited: null,
  word_count: null,
  page_count: null,
  chapter_progress: [],
  current_chapter: null,
  thumbnail_url: null,
  missing: false,
  archived: false,
  read_only: false,
};

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "b",
  area: "writing",
  kind: "autosave",
  title: "Edited chapter 1",
  label: "v23.2",
  time: "2026-11-05T12:48:00Z",
  time_label: "13:48",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 2,
  words_removed: 0,
  files: ["chapters/01-introduction.tex"],
  files_label: null,
  meta: null,
  milestone: null,
  papers: [],
  highlights: null,
  notes: null,
  count: null,
  source: null,
  restore_of: null,
  parent: null,
  merge: false,
  author: "Lena",
  ...over,
});

const diff = (unmarked: { label: string; start_page: number; end_page: number }[] = []) => ({
  status: "ready" as const,
  diff: {
    key: "p~diff~a~b",
    base: "a",
    target: "b",
    pages: [],
    changes: [],
    stats: {
      words_added: 2,
      words_removed: 0,
      tables_added: 0,
      tables_removed: 0,
      figures_added: 0,
      figures_removed: 0,
      equations_added: 0,
      equations_removed: 0,
      citations_added: 0,
      citations_removed: 0,
      headings_added: 0,
      headings_removed: 0,
      blocks: 0,
    },
    files: [
      { path: "chapters/01-introduction.tex", status: "modified", label: "Chapter 1", words_added: 2, words_removed: 0, binary: false },
    ],
    fallback: null,
    location: "Chapter 1",
    duration_ms: 1,
    cached: true,
    unmarked,
  },
});

const base = entry({ id: "a", label: "v1" });
const target = entry({ id: "b", label: "v2" });
const draw = () =>
  render(() => (
    <WritingCompare
      projectId="p"
      entries={[target, base]}
      base={base}
      target={target}
      now={new Date("2026-11-05T14:36:00Z")}
      onPickBase={() => {}}
      onRestore={() => {}}
    />
  ));

describe("History · LaTeX", () => {
  beforeEach(() => {
    resetHistoryStore();
    setProjectsForTests([latex], null);
    h.loadRendered.mockResolvedValue(diff());
  });
  afterEach(() => {
    resetHistoryStore();
    vi.useRealTimers();
  });

  it("shows the Rendered | Source toggle and the rendered diff", async () => {
    draw();
    expect(screen.getByLabelText("Compare as")).toBeInTheDocument();
    expect(screen.getByText("Rendered")).toBeInTheDocument();
    expect(screen.getByLabelText("Compared pages")).toBeInTheDocument();
  });

  it("still offers the Source diff", async () => {
    draw();
    fireEvent.click(screen.getByText("Source"));
    expect(await screen.findByText(/New/)).toBeInTheDocument();
  });

  it("shows the quiet preparing pill, spinner and Show Source after 400 ms", async () => {
    holdPreparingForScreen("p");
    h.loadRendered.mockReturnValue(new Promise(() => {}));
    vi.useFakeTimers();
    draw();
    expect(screen.getByText("Preparing marked pages…")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Show Source" })).toBeNull();
    await vi.advanceTimersByTimeAsync(500);
    expect(screen.getByRole("button", { name: "Show Source" })).toBeInTheDocument();
  });

  it("names the parts latexdiff could not mark", async () => {
    h.loadRendered.mockResolvedValue(diff([{ label: "Appendix A", start_page: 0, end_page: 1 }]));
    draw();
    await waitFor(() =>
      expect(screen.getByText("Changes in Appendix A aren’t marked (unusual markup). See Source for them.")).toBeInTheDocument(),
    );
    expect(screen.getByRole("button", { name: "Show Source" })).toBeInTheDocument();
  });
});
