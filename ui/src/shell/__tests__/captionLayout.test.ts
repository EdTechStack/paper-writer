import { afterEach, describe, expect, it } from "vitest";
import {
  applyCaptionTokens,
  captionGroups,
  chromeInset,
  GNOME_LAYOUT,
  isDragRegionPath,
  KDE_LAYOUT,
  LEFT_LAYOUT,
  resetCaptionLayoutForTests,
  SPLIT_LAYOUT,
} from "../captionLayout";

afterEach(() => {
  resetCaptionLayoutForTests();
  const root = document.documentElement;
  for (const name of ["--chrome-leading", "--chrome-trailing"]) root.style.removeProperty(name);
  delete root.dataset.captionLeading;
  delete root.dataset.captionTrailing;
});

describe("Linux window button layout (17A)", () => {
  it("keeps 56 / 90 / 124 px free from the content edge for 1 / 2 / 3 buttons", () => {
    expect([0, 1, 2, 3].map(chromeInset)).toEqual([0, 56, 90, 124]);
  });

  it("publishes leading and trailing tokens per side", () => {
    const root = document.documentElement;
    applyCaptionTokens(LEFT_LAYOUT, root);
    expect(root.style.getPropertyValue("--chrome-leading")).toBe("calc(124px / var(--ui-zoom, 1))");
    expect(root.style.getPropertyValue("--chrome-trailing")).toBe("0px");
    expect(root.dataset.captionLeading).toBe("1");
    expect(root.dataset.captionTrailing).toBeUndefined();

    applyCaptionTokens(SPLIT_LAYOUT, root);
    expect(root.style.getPropertyValue("--chrome-leading")).toBe("calc(56px / var(--ui-zoom, 1))");
    expect(root.style.getPropertyValue("--chrome-trailing")).toBe("calc(56px / var(--ui-zoom, 1))");

    applyCaptionTokens({ left: [], right: [] }, root);
    expect(root.style.getPropertyValue("--chrome-leading")).toBe("0px");
    expect(root.style.getPropertyValue("--chrome-trailing")).toBe("0px");
    expect(root.dataset.captionLeading).toBeUndefined();
  });

  it("groups buttons by side in desktop order and keeps About close only", () => {
    expect(captionGroups(GNOME_LAYOUT, false)).toEqual([{ side: "right", buttons: ["close"] }]);
    expect(captionGroups(KDE_LAYOUT, false)).toEqual([
      { side: "right", buttons: ["minimize", "maximize", "close"] },
    ]);
    expect(captionGroups(LEFT_LAYOUT, false)).toEqual([
      { side: "left", buttons: ["close", "minimize", "maximize"] },
    ]);
    expect(captionGroups(SPLIT_LAYOUT, false)).toEqual([
      { side: "left", buttons: ["close"] },
      { side: "right", buttons: ["maximize"] },
    ]);
    expect(captionGroups(KDE_LAYOUT, true)).toEqual([{ side: "right", buttons: ["close"] }]);
    expect(captionGroups(LEFT_LAYOUT, true)).toEqual([{ side: "left", buttons: ["close"] }]);
    expect(captionGroups({ left: [], right: [] }, false)).toEqual([]);
  });

  it("uses the same drag-region hit rule as Tauri", () => {
    document.body.innerHTML = `
      <div id="bar" data-tauri-drag-region><h1 id="title">Projects</h1><button id="tab">Tab</button></div>
    `;
    const bar = document.getElementById("bar")!;
    const title = document.getElementById("title")!;
    const tab = document.getElementById("tab")!;
    const path = (target: Element) => {
      const out: EventTarget[] = [];
      for (let el: Element | null = target; el; el = el.parentElement) out.push(el);
      return out;
    };
    expect(isDragRegionPath(path(bar))).toBe(true);
    expect(isDragRegionPath(path(title))).toBe(false);
    expect(isDragRegionPath(path(tab))).toBe(false);
    title.setAttribute("data-tauri-drag-region", "deep");
    expect(isDragRegionPath(path(title))).toBe(true);
  });
});
