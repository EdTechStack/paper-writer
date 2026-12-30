import { afterEach, describe, expect, it, vi } from "vitest";
import { attachDragSelect, hitTestText, registerTextLayer, type TextBox } from "./dragSelect";

const box = (text: string, x: number, y: number, w: number, line: number): TextBox => ({ text, x, y, w, h: 12, line });

// Two lines with an 8 pt gap.
const words = [box("Alpha", 10, 100, 40, 0), box("Beta", 55, 100, 40, 0), box("Gamma", 10, 120, 50, 1), box("Delta", 65, 120, 40, 1)];

describe("nearest text position of a drag", () => {
  it("keeps the character under the pointer when it is a little above or below the line", () => {
    const on = hitTestText(words, 75, 106);
    expect(on).toEqual({ index: 1, offset: 2 });
    expect(hitTestText(words, 75, 97)).toEqual(on);
    expect(hitTestText(words, 75, 115)).toEqual(on);
  });

  it("changes the line in the middle of the gap, never the place in the line", () => {
    expect(hitTestText(words, 80, 115)!.index).toBe(1);
    expect(hitTestText(words, 80, 117)!.index).toBe(3);
  });

  it("ends at the line's edges beside the text", () => {
    expect(hitTestText(words, 0, 106)).toEqual({ index: 0, offset: 0 });
    expect(hitTestText(words, 400, 106)).toEqual({ index: 1, offset: 4 });
  });

  it("goes to the end far below the last line and to the start far above the first", () => {
    expect(hitTestText(words, 20, 400)).toEqual({ index: 3, offset: 5 });
    expect(hitTestText(words, 80, 10)).toEqual({ index: 0, offset: 0 });
  });

  it("stays in the pointer's column, also between two of its lines", () => {
    const paper = [
      box("left one", 10, 100, 90, 0),
      box("short", 10, 120, 30, 1),
      box("left three", 10, 140, 90, 2),
      // The right column's lines sit between the left ones.
      box("right one", 120, 110, 90, 3),
      box("right two", 120, 130, 90, 4),
    ];
    expect(hitTestText(paper, 160, 104)!.index).toBe(3);
    expect(hitTestText(paper, 160, 125)!.index).toBe(3);
    expect(hitTestText(paper, 160, 127)!.index).toBe(4);
    // Right of a short line, still in the left column.
    expect(hitTestText(paper, 90, 126)).toEqual({ index: 1, offset: 5 });
  });

  it("has no position on a page without text", () => {
    expect(hitTestText([], 10, 10)).toBeNull();
  });
});

describe("dragging over a page", () => {
  let detach: (() => void) | undefined;
  afterEach(() => {
    detach?.();
    document.body.replaceChildren();
    window.getSelection()?.removeAllRanges();
  });

  const rect = { left: 0, top: 0, right: 400, bottom: 600, width: 400, height: 600, x: 0, y: 0, toJSON: () => ({}) };
  function page(enabled?: (e: MouseEvent) => boolean) {
    const scroller = document.createElement("div");
    scroller.innerHTML = '<div data-page="0"><div data-text-layer></div></div>';
    document.body.append(scroller);
    const layer = scroller.querySelector<HTMLElement>("[data-text-layer]")!;
    for (const w of words) layer.append(Object.assign(document.createElement("span"), { textContent: `${w.text} ` }));
    registerTextLayer(layer, words);
    // Drawn at 200 %.
    Object.defineProperty(layer, "offsetWidth", { value: 200 });
    vi.spyOn(layer, "getBoundingClientRect").mockReturnValue(rect);
    vi.spyOn(scroller, "getBoundingClientRect").mockReturnValue(rect);
    detach = attachDragSelect(scroller, enabled);
    return layer;
  }
  const fire = (target: EventTarget, type: string, x: number, y: number, init: MouseEventInit = {}) => {
    const e = new MouseEvent(type, { bubbles: true, cancelable: true, button: 0, buttons: 1, detail: 1, clientX: x, clientY: y, ...init });
    target.dispatchEvent(e);
    return e;
  };
  const selected = () => window.getSelection()!.toString().replace(/\s+/g, " ").trim();

  it("selects from the press to the pointer and keeps the browser's own selection out", () => {
    const layer = page();
    fire(layer, "mousedown", 20, 212);
    // Just below the line.
    expect(fire(window, "mousemove", 190, 228).defaultPrevented).toBe(true);
    expect(selected()).toBe("Alpha Beta");
    // Backwards on the same line, a little lower than the press.
    fire(window, "mouseup", 190, 228);
    fire(layer, "mousedown", 190, 212);
    fire(window, "mousemove", 110, 216);
    expect(selected()).toBe("Beta");
  });

  it("stops at the release", () => {
    const layer = page();
    fire(layer, "mousedown", 20, 212);
    fire(window, "mousemove", 100, 212);
    fire(window, "mouseup", 100, 212);
    expect(selected()).toBe("Alpha");
    expect(fire(window, "mousemove", 190, 250).defaultPrevented).toBe(false);
    expect(selected()).toBe("Alpha");
  });

  it("leaves double clicks and refused presses to the browser", () => {
    const layer = page((e) => !e.altKey);
    fire(layer, "mousedown", 20, 212, { detail: 2 });
    expect(fire(window, "mousemove", 100, 212).defaultPrevented).toBe(false);
    fire(layer, "mousedown", 20, 212, { altKey: true });
    expect(fire(window, "mousemove", 100, 212).defaultPrevented).toBe(false);
  });
});
