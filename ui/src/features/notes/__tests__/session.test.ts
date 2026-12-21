import { createRoot, createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { NoteDetail } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { SAVE_DEBOUNCE_MS, createNoteSession } from "../session";
import { bumpNotes } from "../store";

function detail(body: string, updated = "2026-11-05T08:00:00Z"): NoteDetail {
  return {
    item: {
      project_id: "p1",
      id: "n1",
      title: "Sequence vs. token retrieval",
      kind: "paper",
      pinned: true,
      bucket: "pinned",
      updated,
      excerpt: "",
      paper: null,
      anchor: null,
      title_matches: [],
      excerpt_matches: [],
      project_title: null,
    },
    path: "notes/n1.md",
    body,
    tags: [],
    created: updated,
    links: [],
    backlinks: [],
    highlight: null,
  };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

describe("note session", () => {
  it("saves 400 ms after the last edit, ignores its own echo, takes external edits", async () => {
    let onDisk = detail("first");
    const saves: string[] = [];
    mockCommands({
      note_get: () => onDisk,
      note_save: (a) => {
        saves.push(a.body as string);
        onDisk = detail(a.body as string, "2026-11-05T09:00:00Z");
        return { id: "n1", updated: "2026-11-05T09:00:00Z" };
      },
    });
    const [ref] = createSignal<{ projectId: string; id: string } | null>({ projectId: "p1", id: "n1" });
    const s = createRoot(() => createNoteSession(ref));
    await vi.waitFor(() => expect(s.doc()?.body).toBe("first"));
    const rev = s.doc()!.rev;

    vi.useFakeTimers();
    s.edit("first a");
    s.edit("first ab");
    expect(s.saveState()).toBe("pending");
    vi.advanceTimersByTime(SAVE_DEBOUNCE_MS - 1);
    expect(saves).toEqual([]);
    vi.advanceTimersByTime(1);
    vi.useRealTimers();
    await vi.waitFor(() => expect(s.saveState()).toBe("saved"));
    expect(saves).toEqual(["first ab"]);

    // The watcher echoes our write: the editor text is not replaced.
    bumpNotes("p1", ["n1"]);
    await flush();
    await flush();
    expect(s.doc()!.rev).toBe(rev);

    // An external edit (newer `updated`) replaces the body.
    onDisk = detail("changed in another editor", "2026-11-05T10:00:00Z");
    bumpNotes("p1", ["n1"]);
    await vi.waitFor(() => expect(s.doc()?.body).toBe("changed in another editor"));
  });
});
