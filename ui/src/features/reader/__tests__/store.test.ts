import { afterEach, describe, expect, it } from "vitest";
import type { HighlightDto, HighlightPatch, NewHighlight, PaperDetail, PaperNoteDto, PaperNotePatch, ReaderDoc } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { acquirePaperStore, paperStore, resetReaderStoresForTests, MAX_PAPER_STORES } from "../store";

const flush = () => new Promise<void>((r) => setTimeout(r, 0));

const doc: ReaderDoc = {
  project_id: "p1",
  citekey: "abernathy2020selecting",
  sha: "0123456789abcdef",
  page_count: 2,
  pages: [{ w: 612, h: 792 }, { w: 612, h: 792 }],
  has_text: true,
  sections: [],
  last_page: 0,
};

afterEach(() => {
  clearMocks();
  resetReaderStoresForTests();
});

describe("paper store retry (4b #3)", () => {
  it("retries a failed open when the paper is reopened instead of keeping the error", async () => {
    let calls = 0;
    let fail = true;
    mockCommands({
      reader_open: () => {
        calls++;
        if (fail) throw { kind: "Internal", message: "The PDF took too long to render", detail: null };
        return doc;
      },
      library_paper: () => ({}) as never,
      highlights_list: () => [],
    });
    const s = paperStore("p1", "abernathy2020selecting");
    await flush();
    expect(s.doc().error?.message).toContain("took too long");
    fail = false;
    expect(paperStore("p1", "abernathy2020selecting")).toBe(s);
    await flush();
    expect(calls).toBe(2);
    expect(s.doc().error).toBeNull();
    expect(s.doc().data?.sha).toBe(doc.sha);
  });

  it("does not retry a paper that loaded", async () => {
    let calls = 0;
    mockCommands({
      reader_open: () => {
        calls++;
        return doc;
      },
      library_paper: () => ({}) as never,
      highlights_list: () => [],
    });
    const s = paperStore("p1", "abernathy2020selecting");
    await flush();
    paperStore("p1", "abernathy2020selecting");
    await flush();
    expect(calls).toBe(1);
    expect(s.doc().data).not.toBeNull();
  });
});

describe("paper store cache (leak fix)", () => {
  it("keeps at most MAX_PAPER_STORES papers and disposes the oldest", async () => {
    mockCommands({ reader_open: () => doc, library_paper: () => ({}) as never, highlights_list: () => [] });
    const keys = Array.from({ length: MAX_PAPER_STORES }, (_, i) => `paper${i}`);
    const stores = keys.map((k) => paperStore("p1", k));
    await flush();
    // Touch the first one again: it becomes the most recently used.
    expect(paperStore("p1", keys[0]!)).toBe(stores[0]);
    const a = paperStore("p1", "newest-a");
    const b = paperStore("p1", "newest-b");
    await flush();
    expect(paperStore("p1", "newest-a")).toBe(a);
    expect(paperStore("p1", "newest-b")).toBe(b);
    // A fresh request for the evicted second entry builds a new store (its root was disposed).
    expect(paperStore("p1", keys[1]!)).not.toBe(stores[1]);
  });

  it("keeps stores that mounted components still reference", async () => {
    mockCommands({ reader_open: () => doc, library_paper: () => ({}) as never, highlights_list: () => [] });
    // The open-papers menu holds one reference per open paper; the LRU cap must not
    // dispose a store a mounted component still uses.
    const held = Array.from({ length: MAX_PAPER_STORES }, (_, i) => acquirePaperStore("p1", `held${i}`));
    await flush();
    const extra = acquirePaperStore("p1", "extra");
    await flush();
    expect(paperStore("p1", "held0")).toBe(held[0]!.store);
    // Every held store reports loaded data (its reactive root was not disposed).
    expect(held[0]!.store.doc().data?.sha).toBe(doc.sha);
    // Releasing one frees exactly that unreferenced store.
    held[0]!.release();
    expect(paperStore("p1", "held0")).not.toBe(held[0]!.store);
    expect(paperStore("p1", "held1")).toBe(held[1]!.store);
    extra.release();
    for (const h of held.slice(1)) h.release();
  });
});

