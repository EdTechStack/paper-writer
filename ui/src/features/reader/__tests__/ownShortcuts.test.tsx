import { createSignal } from "solid-js";
import { fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { HighlightColor, HighlightDto, ReaderDoc } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { COMMAND_BY_ID } from "~/shell/keyboardMap";
import { isMac } from "~/lib/platform";
import { pauseShortcuts, resetShortcut, resetShortcutsForTests, setShortcut, SHORTCUTS } from "~/shell/shortcuts";
import { dispatch, hasHandler, installKeyboard } from "~/shell/actions";
import { router } from "~/shell/router";
import { activeReader, openPapers, saveView } from "../api";
import { stepZoom } from "../geometry";
import { Pager } from "../Pager";
import { PdfView } from "../PdfView";
import { ReaderView } from "../ReaderView";
import { SelectionPill } from "../SelectionPill";
import { createReaderState } from "../state";
import { resetReaderStoresForTests, type PaperStore } from "../store";
import { pressKey } from "../../write/__tests__/keyEvents";

const FREE = "shift+f8";

class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

beforeAll(() => {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
  if (typeof globalThis.ResizeObserver !== "function") vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  if (typeof globalThis.requestAnimationFrame !== "function") {
    vi.stubGlobal("requestAnimationFrame", (fn: FrameRequestCallback) => setTimeout(() => fn(0), 0));
    vi.stubGlobal("cancelAnimationFrame", (id: number) => clearTimeout(id));
  }
});

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  resetReaderStoresForTests();
  router.reset({ kind: "home", filter: "all" });
  vi.restoreAllMocks();
});

const paperDetail = (citekey: string) => ({
  row: {
    project_id: "p1",
    citekey,
    title: `Paper ${citekey}`,
    authors_short: "Author",
    year: 2024,
    venue: "Venue",
    reading: "unread",
    percent: 0,
    cited_in: [],
    highlight_count: 0,
    note_count: 0,
    added: "2026-12-01T00:00:00Z",
    thumb_url: null,
    has_pdf: true,
    attachment_status: "present",
    pdf_sha: "0123456789abcdef",
    is_new: false,
    needs_review: false,
    project_title: null,
    search_match: null,
  },
  authors: [{ given: "A", family: "Author" }],
  entry_type: "article",
  doi: null,
  arxiv: null,
  url: null,
  pages: null,
  abstract_text: null,
  collections: [],
  attachments: [],
  page_count: 0,
  highlights: [],
  reading: { state: "unread", page: 0, percent: 0, last_opened: null, seconds_read: 0 },
  note: { headline: null, relevance: "none", summary: null, questions: [], edited: null },
  bibtex: "",
  fresh: false,
  pdf_sha: "0123456789abcdef",
  attachment_status: "present",
  version_changed: false,
  used_in: [],
});

const highlight = (id = "h1"): HighlightDto => ({
  id,
  citekey: "k1",
  page: 0,
  color: "yellow",
  kind: "text",
  text: "a passage",
  rects: [{ x0: 0, y0: 0, x1: 10, y1: 10 }],
  section: null,
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-12-01T00:00:00Z",
  edited: null,
  not_found: false,
});

const doc = (): ReaderDoc => ({
  project_id: "p1",
  citekey: "k1",
  sha: "0123456789abcdef",
  page_count: 0,
  pages: [],
  has_text: false,
  sections: [],
  last_page: 0,
});

