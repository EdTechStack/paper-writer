/**
 * UI state of one reader instance (02A full window or the 03H pane), shared
 * by the PDF column, the margin notes and the toolbar. Scroll position is not
 * a signal (120 fps): listeners get it imperatively once per frame.
 */
import { createSignal, type Accessor, type Setter } from "solid-js";
import type { FindHit } from "~/ipc/client";
import type { Box, PageBox } from "./geometry";

export type Tool = "select" | "highlight" | "comment" | "area";

/** A section note being written (Comment tool / ⌥-drag): bracket + composer. */
export type SectionDraft = { page: number; rects: Box[]; text: string; section: string | null };

/** Page geometry published by the PDF column (content px of its scroller). */
export type ColumnGeometry = {
  boxes: PageBox[];
  k: number;
  /** Left edge of each page in the scroller content. */
  lefts: number[];
  /** Column's left edge relative to the reader body (margin leaders). */
  offsetLeft: number;
  /** Column width (px). */
  width: number;
  viewport: number;
};

export type ScrollFrame = { top: number; left: number };

/** A running pinch: the page column is only transformed (GPU), never re-laid out. */
export type PinchView = { ratio: number; x: number; y: number };

export type FindState = { open: boolean; query: string; hits: FindHit[]; active: number; searching: boolean };

export type ReaderState = {
  tool: Accessor<Tool>;
  setTool: Setter<Tool>;
  zoom: Accessor<number>;
  setZoom: Setter<number>;
  page: Accessor<number>;
  setPage: Setter<number>;
  visible: Accessor<number[]>;
  setVisible: Setter<number[]>;
  selected: Accessor<string | null>;
  setSelected: Setter<string | null>;
  /** Highlight whose margin card is in note-edit mode. */
  editing: Accessor<string | null>;
  setEditing: Setter<string | null>;
  /** A zoom gesture is changing the page scale (cards jump to their slots, no springs). */
  zooming: Accessor<boolean>;
  setZooming: Setter<boolean>;
  /** Live pinch transform in content px (ratio about `x`/`y`); `null` when no pinch runs. */
  pinch: Accessor<PinchView | null>;
  setPinch: Setter<PinchView | null>;
  /**
   * The next zoom change comes from a control (pager −/+/typed value, ⌘±) and
   * springs visually; resizes and pinch releases commit without it.
   */
  springNextZoom: () => void;
  /** PdfView: read and clear the flag when the zoom commits. */
  takeZoomSpring: () => boolean;
  draft: Accessor<SectionDraft | null>;
  setDraft: Setter<SectionDraft | null>;
  /** Text column edges per page (pt) from the text layer: leader dots sit at `right`, section brackets at `left`. */
  textRight: Accessor<Record<number, { left: number; right: number }>>;
  setTextRight: Setter<Record<number, { left: number; right: number }>>;
  geometry: Accessor<ColumnGeometry | null>;
  setGeometry: Setter<ColumnGeometry | null>;
  find: Accessor<FindState>;
  setFind: Setter<FindState>;
  /** Scroll the column to a page (0-based) and an optional pt offset inside it. */
  goTo: (page: number, yPt?: number) => void;
  setGoTo: (fn: (page: number, yPt?: number) => void) => void;
  onScroll: (fn: (f: ScrollFrame) => void) => () => void;
  emitScroll: (f: ScrollFrame) => void;
  lastScroll: () => ScrollFrame;
};

export function createReaderState(init: { zoom?: number; page?: number; tool?: Tool } = {}): ReaderState {
  const [tool, setTool] = createSignal<Tool>(init.tool ?? "highlight");
  const [zoom, setZoom] = createSignal(init.zoom ?? 1);
  const [page, setPage] = createSignal(init.page ?? 0);
  const [visible, setVisible] = createSignal<number[]>([], { equals: (a, b) => a.length === b.length && a.every((v, i) => v === b[i]) });
  const [selected, setSelected] = createSignal<string | null>(null);
  const [editing, setEditing] = createSignal<string | null>(null);
  const [zooming, setZooming] = createSignal(false);
  const [pinch, setPinch] = createSignal<PinchView | null>(null);
  const [draft, setDraft] = createSignal<SectionDraft | null>(null);
  const [geometry, setGeometry] = createSignal<ColumnGeometry | null>(null);
  const [textRight, setTextRight] = createSignal<Record<number, { left: number; right: number }>>({});
  const [find, setFind] = createSignal<FindState>({ open: false, query: "", hits: [], active: 0, searching: false });
  const listeners = new Set<(f: ScrollFrame) => void>();
  let last: ScrollFrame = { top: 0, left: 0 };
  let goToImpl: (page: number, yPt?: number) => void = () => {};
  let zoomSpring = false;
  return {
    tool,
    setTool,
    zoom,
    setZoom,
    page,
    setPage,
    visible,
    setVisible,
    selected,
    setSelected,
    editing,
    setEditing,
    zooming,
    setZooming,
    pinch,
    setPinch,
    springNextZoom: () => {
      zoomSpring = true;
    },
    takeZoomSpring: () => {
      const v = zoomSpring;
      zoomSpring = false;
      return v;
    },
    draft,
    setDraft,
    geometry,
    textRight,
    setTextRight,
    setGeometry,
    find,
    setFind,
    goTo: (p, y) => goToImpl(p, y),
    setGoTo: (fn) => (goToImpl = fn),
    onScroll(fn) {
      listeners.add(fn);
      fn(last);
      return () => listeners.delete(fn);
    },
    emitScroll(f) {
      last = f;
      for (const l of listeners) l(f);
    },
    lastScroll: () => last,
  };
}
