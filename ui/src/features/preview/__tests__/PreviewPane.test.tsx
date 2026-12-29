import { render, screen, waitFor } from "@solidjs/testing-library";
import type { Jump } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setCursorSync, setEditorNav, type EditorTarget } from "~/features/write/seams";
import { setWriteSessionForTests } from "~/features/write/session";
import { demoPageText, demoSession } from "../demo";
import { DOUBLE_CLICK_MS } from "../gestures";
import { resetHintsForTests } from "../hints";
import { GAP_PAGE } from "../api";
import { PreviewPane, setPreviewDemo } from "../PreviewPane";
import { clearPageTextCache } from "../textLayer";
import { resetShortcut, resetShortcutsForTests, setShortcut } from "~/shell/shortcuts";
import { dispatch, hasHandler } from "~/shell/actions";

const PID = "p-preview";

/** A press on `el`: mousedown + mouseup (`detail` = click count), moved by `dx`/`dy`. */
function press(el: Element, x: number, y: number, o: { dx?: number; dy?: number; detail?: number; meta?: boolean } = {}) {
  const detail = o.detail ?? 1;
  el.dispatchEvent(new MouseEvent("mousedown", { button: 0, clientX: x, clientY: y, detail, bubbles: true }));
  el.dispatchEvent(
    new MouseEvent("mouseup", { button: 0, clientX: x + (o.dx ?? 0), clientY: y + (o.dy ?? 0), detail, metaKey: o.meta, bubbles: true }),
  );
}

function rect(el: HTMLElement, width: number, height: number) {
  el.getBoundingClientRect = () => ({ left: 0, top: 0, width, height, right: width, bottom: height, x: 0, y: 0, toJSON() {} });
}

function setup(opts: { stale?: boolean; jump?: Jump | null; hintsSeen?: string[] } = {}) {
  const calls: Record<string, unknown[]> = {};
  const log = (cmd: string) => (args: Record<string, unknown>) => {
    (calls[cmd] ??= []).push(args);
    if (cmd === "engine_jump_from_click") return opts.jump ?? null;
    if (cmd === "engine_jump_from_cursor") return [{ page: 0, x_pt: 70, top_pt: 100, bottom_pt: 140, cursor_x_pt: 80, cursor_y_pt: 120 }];
    return null;
  };
  mockCommands({
    engine_viewport: log("engine_viewport"),
    engine_jump_from_click: log("engine_jump_from_click"),
    engine_jump_from_cursor: log("engine_jump_from_cursor"),
    ui_hints_seen: () => opts.hintsSeen ?? [],
    ui_hint_mark_seen: log("ui_hint_mark_seen"),
  });
  setWriteSessionForTests(PID, demoSession(PID, { stale: opts.stale, builtAt: new Date(Date.now() - 120_000).toISOString() }));
  // jsdom cannot decode images: resolve page URLs to inert strings.
  setPreviewDemo({ url: (_p, page, hash) => `about:blank#${page}-${hash}`, text: (_p, page, hash) => demoPageText(page, hash) });
  return calls;
}

function frame() {
  return new Promise<void>((r) => requestAnimationFrame(() => r()));
}

/** The page scroller (the pill shares the "Pages" label). */
function scrollerOf(): HTMLElement {
  const root = screen.getByLabelText("Preview");
  const el = [...root.querySelectorAll<HTMLElement>('[aria-label="Pages"]')].find((e) => e.querySelector("[data-page]"));
  if (!el) throw new Error("preview scroller missing");
  el.getBoundingClientRect = () => ({ left: 0, top: 0, width: 696, height: 832, right: 696, bottom: 832, x: 0, y: 0, toJSON() {} });
  return el;
}

function fireGesture(el: HTMLElement, type: string, scale: number) {
  const e = new Event(type, { bubbles: true, cancelable: true });
  Object.assign(e, { scale, clientX: 100, clientY: 100 });
  el.dispatchEvent(e);
}

afterEach(() => {
  clearMocks();
  resetShortcutsForTests({});
  setWriteSessionForTests(PID, null);
  setPreviewDemo(null);
  setCursorSync(null);
  setEditorNav(null);
  resetHintsForTests();
  clearPageTextCache();
  getSelection()?.removeAllRanges();
});

