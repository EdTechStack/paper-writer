/** The paper note starts with the paper's title as its headline (owner 2026-12-20). */
import { fireEvent, render, screen } from "@solidjs/testing-library";
import { vi } from "vitest";
import type { PaperDetail, PaperNoteDto } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { PaperNotePanel } from "../PaperNotePanel";
import type { PaperStore } from "../store";

const TITLE = "Retrieval-Grounded Generation for Long Documents";
const note = (headline: string | null): PaperNoteDto => ({ headline, relevance: "none", summary: null, questions: [], edited: null });
const detail = (headline: string | null) =>
  ({ row: { citekey: "abernathy2020selecting", title: TITLE }, note: note(headline), used_in: [] }) as unknown as PaperDetail;

function store() {
  const updateNote = vi.fn(async () => null);
  return { store: { projectId: "p1", noteRevision: () => 0, updateNote } as unknown as PaperStore, updateNote };
}

beforeEach(() => mockCommands({ notes_titles: () => [], notes_list: () => [] }));
afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

describe("paper note headline", () => {
  it("shows the paper's title while the note has no headline, without saving it", () => {
    const { store: s, updateNote } = store();
    render(() => <PaperNotePanel store={s} detail={detail(null)} />);
    expect(screen.getByPlaceholderText("What I take from it")).toHaveValue(TITLE);
    expect(updateNote).not.toHaveBeenCalled();
  });

  it("keeps a headline the user wrote", () => {
    const { store: s } = store();
    render(() => <PaperNotePanel store={s} detail={detail("My own take")} />);
    expect(screen.getByPlaceholderText("What I take from it")).toHaveValue("My own take");
  });

  it("saves the edited title as the headline", () => {
    vi.useFakeTimers();
    const { store: s, updateNote } = store();
    render(() => <PaperNotePanel store={s} detail={detail(null)} />);
    const field = screen.getByPlaceholderText("What I take from it") as HTMLTextAreaElement;
    field.value = `${TITLE} — key for chapter 2`;
    fireEvent.input(field);
    fireEvent.blur(field);
    expect(updateNote).toHaveBeenCalledWith({ headline: `${TITLE} — key for chapter 2` });
  });
});
