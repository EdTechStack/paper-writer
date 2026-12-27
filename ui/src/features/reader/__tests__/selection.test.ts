import { describe, expect, it } from "vitest";
import { areaCopyKey, clampDrag, hitTestWord, lineBoxes, offsetInWord, selectionPageRange } from "../selection";
import type { Word } from "../textLayer";

const w = (text: string, x: number, y: number, width: number, line: number): Word => ({ text, x, y, w: width, h: 12, line });

// Two lines; the second line is 8 px below the first (a normal line gap).
const words: Word[] = [
  w("Alpha", 10, 100, 40, 0),
  w("Beta", 55, 100, 40, 0),
  w("Gamma", 10, 120, 50, 1),
  w("Delta", 65, 120, 40, 1),
];

describe("area highlight copy key (Issue 11 §4, review)", () => {
  const key = (target: EventTarget, over: Partial<KeyboardEvent> = {}) =>
    areaCopyKey({ metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, key: "c", target, ...over });

  it("does not steal ⌘C from a text field or editor", () => {
    const input = document.createElement("input");
    const textarea = document.createElement("textarea");
    const editable = document.createElement("div");
    editable.setAttribute("contenteditable", "true");
    const cm = document.createElement("div");
    cm.className = "cm-editor";
    expect(key(input)).toBe(false);
    expect(key(textarea)).toBe(false);
    expect(key(editable)).toBe(false);
    expect(key(cm)).toBe(false);
    expect(key(document.createElement("div"))).toBe(true);
    expect(key(document.createElement("div"), { shiftKey: true })).toBe(false);
    expect(key(document.createElement("div"), { key: "v" })).toBe(false);
  });
});

describe("reader drag hit test (4b #5)", () => {
  it("maps a point inside a word to its character offset", () => {
    const h = hitTestWord(words, 20, 106)!;
    expect(h.index).toBe(0);
    expect(h.offset).toBeGreaterThan(0);
    expect(h.offset).toBeLessThan(5);
    expect(hitTestWord(words, 5, 106)!.offset).toBe(0);
    // Right of the line ends at the last word.
    expect(hitTestWord(words, 200, 106)!.offset).toBe(4);
  });

  it("below a line ends at that line's last word, regardless of x", () => {
    // This is the owner's case: dragging just underneath the text must not snap to an
    // earlier word on the same line.
    const h = hitTestWord(words, 12, 116)!;
    expect(h.index).toBe(1);
    expect(h.offset).toBe(4);
  });

  it("below the last line ends at the last word instead of jumping above", () => {
    const h = hitTestWord(words, 20, 400)!;
    expect(h.index).toBe(3);
    expect(h.offset).toBe(5);
    expect(h.line).toBe(1);
  });

  it("between two lines picks the nearest one (reading order, never backwards)", () => {
    // 114 is closer to the first line (its end), 118 to the second (its start).
    expect(hitTestWord(words, 20, 114)!.index).toBe(1);
    expect(hitTestWord(words, 20, 118)!.index).toBe(2);
  });

  it("whitespace between words picks the nearest word on that line", () => {
    expect(hitTestWord(words, 52, 106)!.index).toBe(0);
    expect(hitTestWord(words, 54, 106)!.index).toBe(1);
  });

  it("offsetInWord clamps and rounds", () => {
    expect(offsetInWord(words[0]!, -10)).toBe(0);
    expect(offsetInWord(words[0]!, 999)).toBe(5);
    expect(offsetInWord(words[0]!, 30)).toBe(3);
  });

  it("groups words into line boxes", () => {
    expect(lineBoxes(words).map((l) => [l.line, l.top, l.bottom, l.from, l.to])).toEqual([
      [0, 100, 112, 0, 1],
      [1, 120, 132, 2, 3],
    ]);
  });

  it("a downward drag never ends above its anchor (and upward never below)", () => {
    expect(clampDrag(3, 1, true)).toBe(3);
    expect(clampDrag(1, 3, false)).toBe(1);
    expect(clampDrag(1, 3, true)).toBe(3);
    expect(clampDrag(3, 1, false)).toBe(1);
  });
});

describe("selection page range (Issue 11 §5, G6)", () => {
  function pageEl(page: number, text: string) {
    const el = document.createElement("div");
    el.dataset.page = String(page);
    const t = document.createTextNode(text);
    el.appendChild(t);
    return { el, t };
  }

  it("finds the last page of a selection over two pages", () => {
    const a = pageEl(1, "first page words");
    const b = pageEl(2, "second page words");
    document.body.append(a.el, b.el);
    const range = document.createRange();
    range.setStart(a.t, 3);
    range.setEnd(b.t, 4);
    expect(selectionPageRange(range)).toEqual({ page: 1, lastPage: 2 });
    // A selection inside one page stays on that page.
    const one = document.createRange();
    one.setStart(a.t, 2);
    one.setEnd(a.t, 8);
    expect(selectionPageRange(one)).toEqual({ page: 1, lastPage: 1 });
    // Outside any page → null.
    const loose = document.createTextNode("loose");
    document.body.append(loose);
    const outside = document.createRange();
    outside.setStart(loose, 0);
    outside.setEnd(loose, 2);
    expect(selectionPageRange(outside)).toBeNull();
    a.el.remove();
    b.el.remove();
    loose.remove();
  });
});