describe("paper store undo / redo (⌘Z in the reader)", () => {
  type H = HighlightDto;
  const NOTE: PaperNoteDto = { headline: null, relevance: "none", summary: null, questions: [], edited: null };
  const NEW: NewHighlight = { page: 0, color: "yellow", kind: "text", text: "a passage", rects: [], prefix: "", suffix: "", section: null, note: null };

  /** In-memory backend: deleting returns a snapshot, restoring brings back the same highlight. */
  function backend() {
    const server = { highlights: [] as H[], note: { ...NOTE } };
    let seq = 0;
    // Replies are copies, like real IPC (the store must never share objects with the "server").
    const copy = (handlers: Record<string, (args: Record<string, unknown>) => unknown>) =>
      Object.fromEntries(Object.entries(handlers).map(([k, f]) => [k, (a: Record<string, unknown>) => structuredClone(f(a))]));
    mockCommands(copy({
      reader_open: () => doc,
      library_paper: () => ({ note: server.note }) as unknown as PaperDetail,
      highlights_list: () => server.highlights,
      highlight_create: (args) => {
        const n = args.highlight as NewHighlight;
        const h = { ...n, id: `H${++seq}`, citekey: "k", note_cites: [], used_in: [], created: "2026-12-01T00:00:00Z", edited: null } as unknown as H;
        server.highlights.push(h);
        return h;
      },
      highlight_update: (args) => {
        const patch = args.patch as HighlightPatch;
        const h = server.highlights.find((x) => x.id === args.id)!;
        if (patch.color) h.color = patch.color;
        if (patch.note !== null) h.note = patch.note === "" ? null : patch.note;
        return { ...h };
      },
      highlight_delete: (args) => {
        const h = server.highlights.find((x) => x.id === args.id)!;
        server.highlights = server.highlights.filter((x) => x.id !== args.id);
        return JSON.stringify(h);
      },
      highlight_restore: (args) => {
        const h = JSON.parse(args.snapshot as string) as H;
        if (!server.highlights.some((x) => x.id === h.id)) server.highlights.push(h);
        return h;
      },
      paper_note_update: (args) => {
        const p = args.patch as PaperNotePatch;
        const n = server.note;
        if (p.headline !== null) n.headline = p.headline === "" ? null : p.headline;
        if (p.summary !== null) n.summary = p.summary === "" ? null : p.summary;
        if (p.relevance !== null) n.relevance = p.relevance;
        if (p.questions !== null) n.questions = p.questions;
        return { ...n };
      },
    }));
    return server;
  }
  const ids = (s: ReturnType<typeof paperStore>) => (s.highlights().data ?? []).map((h) => h.id);

  it("undoes and redoes adding a highlight", async () => {
    const server = backend();
    const s = paperStore("p1", "k");
    await flush();
    const h = await s.createHighlight(NEW);
    expect(ids(s)).toEqual([h!.id]);
    expect(await s.undo()).toBe(true);
    expect(ids(s)).toEqual([]);
    expect(server.highlights).toEqual([]);
    expect(await s.redo()).toBe(true);
    expect(ids(s)).toEqual([h!.id]);
    expect(server.highlights.map((x) => x.id)).toEqual([h!.id]);
    expect(s.canRedo()).toBe(false);
  });

  it("brings a deleted highlight back with the same id, note and color", async () => {
    const server = backend();
    const s = paperStore("p1", "k");
    await flush();
    const h = await s.createHighlight({ ...NEW, color: "green", note: "keep this" });
    await s.deleteHighlight(h!.id);
    expect(ids(s)).toEqual([]);
    await s.undo();
    const back = s.highlights().data![0]!;
    expect([back.id, back.color, back.note]).toEqual([h!.id, "green", "keep this"]);
    await s.redo();
    expect(server.highlights).toEqual([]);
  });

  it("undoes a color change and a margin-note edit, newest first", async () => {
    backend();
    const s = paperStore("p1", "k");
    await flush();
    const h = await s.createHighlight(NEW);
    await s.updateHighlight(h!.id, { color: "pink" });
    await s.updateHighlight(h!.id, { note: "first thought" });
    const cur = () => s.highlights().data!.find((x) => x.id === h!.id)!;
    await s.undo();
    expect([cur().color, cur().note]).toEqual(["pink", null]);
    await s.undo();
    expect(cur().color).toBe("yellow");
    await s.redo();
    await s.redo();
    expect([cur().color, cur().note]).toEqual(["pink", "first thought"]);
  });

  it("undoes paper-note edits, skips saves that change nothing, and bumps the note revision", async () => {
    backend();
    const s = paperStore("p1", "k");
    await flush();
    await s.updateNote({ headline: "What I take from it" });
    await s.updateNote({ headline: "What I take from it" });
    await s.updateNote({ relevance: "core" });
    const rev = s.noteRevision();
    await s.undo();
    expect(s.detail().data!.note.relevance).toBe("none");
    await s.undo();
    expect(s.detail().data!.note.headline).toBeNull();
    expect(s.canUndo()).toBe(false);
    expect(s.noteRevision()).toBe(rev + 2);
  });

  it("a new change clears redo", async () => {
    backend();
    const s = paperStore("p1", "k");
    await flush();
    await s.createHighlight(NEW);
    await s.undo();
    expect(s.canRedo()).toBe(true);
    await s.updateNote({ summary: "New idea" });
    expect(s.canRedo()).toBe(false);
  });
});
