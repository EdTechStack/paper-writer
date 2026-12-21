/**
 * 4c finding 8: while the reader zooms, the margin cards must follow the page
 * with no spring (springs restarted by every pinch event lag behind the page and
 * flicker). Content changes (a measured height, a focused card) still animate.
 */
import { render } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import type { HighlightDto, ReaderDoc } from "~/ipc/client";
import type { ColumnGeometry, PinchView, ReaderState } from "../state";
import type { PaperStore } from "../store";
import { MarginNotes } from "../MarginNotes";

const jumps: number[] = [];
const animations: number[] = [];

/** Replace the motion system: both helpers write the slot at once; `move` is recorded as a spring. */
vi.mock("~/design/motion", () => ({
  move: (el: HTMLElement, to: { y?: number }) => {
    animations.push(to.y ?? 0);
    el.style.transform = `translateY(${to.y ?? 0}px)`;
  },
  setInstant: (el: HTMLElement, to: { y?: number }) => {
    jumps.push(to.y ?? 0);
    el.style.transform = `translateY(${to.y ?? 0}px)`;
  },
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

function geometry(k: number): ColumnGeometry {
  return {
    boxes: [{ page: 0, top: 28, height: 792 * k, width: 612 * k, w: 612, h: 792 }],
    k,
    lefts: [0],
    offsetLeft: 0,
    width: 1000,
    viewport: 900,
  };
}

function fake(props: {
  geometry: () => ColumnGeometry;
  selected: () => string | null;
  editing: () => string | null;
  zooming?: () => boolean;
  pinch?: () => PinchView | null;
}) {
  // Accessors are kept as plain functions (a fake state, not JSX props).
  const accessors = { ...props };
  const store = {
    highlights: () => ({ data: [highlight("a", 100), highlight("b", 400)], loading: false, error: null }),
  } as unknown as PaperStore;
  const doc = { page_count: 4 } as ReaderDoc;
  const state = {
    geometry: () => accessors.geometry(),
    visible: () => [0],
    page: () => 0,
    textRight: () => ({ 0: { left: 60, right: 540 } }),
    draft: () => null,
    selected: () => accessors.selected(),
    editing: () => accessors.editing(),
    zooming: () => accessors.zooming?.() ?? false,
    pinch: () => accessors.pinch?.() ?? null,
    setSelected: () => {},
    setEditing: () => {},
    onScroll: () => () => {},
    lastScroll: () => ({ top: 0, left: 0 }),
  } as unknown as ReaderState;
  return { store, doc, state };
}

describe("margin cards while zooming (4c #8)", () => {
  beforeEach(() => {
    jumps.length = 0;
    animations.length = 0;
  });

  it("jumps to the new slot when the page geometry changes, no spring", () => {
    const [g, setG] = createSignal(geometry(1));
    const [sel] = createSignal<string | null>(null);
    const [edit] = createSignal<string | null>(null);
    const { doc, store, state } = fake({ geometry: g, selected: sel, editing: edit });
    render(() => <MarginNotes store={store} doc={doc} state={state} />);
    jumps.length = 0;

    setG(geometry(1.5));

    expect(animations).toEqual([]);
    expect(jumps.length).toBe(2);
    // Anchor y is the highlight's first line at the new k, lifted by the 20 px card inset.
    expect(jumps).toEqual([expect.closeTo(28 + 106 * 1.5 - 20, 5), expect.closeTo(28 + 406 * 1.5 - 20, 5)]);
  });

  it("still animates placement changes that come from content", () => {
    const [g] = createSignal(geometry(1));
    const [sel, setSel] = createSignal<string | null>(null);
    const [edit] = createSignal<string | null>(null);
    const { doc, store, state } = fake({ geometry: g, selected: sel, editing: edit });
    render(() => <MarginNotes store={store} doc={doc} state={state} />);
    jumps.length = 0;

    // Focusing a card changes the overlap resolution (content), not the page geometry.
    setSel("b");

    expect(jumps).toEqual([]);
    expect(animations.length).toBe(2);
  });

  it("follows a running pinch without scaling the card text", () => {
    const [g] = createSignal(geometry(1));
    const [sel] = createSignal<string | null>(null);
    const [edit] = createSignal<string | null>(null);
    const [pinch, setPinch] = createSignal<PinchView | null>(null);
    const { doc, store, state } = fake({ geometry: g, selected: sel, editing: edit, pinch });
    render(() => <MarginNotes store={store} doc={doc} state={state} />);
    const cards = [...document.querySelectorAll<HTMLElement>("[data-card]")];
    const layer = document.querySelector<HTMLElement>('[class*="marginLayer"]')!;
    const leaders = document.querySelector<SVGSVGElement>('[class*="leaders"]')!;

    // Ratio 2 about content y = 100: card a (114) → 128, card b (414) → 728.
    setPinch({ ratio: 2, x: 0, y: 100 });
    expect(cards[0]!.style.transform).toBe("translateY(128px)");
    expect(cards[1]!.style.transform).toBe("translateY(728px)");
    // The scroll translation lives in the per-card position now; the leaders scale with the page.
    expect(layer.style.transform).toBe("");
    expect(leaders.style.transform).toBe("translate(0px, 0px) scale(2)");
    expect(leaders.style.transformOrigin).toBe("0px 100px");

    // Release: the scroll translation and the untransformed slots come back.
    setPinch(null);
    expect(layer.style.transform).toBe("translateY(0px)");
    expect(cards[0]!.style.transform).toBe("translateY(114px)");
    expect(leaders.style.transform).toBe("translate(0px, 0px)");
  });

  it("keeps jumping while a zoom gesture is still running (height measurements included)", () => {
    const [g] = createSignal(geometry(1));
    const [sel, setSel] = createSignal<string | null>(null);
    const [edit] = createSignal<string | null>(null);
    const [zooming, setZooming] = createSignal(true);
    const { doc, store, state } = fake({ geometry: g, selected: sel, editing: edit, zooming });
    render(() => <MarginNotes store={store} doc={doc} state={state} />);
    jumps.length = 0;

    // A card's height arriving mid-gesture re-runs the layout with the same geometry.
    setSel("b");
    expect(animations).toEqual([]);
    expect(jumps.length).toBe(2);

    // Once the gesture settles, content changes animate again.
    setZooming(false);
    animations.length = 0;
    setSel(null);
    expect(animations.length).toBe(2);
  });
});
