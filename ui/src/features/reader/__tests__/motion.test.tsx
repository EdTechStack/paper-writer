/**
 * 05b research slice: C6 paint-in + margin-note grow, B6 bar ref plumbing.
 */
import { render, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import type { HighlightDto, ReaderDoc } from "~/ipc/client";
import type { ColumnGeometry, ReaderState } from "../state";
import type { PaperStore } from "../store";
import { FindBar } from "../FindBar";
import { MarginNotes } from "../MarginNotes";
import { PdfPage } from "../PdfPage";
import { SelectionPill } from "../SelectionPill";

const paints: Array<{ from?: string }> = [];
const moves: Array<Record<string, unknown>> = [];

vi.mock("~/design/motion", () => ({
  paintIn: (_el: HTMLElement, from?: string) => {
    paints.push({ from });
  },
  move: (_el: HTMLElement, to: Record<string, unknown>) => {
    moves.push(to);
    return { finished: Promise.resolve(), state: "finished" };
  },
  setInstant: () => {},
}));

class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}
globalThis.ResizeObserver = FakeResizeObserver as unknown as typeof ResizeObserver;

const highlight = (id: string, y0: number): HighlightDto => ({
  id,
  citekey: "abernathy2020selecting",
  kind: "text",
  page: 0,
  color: "yellow",
  text: `quote ${id}`,
  rects: [{ x0: 100, y0, x1: 300, y1: y0 + 12 }],
  section: null,
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-11-10T10:00:00Z",
  edited: null,
  not_found: false,
});

function geometry(): ColumnGeometry {
  return {
    boxes: [{ page: 0, top: 28, height: 792, width: 612, w: 612, h: 792 }],
    k: 1,
    lefts: [0],
    offsetLeft: 0,
    width: 1000,
    viewport: 900,
  };
}

beforeEach(() => {
  paints.length = 0;
  moves.length = 0;
});

describe("Reader motion (05b research)", () => {
  it("C6: a newly created highlight paints in from the left", async () => {
    render(() => (
      <PdfPage
        projectId="p1"
        sha="s"
        box={{ page: 0, w: 100, h: 100, top: 0, width: 100, height: 100 }}
        left={0}
        k={1}
        scale={null}
        text={false}
        highlights={[highlight("fresh", 10)]}
        fresh={new Set(["fresh"])}
        selected={null}
        hits={[]}
        activeHit={null}
        draft={null}
        area={null}
        textLeft={null}
      />
    ));
    await waitFor(() => expect(paints).toEqual([{ from: "left" }]));
  });

  it("C6: a new margin card grows from its highlight", async () => {
    const [data, setData] = createSignal([highlight("a", 100)]);
    const store = { highlights: () => ({ data: data(), loading: false, error: null }) } as unknown as PaperStore;
    const doc = { page_count: 4 } as ReaderDoc;
    const state = {
      geometry,
      visible: () => [0],
      page: () => 0,
      textRight: () => ({ 0: { left: 60, right: 540 } }),
      draft: () => null,
      selected: () => null,
      editing: () => null,
      zooming: () => false,
      pinch: () => null,
      setSelected: () => {},
      setEditing: () => {},
      onScroll: () => () => {},
      lastScroll: () => ({ top: 0, left: 0 }),
    } as unknown as ReaderState;
    render(() => <MarginNotes store={store} doc={doc} state={state} />);
    setData([highlight("a", 100), highlight("b", 400)]);

    await waitFor(() => expect(moves.some((to) => "scale" in to)).toBe(true));
  });

  it("B6: bar owners receive the element ref for enter/exit", () => {
    let pillRef: HTMLElement | null = null;
    render(() => (
      <SelectionPill
        ref={(el) => (pillRef = el)}
        x={0}
        y={0}
        origin="bottom"
        mode="new"
        color={null}
        quoteLabel="Quote"
        onColor={() => {}}
        onNote={() => {}}
        onQuote={() => {}}
        onDelete={() => {}}
      />
    ));
    expect(pillRef).not.toBeNull();
    expect((pillRef as unknown as HTMLElement).className).toBeTruthy();
  });

  it("B6: the find bar exposes its element ref", () => {
    const state = {
      find: () => ({ open: true, query: "", hits: [], active: 0, searching: false }),
      setFind: () => {},
    } as unknown as ReaderState;
    const doc = { project_id: "p1", sha: "s" } as ReaderDoc;
    let barRef: HTMLElement | null = null;
    render(() => <FindBar ref={(el) => (barRef = el)} doc={doc} state={state} />);
    expect(barRef).not.toBeNull();
  });
});
