import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { HistoryEntry } from "~/ipc/client";
import { setHistoryApi } from "../api";
import { closeRestore, openRestore } from "../dialogs";
import { RestoreSheet } from "../RestoreSheet";

const entry = (over: Partial<HistoryEntry> = {}): HistoryEntry => ({
  id: "base",
  area: "notes",
  kind: "autosave",
  title: "Edited 3 notes",
  label: "v23.1",
  time: "2026-11-05T12:48:00Z",
  time_label: "13:48",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 24,
  words_removed: 7,
  files: ["notes/one.md"],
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

beforeEach(() => {
  setHistoryApi(null);
  closeRestore();
});

describe("05J Restore — Notes", () => {
  it("offers this note or all notes, adapts the copy and sends the chosen scope", async () => {
    const restore = vi.fn(async () => ({
      ok: true as const,
      data: {
        before_version: 25,
        entry: entry(),
        undo_token: "u",
        paths: [],
        first_change: null,
        toast_title: "Notes restored to v23.1",
      },
    }));
    setHistoryApi({
      restorePreview: async () => ({
        ok: true,
        data: {
          target_id: "base",
          target_label: "v23.1",
          title: "Restore this note to v23.1?",
          title_all: "Restore your notes to v23.1?",
          body: "“Sequence vs. token retrieval” goes back to how it was on 5 Nov, 11:02.",
          body_all: "Your notes go back to how it was on 5 Nov, 11:02.",
          compared_with_now: { words_added: 24, words_removed: 7, tables: 0, citations: 0, label: "−24 +7 words" },
          only_file: {
            path: "notes/one.md",
            label: "Only this note · Sequence vs. token retrieval",
            default_checked: true,
          },
          all_label: "All notes · 3 notes change, 1 comes back",
          paths: ["notes/one.md", "notes/two.md"],
          button_label: "Restore v23.1",
          before_version: 25,
        },
      }),
      restore,
    });

    render(() => <RestoreSheet />);
    openRestore({ projectId: "p", entry: entry(), files: ["notes/one.md"], area: "notes" });
    expect(await screen.findByText("Restore this note to v23.1?")).toBeInTheDocument();
    expect(screen.getByText("Only this note")).toBeInTheDocument();
    expect(screen.getByText("· Sequence vs. token retrieval")).toBeInTheDocument();
    expect(screen.getByText("All notes")).toBeInTheDocument();
    expect(screen.getByText("· 3 notes change, 1 comes back")).toBeInTheDocument();

    fireEvent.click(screen.getByText("All notes"));
    expect(await screen.findByText("Restore your notes to v23.1?")).toBeInTheDocument();
    expect(screen.getByText("Your notes go back to how it was on 5 Nov, 11:02.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Restore v23.1/ }));
    await waitFor(() =>
      expect(restore).toHaveBeenCalledWith("p", { target: "base", area: "notes", scope: "all" }),
    );
  });
});

describe("05B Restore — Writing", () => {
  it("restores only the selected chapter by default", async () => {
    const restore = vi.fn(async () => ({
      ok: true as const,
      data: {
        before_version: 25,
        entry: entry({ area: "writing" }),
        undo_token: "u",
        paths: [],
        first_change: null,
        toast_title: "Writing restored to v23",
      },
    }));
    setHistoryApi({
      restorePreview: async () => ({
        ok: true,
        data: {
          target_id: "base",
          target_label: "v23",
          title: "Restore your writing to v23?",
          title_all: "Restore your writing to v23?",
          body: "Chapter 3 goes back to how it was on 5 Nov, 11:02.",
          body_all: "Your writing goes back to how it was on 5 Nov, 11:02.",
          compared_with_now: { words_added: 0, words_removed: 412, tables: -1, citations: -2, label: "−412 words · −1 table · −2 citations" },
          only_file: {
            path: "chapters/03-retrieval.typ",
            label: "Only Chapter 3 · Retrieval Strategies",
            default_checked: true,
          },
          all_label: "All of my writing · every chapter and the document settings",
          paths: ["chapters/03-retrieval.typ"],
          button_label: "Restore v23",
          before_version: 25,
        },
      }),
      restore,
    });

    render(() => <RestoreSheet />);
    openRestore({ projectId: "p", entry: entry({ area: "writing", label: "v23" }), files: ["chapters/03-retrieval.typ"], area: "writing" });
    expect(await screen.findByText("Only Chapter 3")).toBeInTheDocument();
    expect(screen.getByText("· Retrieval Strategies")).toBeInTheDocument();
    expect(screen.getByText("−412 words · −1 table · −2 citations")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Restore v23/ }));
    await waitFor(() =>
      expect(restore).toHaveBeenCalledWith("p", {
        target: "base",
        area: "writing",
        scope: { paths: ["chapters/03-retrieval.typ"] },
      }),
    );
  });
});