describe("PreviewPane", () => {
  it("pane: header, virtualized pages and the page pill", () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    expect(screen.getByText("Preview")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Open preview in a new window/ })).toBeInTheDocument();
    const frames = document.querySelectorAll("[data-page]");
    expect(frames.length).toBeGreaterThan(0);
    expect(frames.length).toBeLessThan(42);
    expect(screen.getByText("1 / 42")).toBeInTheDocument();
    // 03A: the pane pill carries the zoom controls too (05a rule 7).
    expect(screen.getByRole("button", { name: "Zoom out" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Zoom in" })).toBeInTheDocument();
  });

  it("stale build: chip with the build age (03E)", () => {
    setup({ stale: true });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    expect(screen.getByText(/Showing last successful build/)).toBeInTheDocument();
    expect(screen.getByText(/2 min ago/)).toBeInTheDocument();
  });

  it("tab: zoom controls in the pill; ⌘+ zooms in, ⌘0 fits width", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="window" />);
    expect(screen.getByText("100%")).toBeInTheDocument();
    const root = screen.getByLabelText("Preview");
    root.dispatchEvent(new KeyboardEvent("keydown", { key: "=", metaKey: true, bubbles: true }));
    await waitFor(() => expect(screen.getByText("125%")).toBeInTheDocument());
    screen.getByRole("button", { name: "Zoom out" }).click();
    await waitFor(() => expect(screen.getByText("100%")).toBeInTheDocument());
  });

  it("registers the zoom actions and runs a key and its menu action as one zoom step", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="window" />);
    expect(hasHandler("view.zoom-in")).toBe(true);
    const root = screen.getByLabelText("Preview");
    root.dispatchEvent(new KeyboardEvent("keydown", { key: "=", code: "Equal", metaKey: true, bubbles: true }));
    await waitFor(() => expect(screen.getByText("125%")).toBeInTheDocument());
    dispatch("view.zoom-in", "menu");
    expect(screen.getByText("125%")).toBeInTheDocument();
  });

  it("tab: zoom keys follow the shortcut store (new key works, old key dead, reset restores)", async () => {
    setup();
    mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
    render(() => <PreviewPane projectId={PID} variant="window" />);
    const root = screen.getByLabelText("Preview");
    const zoomIn = () => root.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", metaKey: true, altKey: true, bubbles: true }));
    await setShortcut("view.zoom-in", "mod+alt+z");
    root.dispatchEvent(new KeyboardEvent("keydown", { key: "=", code: "Equal", metaKey: true, bubbles: true }));
    expect(screen.getByText("100%")).toBeInTheDocument();
    zoomIn();
    await waitFor(() => expect(screen.getByText("125%")).toBeInTheDocument());
    screen.getByRole("button", { name: "Zoom out" }).click();
    await waitFor(() => expect(screen.getByText("100%")).toBeInTheDocument());
    await resetShortcut("view.zoom-in");
    root.dispatchEvent(new KeyboardEvent("keydown", { key: "=", code: "Equal", metaKey: true, bubbles: true }));
    await waitFor(() => expect(screen.getByText("125%")).toBeInTheDocument());
  });

  it("pinch transforms the pages during the gesture and commits the zoom once on release", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="window" />);
    const scroller = scrollerOf();
    const content = scroller.firstElementChild as HTMLElement;
    const page = document.querySelector<HTMLElement>("[data-page]")!;
    const width = page.style.width;

    fireGesture(scroller, "gesturestart", 1);
    fireGesture(scroller, "gesturechange", 1.5);
    await frame();
    // GPU only: the bitmaps are scaled, the layout and the zoom state stay put.
    expect(content.style.transform).toMatch(/^scale\(1\.5/);
    expect(page.style.width).toBe(width);
    expect(screen.getByText("100%")).toBeInTheDocument();

    fireGesture(scroller, "gestureend", 1);
    await waitFor(() => expect(screen.getByText("150%")).toBeInTheDocument());
    expect(content.style.transform).toBe("");
    expect(page.style.width).not.toBe(width);
  });

  it("ctrl+wheel during a gesture does not compound the zoom", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="window" />);
    const scroller = scrollerOf();
    const content = scroller.firstElementChild as HTMLElement;

    fireGesture(scroller, "gesturestart", 1);
    fireGesture(scroller, "gesturechange", 1.4);
    await frame();
    scroller.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ctrlKey: true, deltaY: -40, clientX: 100, clientY: 100 }));
    await frame();
    expect(content.style.transform).toMatch(/^scale\(1\.4/);

    fireGesture(scroller, "gestureend", 1);
    await waitFor(() => expect(screen.getByText("140%")).toBeInTheDocument());
  });

  it("ctrl+wheel (pinch without gesture events) commits once the wheel settles", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="window" />);
    const scroller = scrollerOf();
    const content = scroller.firstElementChild as HTMLElement;
    for (let i = 0; i < 2; i++) {
      scroller.dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ctrlKey: true, deltaY: -20, clientX: 100, clientY: 100 }));
      await frame();
    }
    expect(content.style.transform).not.toBe("");
    expect(screen.getByText("100%")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("149%")).toBeInTheDocument());
    expect(content.style.transform).toBe("");
  });

  it("spread: shows only the requested pages, overlays with labels, no pill", () => {
    setup();
    render(() => (
      <PreviewPane
        projectId={PID}
        variant="spread"
        pages={() => [0, 1]}
        overlays={() => [{ page: 0, x_pt: 50, y_pt: 260, width_pt: 480, height_pt: 60, label: "Title" }]}
        header={<span>Preview ● Live</span>}
      />
    ));
    expect(document.querySelectorAll("[data-page]")).toHaveLength(2);
    expect(screen.getByText("Title")).toBeInTheDocument();
    expect(screen.getByText("Preview ● Live")).toBeInTheDocument();
    expect(screen.queryByText(/\/ 42/)).toBeNull();
  });

  it("spread: GAP_PAGE is drawn once as an empty page (no image)", () => {
    setup();
    const hits: unknown[] = [];
    render(() => <PreviewPane projectId={PID} variant="spread" pages={() => [0, GAP_PAGE, GAP_PAGE, 40]} onPageClick={(h) => hits.push(h)} />);
    const shown = [...document.querySelectorAll<HTMLElement>("[data-page]")].map((e) => e.dataset.page);
    expect(shown.filter((p) => p === "gap")).toHaveLength(1);
    expect(shown).toContain("0");
    expect(shown).toContain("40");
    const gap = document.querySelector<HTMLElement>('[data-page="gap"]')!;
    expect(gap.querySelector('[role="img"]')).toBeNull();
    expect(gap.getAttribute("aria-hidden")).toBe("true");
  });

  it("click on a page jumps to the source through editorNav (flash)", async () => {
    setup({ jump: { kind: "source", path: "chapters/03-retrieval.typ", offset: 120, line: 24, col: 3 } });
    const opened: EditorTarget[] = [];
    setEditorNav({ open: (t) => void opened.push(t) });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    const frame = document.querySelector<HTMLElement>('[data-page="0"]')!;
    rect(frame, 595.28, 841.89);
    press(frame, 100, 200, { dx: 1 });
    await waitFor(() => expect(opened).toEqual([{ path: "chapters/03-retrieval.typ", offset: 120, flash: true }]), { timeout: 3000 });
  });

  it("onJump can take over the click (04A focuses a field)", async () => {
    const calls = setup({ jump: { kind: "source", path: "template.typ", offset: 10, line: 1, col: 1 } });
    const opened: EditorTarget[] = [];
    setEditorNav({ open: (t) => void opened.push(t) });
    const handled: Jump[] = [];
    render(() => <PreviewPane projectId={PID} variant="spread" pages={() => [0, 1]} onJump={(j) => (handled.push(j), true)} />);
    const frame = document.querySelector<HTMLElement>('[data-page="0"]')!;
    rect(frame, 340, 481);
    press(frame, 170, 150);
    await waitFor(() => expect(handled).toHaveLength(1), { timeout: 3000 });
    expect(opened).toEqual([]);
    const args = calls.engine_jump_from_click![0] as { page: number; xPt: number; yPt: number };
    expect(args.page).toBe(0);
    expect(args.xPt).toBeCloseTo(297.64, 1);
  });

  it("a drag on the page is not a click", async () => {
    const calls = setup({ jump: null });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    const frame = document.querySelector<HTMLElement>('[data-page="0"]')!;
    press(frame, 100, 200, { dx: 40, dy: 60 });
    press(frame, 100, 200, { dx: 4 });
    await new Promise((r) => setTimeout(r, DOUBLE_CLICK_MS + 100));
    expect(calls.engine_jump_from_click).toBeUndefined();
  });

  it("double and triple click select without jumping", async () => {
    const calls = setup({ jump: { kind: "source", path: "chapters/03-retrieval.typ", offset: 1, line: 1, col: 1 } });
    const opened: EditorTarget[] = [];
    setEditorNav({ open: (t) => void opened.push(t) });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    const frame = document.querySelector<HTMLElement>('[data-page="0"]')!;
    press(frame, 100, 200, { detail: 1 });
    press(frame, 100, 200, { detail: 2 });
    press(frame, 100, 200, { detail: 3 });
    await new Promise((r) => setTimeout(r, DOUBLE_CLICK_MS + 150));
    expect(calls.engine_jump_from_click).toBeUndefined();
    expect(opened).toEqual([]);
  });

  it("Document Settings (onPageClick): reports the point, never jumps to the source", async () => {
    const calls = setup({ jump: { kind: "source", path: "template.typ", offset: 10, line: 1, col: 1 } });
    const opened: EditorTarget[] = [];
    setEditorNav({ open: (t) => void opened.push(t) });
    const hits: { page: number; x_pt: number; y_pt: number }[] = [];
    render(() => <PreviewPane projectId={PID} variant="spread" pages={() => [0, 1]} onPageClick={(h) => hits.push(h)} />);
    const frame = document.querySelector<HTMLElement>('[data-page="1"]')!;
    rect(frame, 340, 481);
    press(frame, 170, 240.5);
    await waitFor(() => expect(hits).toHaveLength(1), { timeout: 3000 });
    expect(hits[0]!.page).toBe(1);
    expect(hits[0]!.x_pt).toBeCloseTo(297.64, 1);
    expect(hits[0]!.y_pt).toBeCloseTo(420.95, 1);
    await new Promise((r) => setTimeout(r, 50));
    expect(opened).toEqual([]);
    expect(calls.engine_jump_from_click).toBeUndefined();
  });

  it("visible pages get a text layer; ⌘A selects the page, ⌘C copies it with line breaks", async () => {
    setup();
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    await waitFor(() => expect(document.querySelector('[data-page="1"] [data-text-layer] span')).not.toBeNull(), { timeout: 1500 });
    // Rendered (overscan) but not visible ± 1: no text layer.
    expect(document.querySelector('[data-page="25"]')).not.toBeNull();
    expect(document.querySelector('[data-page="25"] [data-text-layer] span')).toBeNull();
    const root = screen.getByLabelText("Preview");
    root.dispatchEvent(new KeyboardEvent("keydown", { key: "a", metaKey: true, bubbles: true }));
    const sel = getSelection()!;
    expect(sel.isCollapsed).toBe(false);
    const data = new Map<string, string>();
    const copy = new Event("copy", { bubbles: true, cancelable: true }) as ClipboardEvent;
    Object.defineProperty(copy, "clipboardData", { value: { setData: (t: string, v: string) => data.set(t, v) } });
    document.dispatchEvent(copy);
    // The current page is the title page.
    expect(data.get("text/plain")).toBe("When to Retrieve: Adaptive Retrieval\nfor Grounded Language Generation\nLena Hoffmann");
    expect(copy.defaultPrevented).toBe(true);
  });

  it("the first drag-select in a project shows the hint pill, once", async () => {
    const calls = setup();
    const { unmount } = render(() => <PreviewPane projectId={PID} variant="pane" />);
    await waitFor(() => expect(document.querySelector('[data-page="1"] [data-text-layer] span')).not.toBeNull(), { timeout: 1500 });
    const dragSelect = () => {
      // The second render replaces the text layer: always use the current span.
      const span = document.querySelector('[data-page="1"] [data-text-layer] span')!;
      const r = document.createRange();
      r.selectNodeContents(span);
      getSelection()!.removeAllRanges();
      getSelection()!.addRange(r);
      press(span, 80, 120, { dx: 60 });
    };
    dragSelect();
    await waitFor(() => expect(screen.getByText("Click to jump to the source · drag to select")).toBeInTheDocument());
    expect(calls.ui_hint_mark_seen).toEqual([{ projectId: PID, hint: "preview-select" }]);
    unmount();
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    await waitFor(() => expect(document.querySelector('[data-page="1"] [data-text-layer] span')).not.toBeNull(), { timeout: 1500 });
    dragSelect();
    await new Promise((r) => setTimeout(r, 50));
    expect(screen.queryByText("Click to jump to the source · drag to select")).toBeNull();
    expect(calls.ui_hint_mark_seen).toHaveLength(1);
  }, 15_000);

  it("a project whose hint was seen never shows it", async () => {
    setup({ hintsSeen: ["preview-select"] });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    await waitFor(() => expect(document.querySelector('[data-page="1"] [data-text-layer] span')).not.toBeNull(), { timeout: 1500 });
    const span = document.querySelector('[data-page="1"] [data-text-layer] span')!;
    const r = document.createRange();
    r.selectNodeContents(span);
    getSelection()!.addRange(r);
    press(span, 80, 120, { dx: 60 });
    await new Promise((res) => setTimeout(res, 50));
    expect(screen.queryByText("Click to jump to the source · drag to select")).toBeNull();
  });

  it("cursor moves draw the sync bar (debounced 60 ms), grey while stale", async () => {
    setup({ stale: true });
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    setCursorSync({ projectId: PID, path: "chapters/03-retrieval.typ", offset: 5 });
    setCursorSync({ projectId: PID, path: "chapters/03-retrieval.typ", offset: 6 });
    await waitFor(() => expect(document.querySelector('[data-page="0"] [class*="syncBar"]')).not.toBeNull(), { timeout: 1000 });
    expect(document.querySelector('[data-page="0"] [class*="syncBarStale"]')).not.toBeNull();
  });
});

describe("PreviewPane states (09S)", () => {
  it("shows one inline card with Retry when the writing engine is missing", () => {
    setup();
    setWriteSessionForTests(PID, demoSession(PID, { engineInstalled: false }));
    render(() => <PreviewPane projectId={PID} variant="pane" />);
    expect(screen.getByText("The preview needs the writing engine")).toBeInTheDocument();
    expect(screen.getByText(/Typst 0\.15\.1\. It downloads once/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Retry" })).toBeInTheDocument();
  });
});
