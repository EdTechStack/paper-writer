/**
 * Accessibility snapshot (Issue 5 §4): WebKit exposes `computedRole` /
 * `computedName`; the tree keeps meaningful nodes and re-parents their children.
 * (jsdom has no such API, so the test defines the computed values itself.)
 */
import { accessibilityTree } from "../a11y";

function computed(el: Element, role: string, name: string) {
  Object.defineProperty(el, "computedRole", { value: role, configurable: true });
  Object.defineProperty(el, "computedName", { value: name, configurable: true });
  return el;
}

describe("accessibility tree", () => {
  it("keeps named nodes, drops generic wrappers and re-parents children", () => {
    document.body.innerHTML = `
      <div id="wrap"><button id="save">Save</button><div id="inner"><h2 id="head">Chapter 3</h2></div></div>
    `;
    const wrap = document.getElementById("wrap")!;
    const inner = document.getElementById("inner")!;
    const save = document.getElementById("save")!;
    const head = document.getElementById("head")!;
    computed(wrap, "generic", "");
    computed(inner, "generic", "");
    computed(save, "button", "Save");
    computed(head, "heading", "Chapter 3");

    const tree = accessibilityTree(document.body);
    const root = tree[0];
    expect(root?.role).toBe("button");
    expect(root?.name).toBe("Save");
    expect(root?.focusable).toBe(true);
    expect(root?.children).toEqual([]);

    const section = tree[1];
    expect(section?.role).toBe("heading");
    expect(section?.level).toBe(2);
    expect(section?.children).toEqual([]);
  });

  it("skips aria-hidden subtrees", () => {
    document.body.innerHTML = `<div aria-hidden="true"><button id="hidden">Hidden</button></div><button id="ok">OK</button>`;
    computed(document.getElementById("hidden")!, "button", "Hidden");
    computed(document.getElementById("ok")!, "button", "OK");
    const tree = accessibilityTree(document.body);
    expect(tree.map((n) => n.name)).toEqual(["OK"]);
  });

  it("falls back to semantic tags when WebKit has no computedRole", () => {
    document.body.innerHTML = `<nav><a href="#docs">Docs</a><input id="search" placeholder="Search library"></nav>`;
    const tree = accessibilityTree(document.body);
    const nav = tree[0];
    expect(nav?.role).toBe("navigation");
    expect(nav?.children.map((n) => n.role)).toEqual(["link", "textbox"]);
    expect(nav?.children[0]?.name).toBe("Docs");
    expect(nav?.children[1]?.name).toBe("Search library");
  });
});
