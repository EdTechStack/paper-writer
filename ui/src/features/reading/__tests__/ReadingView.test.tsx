import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { PaperRow, ReadingQueue, ReadingRow } from "~/ipc/client";
import { takeZoomSource } from "~/design/motion";
import { resetReaderStoresForTests } from "~/features/reader/store";
import { pauseShortcuts, resetShortcut, resetShortcutsForTests, setShortcut } from "~/shell/shortcuts";
import { ReadingView } from "../ReadingView";
import { resetReadingStoreForTests } from "../store";
import { pressKey } from "../../write/__tests__/keyEvents";

function row(citekey: string, title: string, page = 0, state: PaperRow["reading"] = "unread"): ReadingRow {
  const paper: PaperRow = {
    project_id: "p1",
    citekey,
    title,
    authors_short: "Abernathy, Ferraro, Hargrove, et al.",
    year: 2020,
    venue: "NeurIPS",
    reading: state,
    percent: 21,
    cited_in: [],
    highlight_count: 3,
    note_count: 0,
    added: "2026-11-14T08:00:00Z",
    thumb_url: null,
    has_pdf: true,
    attachment_status: "present",
    pdf_sha: null,
    is_new: false,
    needs_review: false,
    project_title: null,
    search_match: null,
  };
  return {
    paper,
    reading: { state, page, max_page: page, percent: 21, last_opened: "2026-11-14T10:00:00Z", seconds_read: 840, queue_position: null },
    page_count: 19,
    highlight_hints: ["yellow"],
  };
}

const QUEUE: ReadingQueue = {
  in_progress: [row("abernathy2020selecting", "Retrieval-Grounded Generation", 3, "in_progress")],
  up_next: [row("dunsmore2023external", "Gadget"), row("dagnino2023fewshot", "Compass"), row("dahlgren2020tokenlevel", "Mosaic")],
  to_read_total: 3,
};

let reorders: string[][] = [];
let queueCalls = 0;

beforeEach(() => {
  reorders = [];
  queueCalls = 0;
  mockCommands({
    shortcuts_set: () => ({}),
    menu_set_shortcuts: () => null,
    reading_queue: () => {
      queueCalls += 1;
      return QUEUE;
    },
    library_collections: () => [],
    reading_reorder: (a) => void reorders.push(a.citekeys as string[]),
    library_paper: () => {
      throw "not needed";
    },
    reader_open: () => {
      throw "not needed";
    },
    highlights_list: () => [],
    outline_get: () => ({ chapters: [], parts_before: [], parts_after: [] }),
  });
});

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  resetReaderStoresForTests();
  resetReadingStoreForTests();
});

describe("Reading queue (01D)", () => {
  it("shows in progress and up next with page/progress text", async () => {
    render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    await screen.findByText("Gadget");
    expect(screen.getByText("In progress")).toBeTruthy();
    expect(screen.getAllByText("Retrieval-Grounded Generation").length).toBeGreaterThan(0);
    expect(screen.getAllByText(/page 4 of 19/).length).toBeGreaterThan(0);
    expect(screen.getByText("Drag to reorder")).toBeTruthy();
  });

  it("keeps the loaded queue on the first frame after coming back", async () => {
    const first = render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    await screen.findByText("Gadget");
    first.unmount();
    expect(queueCalls).toBe(1);

    render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    // Synchronous: the remounted view already has the cached queue
    // (the quiet refetch below it may update progress, never show a spinner).
    expect(screen.getByText("Gadget")).toBeTruthy();
    expect(screen.getByText("In progress")).toBeTruthy();
    expect(screen.queryByRole("status", { name: "Loading" })).not.toBeInTheDocument();
  });

  it("marks the reading row as the A3 zoom source", async () => {
    render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    const title = (await screen.findAllByText("Retrieval-Grounded Generation"))[0]!;
    const rowEl = title.closest("[tabindex]") as HTMLElement;
    fireEvent.dblClick(rowEl);

    expect(takeZoomSource()?.el).toBe(rowEl);
  });

  it("reorders up next with ⌥↓ and writes the queue order", async () => {
    render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    const toolwright = (await screen.findByText("Gadget")).closest("[tabindex]") as HTMLElement;
    fireEvent.keyDown(toolwright, { key: "ArrowDown", code: "ArrowDown", altKey: true });
    await waitFor(() => expect(reorders).toEqual([["dagnino2023fewshot", "dunsmore2023external", "dahlgren2020tokenlevel"]]));
    // Optimistic: the row moved right away.
    const keys = () => [...document.querySelectorAll("[data-next-key]")].map((el) => el.getAttribute("data-next-key"));
    expect(keys()).toEqual(["dagnino2023fewshot", "dunsmore2023external", "dahlgren2020tokenlevel"]);
  });

  it("move up/down follow the map, old keys do nothing, reset restores, paused does nothing", async () => {
    render(() => <ReadingView route={{ kind: "project", projectId: "p1", view: "reading" }} />);
    await screen.findByText("Gadget");
    const rowEl = (key: string) => document.querySelector(`[data-next-key="${key}"]`) as HTMLElement;
    const keys = () => [...document.querySelectorAll("[data-next-key]")].map((el) => el.getAttribute("data-next-key"));
    const FREE = "shift+f8";
    // Selected row moves down with the new key.
    const gadget = rowEl("dunsmore2023external");
    fireEvent.click(gadget);
    await setShortcut("reading.move-down", FREE);
    pressKey(gadget, FREE);
    await waitFor(() => expect(reorders).toEqual([["dagnino2023fewshot", "dunsmore2023external", "dahlgren2020tokenlevel"]]));
    expect(keys()).toEqual(["dagnino2023fewshot", "dunsmore2023external", "dahlgren2020tokenlevel"]);
    // Old Alt+Down does nothing now.
    reorders = [];
    pressKey(rowEl("dunsmore2023external"), "alt+down");
    await new Promise((r) => setTimeout(r, 0));
    expect(reorders).toEqual([]);
    // Reset brings Alt+Down back.
    await resetShortcut("reading.move-down");
    pressKey(rowEl("dunsmore2023external"), "alt+down");
    await waitFor(() => expect(reorders).toEqual([["dagnino2023fewshot", "dahlgren2020tokenlevel", "dunsmore2023external"]]));
    // Move up with a new key; old Alt+Up dead.
    reorders = [];
    fireEvent.click(rowEl("dahlgren2020tokenlevel"));
    await setShortcut("reading.move-up", FREE);
    pressKey(rowEl("dahlgren2020tokenlevel"), "alt+up");
    await new Promise((r) => setTimeout(r, 0));
    expect(reorders).toEqual([]);
    pressKey(rowEl("dahlgren2020tokenlevel"), FREE);
    await waitFor(() => expect(reorders).toEqual([["dahlgren2020tokenlevel", "dagnino2023fewshot", "dunsmore2023external"]]));
    await resetShortcut("reading.move-up");
    // Paused shortcuts move nothing.
    reorders = [];
    const resume = pauseShortcuts();
    pressKey(rowEl("dahlgren2020tokenlevel"), "alt+down");
    await new Promise((r) => setTimeout(r, 0));
    expect(reorders).toEqual([]);
    resume();
  });
});
