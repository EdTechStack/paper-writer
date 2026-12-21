/**
 * 05a notes slice: one filter & sort button, subtitle follows the Show filter,
 * Pin is on iff the note is pinned, and the search field lives in the header
 * (not inside the scrolling list).
 */
import { fireEvent, render, screen } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { NoteDetail, NoteListItem, NotesPage } from "~/ipc/client";
import { AllNotesView, ProjectNotesView } from "../NotesView";
import { resetNotesStoreForTests } from "../store";

function item(i: number, pinned = false): NoteListItem {
  return {
    project_id: "p1",
    id: `n${i}`,
    title: `Note ${i}`,
    kind: "general",
    pinned,
    bucket: pinned ? "pinned" : "earlier",
    updated: "2026-11-01T10:00:00Z",
    excerpt: `Excerpt ${i}`,
    paper: null,
    anchor: null,
    title_matches: [],
    excerpt_matches: [],
    project_title: null,
  };
}

const PAGE: NotesPage = {
  items: [item(0, true), item(1)],
  counts: { all: 2, on_papers: 1, ideas: 0, supervisor: 0, linked_to_papers: 1, this_chapter: 0 },
};

const detail = (i: number): NoteDetail => ({
  item: item(i, i === 0),
  path: `notes/n${i}.md`,
  body: `Body ${i}`,
  tags: [],
  created: "2026-11-01T10:00:00Z",
  links: [],
  backlinks: [],
  highlight: null,
});

const route = { kind: "project" as const, projectId: "p1", view: "notes" as const };

afterEach(() => {
  clearMocks();
  resetNotesStoreForTests();
});

describe("Notes toolbar (05a)", () => {
  it("filters the list and the subtitle from the filter & sort menu", async () => {
    const list = vi.fn(() => PAGE);
    mockCommands({
      notes_list: list,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });

    render(() => <ProjectNotesView route={route} />);
    await screen.findAllByText("Note 0");
    expect(screen.getByText("2 notes")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: /On papers/ }));

    expect(screen.getByText("On papers · 1 of 2 notes")).toBeInTheDocument();
    expect(list).toHaveBeenLastCalledWith(
      expect.objectContaining({
        projectId: "p1",
        query: expect.objectContaining({ filter: "on-papers" }),
      }),
    );
    expect(screen.getByRole("button", { name: "Filter & sort" })).toHaveAttribute("aria-pressed", "true");
  });

  it("renders Pin on iff the note is pinned", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });

    render(() => <ProjectNotesView route={route} />);
    const pin = await screen.findByRole("button", { name: "Unpin" });
    expect(pin).toHaveAttribute("aria-pressed", "true");
  });

  it("adds the Project section to All Notes' filter menu", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });

    render(() => <AllNotesView />);
    await screen.findAllByText("Note 0");
    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    expect(screen.getByText("Project")).toBeInTheDocument();
    expect(screen.getByRole("menuitemradio", { name: /All projects/ })).toBeInTheDocument();
  });

  it("keeps the search field out of the scrolling list", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });

    const { container } = render(() => <ProjectNotesView route={route} />);
    await screen.findAllByText("Note 0");
    expect(screen.getByRole("searchbox", { name: "Search notes" })).toBeInTheDocument();
    expect(container.querySelector('[role="listbox"] input')).toBeNull();
  });
});
