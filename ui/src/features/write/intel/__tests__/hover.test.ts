import { afterEach, describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { setEditorNav, type EditorContext } from "../../seams";
import { goToDefinition, renderTooltip, scrolling, hoverExtension } from "../hover";

const ctx: EditorContext = {
  projectId: "p",
  path: () => "chapters/03.typ",
  view: () => undefined,
  rev: () => 1,
};
afterEach(() => setEditorNav(null));

describe("hover tooltip", () => {
  it("renders prose with code spans (first paragraph emphasized, ≤ 4 paragraphs)", () => {
    const dom = renderTooltip({
      kind: "text",
      value: "A figure with `caption`.\n\nSecond\nline.\n\n3\n\n4\n\n5",
    });
    const ps = dom.querySelectorAll("p");
    expect(ps).toHaveLength(4);
    expect(ps[0]!.className).toContain("tw-hover-lead");
    expect(ps[0]!.querySelector("code")?.textContent).toBe("caption");
    expect(ps[1]!.textContent).toBe("Second line.");
  });

  it("renders code values in mono", () => {
    expect(renderTooltip({ kind: "code", value: "(a: 1)" }).querySelector("pre")?.textContent).toBe("(a: 1)");
  });

  it("is suppressed right after a scroll", () => {
    const view = new EditorView({
      state: EditorState.create({ doc: "x", extensions: hoverExtension(ctx, async () => null) }),
      parent: document.body,
    });
    expect(scrolling(view)).toBe(false);
    view.scrollDOM.dispatchEvent(new Event("scroll"));
    expect(scrolling(view)).toBe(true);
    view.destroy();
  });
});

describe("go to definition", () => {
  it("opens the jump target through editorNav and drops the ⌘-click cursor", async () => {
    const open = vi.fn();
    setEditorNav({ open });
    const view = new EditorView({
      state: EditorState.create({
        doc: "see @fig:arch here",
        selection: { anchor: 0, ranges: [{ anchor: 0 }, { anchor: 6 }] } as never,
        extensions: EditorState.allowMultipleSelections.of(true),
      }),
    });
    const fetch = vi.fn(async () => ({
      kind: "source" as const,
      path: "chapters/02.typ",
      offset: 40,
      line: 3,
      col: 1,
    }));
    expect(await goToDefinition(view, ctx, 6, fetch)).toBe(true);
    expect(fetch).toHaveBeenCalledWith("p", "chapters/03.typ", 6);
    expect(open).toHaveBeenCalledWith({ path: "chapters/02.typ", offset: 40, flash: true });
    expect(view.state.selection.ranges).toHaveLength(1);
    expect(await goToDefinition(view, ctx, 1, async () => null)).toBe(false);
    view.destroy();
  });
});
