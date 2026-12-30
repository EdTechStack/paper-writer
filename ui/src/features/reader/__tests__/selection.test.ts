import { describe, expect, it } from "vitest";
import { areaCopyKey, selectionPageRange } from "../selection";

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