describe("reader shortcuts from the map", () => {
  it("Pager: go to page follows the map, old key dead, reset restores, hints follow", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const onGo = vi.fn();
    render(() => <Pager variant="reader" page={3} count={19} onGo={onGo} />);
    const label = () => document.querySelector("[class*=pagerLabel]") as HTMLButtonElement;
    expect(label().title).toBe(`Go to page (${SHORTCUTS["reader.go-to-page"]})`);
    await setShortcut("reader.go-to-page", FREE);
    expect(label().title).toBe(`Go to page (${SHORTCUTS["reader.go-to-page"]})`);
    pressKey(document.body, FREE);
    expect(screen.getByRole("textbox", { name: "Go to page" })).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Go to page" }), { key: "Escape" });
    // Old key does nothing.
    await vi.waitFor(() => expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull());
    const old = pressKey(document.body, "g");
    expect(old.defaultPrevented).toBe(false);
    expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull();
    await resetShortcut("reader.go-to-page");
    pressKey(document.body, "g");
    expect(screen.getByRole("textbox", { name: "Go to page" })).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Go to page" }), { key: "Escape" });
    // No shortcut → no hint and no key.
    await setShortcut("reader.go-to-page", []);
    expect(label().title).toBe("Go to page");
    await vi.waitFor(() => expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull());
    expect(pressKey(document.body, "g").defaultPrevented).toBe(false);
    expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull();
    // Paused shortcuts do nothing either.
    await resetShortcut("reader.go-to-page");
    const resume = pauseShortcuts();
    expect(pressKey(document.body, "g").defaultPrevented).toBe(false);
    expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull();
    resume();
    // Plain letters never act inside a text field or a menu.
    const input = document.createElement("input");
    document.body.append(input);
    input.focus();
    pressKey(input, "g");
    expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull();
    input.remove();
    const menu = document.createElement("div");
    menu.setAttribute("role", "menu");
    const item = document.createElement("button");
    menu.append(item);
    document.body.append(menu);
    pressKey(item, "g");
    expect(screen.queryByRole("textbox", { name: "Go to page" })).toBeNull();
    menu.remove();
  });

  it("selection pill hints follow the store and disappear with no key", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    render(() => (
      <SelectionPill
        x={0}
        y={0}
        origin="top"
        mode="new"
        color="yellow"
        quoteLabel="Quote in Ch 3"
        onColor={() => {}}
        onNote={() => {}}
        onQuote={() => {}}
        onDelete={() => {}}
      />
    ));
    const dot = (c: HighlightColor) => document.querySelector(`[data-color="${c}"]`) as HTMLElement;
    const keyOf = (id: string) => SHORTCUTS[id]!.split(" / ")[0]!;
    expect(dot("yellow").getAttribute("aria-label")).toBe(`Yellow (${keyOf("reader.highlight-1")})`);
    expect(dot("yellow").title).toBe(`Yellow · ${keyOf("reader.highlight-1")}`);
    expect(screen.getByRole("button", { name: "Add note" }).title).toBe(`Add note · ${keyOf("reader.note")}`);
    expect(screen.getByRole("button", { name: "Quote in Ch 3" }).title).toBe(`Quote in Ch 3 · ${keyOf("reader.quote")}`);
    await setShortcut("reader.highlight-1", FREE);
    await setShortcut("reader.note", []);
    await setShortcut("reader.quote", "mod+alt+shift+q");
    expect(dot("yellow").getAttribute("aria-label")).toBe(`Yellow (${keyOf("reader.highlight-1")})`);
    expect(screen.getByRole("button", { name: "Add note" }).title).toBe("Add note");
    expect(screen.getByRole("button", { name: "Quote in Ch 3" }).title).toBe(`Quote in Ch 3 · ${keyOf("reader.quote")}`);
    await setShortcut("reader.highlight-1", []);
    expect(dot("yellow").getAttribute("aria-label")).toBe("Yellow");
    expect(dot("yellow").title).toBe("Yellow");
    await resetShortcut("reader.highlight-1");
    await resetShortcut("reader.note");
    await resetShortcut("reader.quote");
  });

  const pillRows: Array<{ id: string; oldKey: string }> = [
    ...(["reader.highlight-1", "reader.highlight-2", "reader.highlight-3", "reader.highlight-4"] as const).map((id, i) => ({
      id,
      oldKey: String(i + 1),
    })),
    { id: "reader.note", oldKey: "n" },
    { id: "reader.quote", oldKey: "q" },
  ];

  for (const row of pillRows) {
    it(`${row.id}: new key runs once, old key does nothing, reset restores`, async () => {
      mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
      const mountPdf = () => {
        const updates: Array<{ id: string; patch: unknown }> = [];
        const [list, setList] = createSignal<HighlightDto[]>([highlight()]);
        const quote = vi.fn();
        const state = createReaderState({ page: 0, tool: "highlight" });
        state.setSelected("h1");
        const store = {
          projectId: "p1",
          citekey: "k1",
          doc: () => ({ data: doc(), loading: false, error: null }),
          detail: () => ({ data: null, loading: false, error: null }),
          highlights: () => ({ data: list(), loading: false, error: null }),
          updateHighlight: async (id: string, patch: { color?: HighlightColor }) => {
            updates.push({ id, patch });
            setList((l) => l.map((h) => (h.id === id ? { ...h, color: patch.color ?? h.color } : h)));
            return highlight();
          },
          deleteHighlight: async () => true,
          createHighlight: async () => null,
          updateNote: async () => null,
          reload: async () => {},
          retry: async () => {},
          undo: async () => false,
          redo: async () => false,
          canUndo: () => false,
          canRedo: () => false,
          noteRevision: () => 0,
        } as unknown as PaperStore;
        const r = render(() => (
          <PdfView
            store={store}
            doc={doc()}
            state={state}
            variant="reader"
            initialPage={0}
            quoteLabel="Quote in Ch 3"
            onQuote={quote}
          />
        ));
        return { r, state, updates, quote };
      };

      await setShortcut(row.id, FREE);
      const first = mountPdf();
      const before = first.state.editing();
      const h = highlight();
      const defaultKey = COMMAND_BY_ID.get(row.id)!.defaults[isMac ? "mac" : "windows"]![0]!;
      const eNew = pressKey(document.body, FREE);
      expect(eNew.defaultPrevented).toBe(true);
      if (row.id === "reader.note") {
        expect(first.state.editing()).toBe("h1");
      } else if (row.id === "reader.quote") {
        expect(first.quote).toHaveBeenCalledTimes(1);
        expect(first.quote.mock.calls[0]![0]).toMatchObject({ id: h.id });
      } else {
        expect(first.updates).toHaveLength(1);
        expect(first.updates[0]!.id).toBe("h1");
        expect(first.updates[0]!.patch).toEqual({ color: COLORS[row.id] });
      }
      first.r.unmount();

      // Old standard key does nothing now.
      const old = mountPdf();
      const oldEvent = pressKey(document.body, row.oldKey);
      expect(oldEvent.defaultPrevented).toBe(false);
      expect(old.updates).toHaveLength(0);
      expect(old.quote).not.toHaveBeenCalled();
      expect(old.state.editing()).toBe(before);
      old.r.unmount();

      // Reset brings the old key back.
      await resetShortcut(row.id);
      const reset = mountPdf();
      pressKey(document.body, defaultKey);
      if (row.id === "reader.note") expect(reset.state.editing()).toBe("h1");
      else if (row.id === "reader.quote") expect(reset.quote).toHaveBeenCalledTimes(1);
      else expect(reset.updates).toHaveLength(1);
      reset.r.unmount();
    });
  }

  it("paused shortcuts run no pill command", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const updates: unknown[] = [];
    const [list] = createSignal<HighlightDto[]>([highlight()]);
    const state = createReaderState({ page: 0, tool: "highlight" });
    state.setSelected("h1");
    const store = {
      highlights: () => ({ data: list(), loading: false, error: null }),
      updateHighlight: async (id: string, patch: unknown) => {
        updates.push([id, patch]);
        return highlight();
      },
      deleteHighlight: async () => true,
      createHighlight: async () => null,
    } as unknown as PaperStore;
    const r = render(() => (
      <PdfView store={store} doc={doc()} state={state} variant="reader" initialPage={0} quoteLabel="Quote" onQuote={() => {}} />
    ));
    const resume = pauseShortcuts();
    expect(pressKey(document.body, "1").defaultPrevented).toBe(false);
    expect(updates).toHaveLength(0);
    resume();
    pressKey(document.body, "1");
    expect(updates).toHaveLength(1);
    r.unmount();
  });

  it("ReaderView: next/previous paper and zoom follow the map, old keys dead, reset restores", async () => {
    mockCommands({
      shortcuts_set: () => ({}),
      menu_set_shortcuts: () => null,
      reader_open: (a) => ({ ...doc(), citekey: a.citekey, pages: [], page_count: 0 }),
      library_paper: (a) => paperDetail(a.citekey as string),
      highlights_list: () => [],
      reading_progress: () => null,
      outline_get: () => ({ total_words: 0, parts_before: [], parts_after: [], top_level: 1, chapters: [] }),
    });
    saveView("k1", { page: 0, zoom: 1 });
    saveView("k2", { page: 0, zoom: 1 });
    openPapers("p1", ["k1", "k2"]);
    const r = render(() => <ReaderView route={router.current()} />);
    await vi.waitFor(() => expect(activeReader?.citekey).toBe("k1"));
    const current = () => {
      const route = router.current();
      return route.kind === "reader" ? route.citekey : null;
    };
    // Next paper default Ctrl+Tab.
    pressKey(document.body, "ctrl+tab");
    await vi.waitFor(() => expect(current()).toBe("k2"));
    pressKey(document.body, "ctrl+shift+tab");
    await vi.waitFor(() => expect(current()).toBe("k1"));
    await setShortcut("reader.next-paper", FREE);
    pressKey(document.body, "ctrl+tab");
    await new Promise((res) => setTimeout(res, 0));
    expect(current()).toBe("k1");
    pressKey(document.body, FREE);
    await vi.waitFor(() => expect(current()).toBe("k2"));
    await resetShortcut("reader.next-paper");
    pressKey(document.body, "ctrl+tab");
    await vi.waitFor(() => expect(current()).toBe("k1"));

    // Zoom in the reader uses the PDF zoom state, not the UI zoom.
    const state = () => activeReader!.state;
    await vi.waitFor(() => expect(state().page()).toBe(0));
    expect(state().zoom()).toBe(1);
    pressKey(document.body, "mod+=");
    expect(state().zoom()).toBe(stepZoom(1, 1));
    state().setZoom(1);
    await setShortcut("view.zoom-in", FREE);
    pressKey(document.body, "mod+=");
    expect(state().zoom()).toBe(1);
    pressKey(document.body, FREE);
    expect(state().zoom()).toBe(stepZoom(1, 1));
    state().setZoom(1);
    await resetShortcut("view.zoom-in");
    state().setZoom(1);
    pressKey(document.body, "mod+=");
    expect(state().zoom()).toBe(stepZoom(1, 1));
    // The same menu action right after the key does not zoom a second time.
    dispatch("view.zoom-in", "menu");
    expect(state().zoom()).toBe(stepZoom(1, 1));
    // Zoom out follows too.
    state().setZoom(1);
    await setShortcut("view.zoom-out", FREE);
    pressKey(document.body, "mod+-");
    expect(state().zoom()).toBe(1);
    pressKey(document.body, FREE);
    expect(state().zoom()).toBe(stepZoom(1, -1));
    await resetShortcut("view.zoom-out");
    state().setZoom(1);
    pressKey(document.body, "mod+-");
    expect(state().zoom()).toBe(stepZoom(1, -1));
    // Zoom reset follows too.
    await setShortcut("view.zoom-reset", FREE);
    state().setZoom(1.25);
    pressKey(document.body, "mod+0");
    expect(state().zoom()).toBe(1.25);
    pressKey(document.body, FREE);
    expect(state().zoom()).toBe(1);
    await resetShortcut("view.zoom-reset");
    state().setZoom(1);
    // Find in the reader follows the map.
    const uninstall = installKeyboard();
    await setShortcut("search.contextual", FREE);
    pressKey(document.body, "mod+f");
    expect(state().find().open).toBe(false);
    pressKey(document.body, FREE);
    expect(state().find().open).toBe(true);
    state().setFind((f) => ({ ...f, open: false, hits: [] }));
    await resetShortcut("search.contextual");
    pressKey(document.body, "mod+f");
    expect(state().find().open).toBe(true);
    state().setFind((f) => ({ ...f, open: false, hits: [] }));
    uninstall();
    // Paused shortcuts zoom nothing.
    const resume = pauseShortcuts();
    pressKey(document.body, "mod+=");
    expect(state().zoom()).toBe(1);
    resume();
    r.unmount();
  });

  it("pill fixed keys (Backspace, Delete, Esc) need the plain key; own shortcuts keep modifiers", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const quote = vi.fn();
    const remove = vi.fn(async () => true);
    const [list] = createSignal<HighlightDto[]>([highlight()]);
    const state = createReaderState({ page: 0, tool: "highlight" });
    state.setSelected("h1");
    const store = {
      highlights: () => ({ data: list(), loading: false, error: null }),
      updateHighlight: async () => highlight(),
      deleteHighlight: remove,
      createHighlight: async () => null,
    } as unknown as PaperStore;
    const r = render(() => (
      <PdfView store={store} doc={doc()} state={state} variant="reader" initialPage={0} quoteLabel="Quote" onQuote={quote} />
    ));
    // With Command, Control or Option held, Backspace/Delete/Esc do nothing.
    for (const mod of isMac ? ["mod+backspace", "ctrl+delete", "alt+escape"] : ["mod+backspace", "alt+delete", "mod+escape"]) {
      const e = pressKey(document.body, mod);
      expect(e.defaultPrevented, mod).toBe(false);
    }
    expect(remove).not.toHaveBeenCalled();
    expect(state.selected()).toBe("h1");
    // The plain keys still work.
    pressKey(document.body, "backspace");
    expect(remove).toHaveBeenCalledTimes(1);
    expect(state.selected()).toBeNull();
    state.setSelected("h1");
    pressKey(document.body, "escape");
    expect(state.selected()).toBeNull();
    // A user shortcut with modifiers still runs.
    state.setSelected("h1");
    await setShortcut("reader.note", FREE);
    const e = pressKey(document.body, FREE);
    expect(e.defaultPrevented).toBe(true);
    expect(state.editing()).toBe("h1");
    await resetShortcut("reader.note");
    r.unmount();
  });

  it("ReaderView: zoom actions are registered only while the paper shows", async () => {
    mockCommands({
      shortcuts_set: () => ({}),
      menu_set_shortcuts: () => null,
      reader_open: (a) => ({ ...doc(), citekey: a.citekey, pages: [], page_count: 0 }),
      library_paper: (a) => paperDetail(a.citekey as string),
      highlights_list: () => [],
      reading_progress: () => null,
      outline_get: () => ({ total_words: 0, parts_before: [], parts_after: [], top_level: 1, chapters: [] }),
    });
    saveView("k1", { page: 0, zoom: 1 });
    openPapers("p1", ["k1"]);
    router.navigate({ kind: "reader", projectId: "p1", citekey: "k1", mode: "highlights" }, { replace: true });
    const r = render(() => <ReaderView route={router.current()} />);
    await vi.waitFor(() => expect(activeReader?.citekey).toBe("k1"));
    const state = () => activeReader!.state;
    await vi.waitFor(() => expect(state().page()).toBe(0));
    expect(state().zoom()).toBe(1);
    expect(hasHandler("view.zoom-in")).toBe(false);
    expect(hasHandler("view.zoom-out")).toBe(false);
    expect(hasHandler("view.zoom-reset")).toBe(false);
    dispatch("view.zoom-in");
    pressKey(document.body, "mod+=");
    expect(state().zoom()).toBe(1);

    router.navigate({ kind: "reader", projectId: "p1", citekey: "k1", mode: "paper" }, { replace: true });
    await vi.waitFor(() => expect(hasHandler("view.zoom-in")).toBe(true));
    dispatch("view.zoom-in");
    expect(state().zoom()).toBe(stepZoom(1, 1));

    router.navigate({ kind: "reader", projectId: "p1", citekey: "k1", mode: "highlights" }, { replace: true });
    await vi.waitFor(() => expect(hasHandler("view.zoom-in")).toBe(false));
    const zoomed = state().zoom();
    dispatch("view.zoom-out");
    pressKey(document.body, "mod+-");
    expect(state().zoom()).toBe(zoomed);
    r.unmount();
  });

  it("plain letters never act in a text field or menu while a pill shows", async () => {
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    const quote = vi.fn();
    const [list] = createSignal<HighlightDto[]>([highlight()]);
    const state = createReaderState({ page: 0, tool: "highlight" });
    state.setSelected("h1");
    const store = {
      highlights: () => ({ data: list(), loading: false, error: null }),
      updateHighlight: async () => highlight(),
      deleteHighlight: async () => true,
      createHighlight: async () => null,
    } as unknown as PaperStore;
    const r = render(() => (
      <PdfView store={store} doc={doc()} state={state} variant="reader" initialPage={0} quoteLabel="Quote" onQuote={quote} />
    ));
    const input = document.createElement("input");
    document.body.append(input);
    pressKey(input, "q");
    expect(quote).not.toHaveBeenCalled();
    input.remove();
    const menu = document.createElement("div");
    menu.setAttribute("role", "menu");
    const item = document.createElement("button");
    menu.append(item);
    document.body.append(menu);
    pressKey(item, "q");
    expect(quote).not.toHaveBeenCalled();
    menu.remove();
    r.unmount();
  });
});

const COLORS: Record<string, HighlightColor> = {
  "reader.highlight-1": "yellow",
  "reader.highlight-2": "green",
  "reader.highlight-3": "blue",
  "reader.highlight-4": "pink",
};


