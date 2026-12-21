/**
 * Owner review 4: Notes must never show the empty state while its list is
 * loading, and coming back from the reader must keep the loaded list + note.
 */
import { render, screen } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { NoteDetail, NoteListItem, NotesPage } from "~/ipc/client";
import { ProjectNotesView } from "../NotesView";
import { resetNotesStoreForTests } from "../store";

function item(i: number): NoteListItem {
  return {
    project_id: "p1",
    id: `n${i}`,
    title: `Note ${i}`,
    kind: "general",
    pinned: false,
    bucket: "earlier",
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
  items: Array.from({ length: 46 }, (_, i) => item(i)),
  counts: { all: 46, on_papers: 0, ideas: 0, supervisor: 0, linked_to_papers: 31, this_chapter: 0 },
};

const detail = (i: number): NoteDetail => ({
  item: item(i),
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

describe("Notes loading + back navigation (owner review 4)", () => {
  it("never shows the empty state while the list is loading", async () => {
    mockCommands({
      notes_list: () => new Promise(() => {}),
      note_get: () => detail(0),
      note_titles: () => [],
    });

    render(() => <ProjectNotesView route={route} />);
    await Promise.resolve();
    expect(screen.queryByText(/No notes yet/)).not.toBeInTheDocument();
  });

  it("keeps the loaded list on the first frame after coming back", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });

    const first = render(() => <ProjectNotesView route={route} />);
    await screen.findAllByText("Note 0");
    first.unmount();

    render(() => <ProjectNotesView route={route} />);
    // Synchronous: the remounted view already has the cached page.
    expect(screen.getAllByText("Note 0").length).toBeGreaterThan(0);
    expect(screen.queryByText(/No notes yet/)).not.toBeInTheDocument();
    expect(screen.getAllByText(/46 notes/).length).toBeGreaterThan(0);
  });
});
