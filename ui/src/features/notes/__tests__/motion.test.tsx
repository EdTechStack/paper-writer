/**
 * 05b research slice: the notes list flips (B1/B3), a card passes its element
 * to the click handler (C5 zoom source) and the pin glyph pulses once (D2).
 */
import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { tapMotion } from "~/design/motion";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { NoteDetail, NoteListItem, NotesPage } from "~/ipc/client";
import { NoteCards } from "../NoteCards";
import { ProjectNotesView } from "../NotesView";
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

const detail = (i: number, pinned = i === 0): NoteDetail => ({
  item: item(i, pinned),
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
  tapMotion(null);
  clearMocks();
  resetNotesStoreForTests();
});

describe("Notes motion (05b research)", () => {
  it("B1/B3: rows carry flip keys so filter and sort can measure them", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
    });
    const { container } = render(() => <ProjectNotesView route={route} />);
    await screen.findAllByText("Note 0");
    expect(container.querySelectorAll("[data-flip-key]").length).toBe(2);
    expect(container.querySelector("[data-flip-key='n0']")).toBeInTheDocument();
  });

  it("C5: a card click hands its element to the owner (zoom source)", async () => {
    const picked: Array<{ id: string; el: HTMLElement }> = [];
    render(() => (
      <NoteCards
        variant="pane"
        items={[item(0)]}
        selected={null}
        file={null}
        onSelect={(i, el) => picked.push({ id: i.id, el })}
        onLine={() => {}}
      />
    ));
    fireEvent.click(screen.getByRole("listitem"));
    expect(picked).toHaveLength(1);
    expect(picked[0]!.el.dataset.note).toBe("n0");
  });

  it("D2: pinning pulses the glyph once (snappy scale), not on render", async () => {
    mockCommands({
      notes_list: () => PAGE,
      note_get: (a) => detail(Number(String(a.id).slice(1)) || 0),
      note_titles: () => [],
      note_update: () => detail(0, false),
    });
    const taps: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    render(() => <ProjectNotesView route={route} />);
    await screen.findByRole("button", { name: "Unpin" });
    expect(taps.some((t) => "scale" in t)).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Unpin" }));
    await waitFor(() => expect(taps.some((t) => "scale" in t)).toBe(true));
  });
});
