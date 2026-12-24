import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { HistoryEntry } from "~/ipc/client";
import bottom from "~/components/BottomBar.module.css";
import { setHistoryApi } from "../api";
import { CompareChips } from "../CompareChips";
import { NotesHistory } from "../NotesHistory";
import { PapersHistory } from "../PapersHistory";

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "b",
  area: "notes",
  kind: "autosave",
  title: "Edited 3 notes",
  label: "v23.2",
  time: "2026-11-05T12:48:00Z",
  time_label: "13:48",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 24,
  words_removed: 7,
  files: ["notes/a.md"],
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

const base = entry({ id: "b", label: "v23.1" });
const target = entry({ id: "t", label: "v23.2" });

beforeEach(() => setHistoryApi(null));

const common = (over: Partial<Parameters<typeof NotesHistory>[0]> = {}) => ({
  projectId: "p",
  entries: [target, base],
  base,
  target,
  now: new Date("2026-11-05T14:36:00Z"),
  onPickBase: vi.fn(),
  onRestore: vi.fn(),
  ...over,
});

describe("05F Notes history", () => {
  it("lists the changed notes, switches between them and renders the markdown diff", async () => {
    setHistoryApi({
      notesCompare: async () => ({
        ok: true,
        data: {
          notes: [
            {
              path: "notes/one.md",
              title: "Sequence vs. token retrieval",
              status: "modified",
              words_added: 24,
              words_removed: 7,
              base_body: "This is the point.",
              target_body: "That difference is the point.\n\nThe critique tokens matter.",
              spans: [
                { kind: "delete", text: "This" },
                { kind: "insert", text: "That difference" },
                { kind: "equal", text: " is the point.\n\n" },
                { kind: "insert", text: "The critique tokens matter." },
              ],
              paper: "abernathy2020selecting",
              paper_title: "Retrieval-Grounded Generation",
              paper_authors: "Abernathy et al.",
              paper_year: 2020,
              paper_page: 3,
              edited_label: "edited today 14:12",
              kind: "Paper",
              pinned: true,
              links: 1,
              meta_changed: false,
            },
            {
              path: "notes/two.md",
              title: "Tessera reflection tokens",
              status: "modified",
              words_added: 19,
              words_removed: 0,
              base_body: "A",
              target_body: "A\n\nB",
              spans: [
                { kind: "equal", text: "A\n\n" },
                { kind: "insert", text: "B" },
              ],
              paper: "corrigan2024segmentlevel",
              paper_title: "Tessera",
              paper_authors: "Corrigan et al.",
              paper_year: 2024,
              paper_page: 1,
              edited_label: "edited today 14:12",
              kind: "Paper",
              pinned: false,
              links: 0,
              meta_changed: false,
            },
          ],
          words_added: 43,
          words_removed: 7,
          summary: "2 notes changed",
          links_added: 0,
        },
      }),
    });
    render(() => <NotesHistory {...common()} />);
    await waitFor(() => expect(screen.getAllByText("2 notes changed").length).toBeGreaterThan(0));
    // 05F: the compare chip and the changed count sit in the notes column, on white.
    const list = screen.getByRole("complementary", { name: "Changed notes" });
    expect(within(list).getByText("2 notes changed")).toBeInTheDocument();
    // 05A: base and target sit in one white compare chip, not a blue target chip.
    const compare = within(list).getByRole("button", { name: "v23.1 v23.2" });
    expect(compare).toHaveTextContent("v23.2");
    expect(within(list).getByText("Sequence vs. token retrieval").closest("button")).toHaveAttribute(
      "aria-current",
      "true",
    );
    expect(screen.getAllByText("Sequence vs. token retrieval").length).toBeGreaterThan(0);
    expect(screen.getAllByText("That difference").length).toBeGreaterThan(0);
    expect(screen.getAllByText("This").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Edited").length).toBeGreaterThan(0);
    expect(screen.getAllByText("Retrieval-Grounded Generation").length).toBeGreaterThan(0);
    expect(screen.getAllByText("@abernathy2020selecting", { exact: false }).length).toBeGreaterThan(0);
    // 05a rule 7: the change pill is the shared 36 px bottom bar on the bottom line.
    const pill = screen.getByRole("toolbar", { name: "Changes" });
    expect(pill.classList.contains(bottom.bar!)).toBe(true);
    expect(pill.classList.contains(bottom.line!)).toBe(true);
    fireEvent.click(screen.getByText("Tessera reflection tokens"));
    expect(await screen.findByText("B")).toBeInTheDocument();
  });

  it("brings a deleted note back through the restore flow", async () => {
    const onRestore = vi.fn();
    setHistoryApi({
      notesCompare: async () => ({
        ok: true,
        data: {
          notes: [
            {
              path: "notes/gone.md",
              title: "First outline for Chapter 3",
              status: "removed",
              words_added: 0,
              words_removed: 22,
              base_body: "3.1 Granularity · 3.2 Critique · 3.3 Cost.",
              target_body: "",
              spans: [{ kind: "delete", text: "3.1 Granularity · 3.2 Critique · 3.3 Cost." }],
              paper: null,
              paper_title: null,
              paper_authors: null,
              paper_year: null,
              paper_page: null,
              edited_label: "edited today 14:12",
              kind: "General",
              pinned: false,
              links: 0,
              meta_changed: false,
            },
          ],
          words_added: 0,
          words_removed: 22,
          summary: "1 note changed",
          links_added: 0,
        },
      }),
    });
    render(() => <NotesHistory {...common({ onRestore })} />);
    await waitFor(() => expect(screen.getByText("Deleted")).toBeInTheDocument());
    fireEvent.click(screen.getByText("Bring back"));
    expect(onRestore).toHaveBeenCalledWith(base, ["notes/gone.md"]);
  });
});

describe("05K compare chip picker", () => {
  it("offers the previous point, last milestone and Now", async () => {
    const onPickBase = vi.fn();
    const first = entry({ id: "first", kind: "autosave", label: "v23.1", title: "Edited §3.1" });
    const milestone = entry({ id: "milestone", kind: "milestone", label: "v23", title: "Compared Lattice-Seq with Tessera" });
    render(() => (
      <CompareChips
        entries={[target, first, milestone]}
        base={milestone}
        target={target}
        now={new Date("2026-11-05T14:36:00Z")}
        location="3 notes changed"
        onPickBase={onPickBase}
      />
    ));
    fireEvent.click(screen.getByRole("button", { name: "v23 v23.2" }));
    expect(await screen.findByText("Previous point")).toBeInTheDocument();
    expect(screen.getByText("Last milestone")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("menuitemradio", { name: /Now/ }));
    expect(onPickBase).toHaveBeenCalledWith(expect.objectContaining({ id: "now" }));
  });
});

describe("05H Papers history · added & removed", () => {
  it("shows the added and removed lists and Bring back on a removed paper", async () => {
    const onRestore = vi.fn();
    setHistoryApi({
      papersCompare: async () => ({
        ok: true,
        data: {
          papers: [
            {
              citekey: "ballard2020twotower",
              file: "library/papers/ballard2020twotower.toml",
              title: "Two-Tower Models for Open-Domain Passage Search",
              authors: "Ballard, Rothwell, Underhill, et al.",
              year: 2020,
              venue: "EMNLP",
              status: "added",
              collections: ["Retrieval"],
              highlight_count: 0,
              note_count: 0,
              highlights: [],
              all_highlights: [],
              margin_notes: [],
              first_change_page: 0,
              pdf_sha: null,
            },
            {
              citekey: "gao2023ragsurvey",
              file: "library/papers/gao2023ragsurvey.toml",
              title: "RAG for Large Language Models: A Survey",
              authors: "Halloran, Mensah, Rahman, et al.",
              year: 2023,
              venue: "arXiv",
              status: "removed",
              collections: ["Related Work"],
              highlight_count: 4,
              note_count: 1,
              highlights: [],
              all_highlights: [],
              margin_notes: [],
              first_change_page: 0,
              pdf_sha: null,
            },
          ],
          papers_added: 1,
          papers_removed: 1,
          highlights_added: 0,
          highlights_removed: 0,
          highlights_edited: 0,
          notes_added: 0,
          notes_removed: 0,
          notes_edited: 0,
        },
      }),
    });
    render(() => (
      <PapersHistory
        projectId="p"
        entries={[target, base]}
        base={entry({ id: "base", label: "v22", kind: "milestone", area: "papers" })}
        target={entry({ id: "t", label: "v22.2", area: "papers", kind: "autosave" })}
        now={new Date("2026-11-05T14:36:00Z")}
        onPickBase={vi.fn()}
        onRestore={onRestore}
      />
    ));
    await waitFor(() => expect(screen.getByText("Paper list · 1 added, 1 removed since v22")).toBeInTheDocument());
    expect(screen.getByText("Added")).toBeInTheDocument();
    expect(screen.getByText("Removed")).toBeInTheDocument();
    expect(screen.getByText("Two-Tower Models for Open-Domain Passage Search")).toBeInTheDocument();
    expect(screen.getByText("RAG for Large Language Models: A Survey")).toBeInTheDocument();
    expect(screen.getByText("@gao2023ragsurvey")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Bring back"));
    expect(onRestore).toHaveBeenCalledWith(
      expect.objectContaining({ id: "base" }),
      ["library/papers/gao2023ragsurvey.toml"],
    );
  });

  it("uses the Reader-style page for changed papers (switcher + missing PDF state)", async () => {
    setHistoryApi({
      papersCompare: async () => ({
        ok: true,
        data: {
          papers: [
            {
              citekey: "corrigan2024segmentlevel",
              file: "library/papers/corrigan2024segmentlevel.toml",
              title: "Tessera: Learning to Retrieve, Generate, and Critique",
              authors: "Corrigan et al.",
              year: 2024,
              venue: "ICLR",
              status: "modified",
              collections: ["Retrieval"],
              highlight_count: 12,
              note_count: 2,
              highlights: [],
              all_highlights: [],
              margin_notes: [],
              first_change_page: 1,
              pdf_sha: null,
            },
          ],
          papers_added: 0,
          papers_removed: 0,
          highlights_added: 1,
          highlights_removed: 1,
          highlights_edited: 0,
          notes_added: 0,
          notes_removed: 0,
          notes_edited: 0,
        },
      }),
    });
    render(() => (
      <PapersHistory
        projectId="p"
        entries={[target, base]}
        base={base}
        target={target}
        now={new Date("2026-11-05T14:36:00Z")}
        onPickBase={vi.fn()}
        onRestore={vi.fn()}
      />
    ));
    await waitFor(() => expect(screen.getByText("Tessera · 1 of 1")).toBeInTheDocument());
    expect(screen.getByText("Corrigan et al. 2024 · page 2")).toBeInTheDocument();
    expect(await screen.findByText("This paper’s PDF is not on this Mac.")).toBeInTheDocument();
  });
});
