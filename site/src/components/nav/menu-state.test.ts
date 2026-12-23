import { describe, expect, it, vi } from "vitest";
import {
  announceMenuOpen,
  DEFAULT_FEATURE_INDEX,
  FEATURE_ITEMS,
  featureIndex,
  HIGHLIGHT_ITEMS,
  menuKeyAction,
  onOtherMenuOpen,
  shortHighlightLabel,
  splitHighlightEyebrow,
  platformCard,
  triggerKeyAction,
} from "./menu-state";

describe("FEATURE_ITEMS", () => {
  it("has the five designed items in order", () => {
    expect(FEATURE_ITEMS.map((item) => item.id)).toEqual(["research", "notes", "writing", "exports", "history"]);
    expect(featureIndex("writing")).toBe(DEFAULT_FEATURE_INDEX);
  });

  it("falls back to the resting selection for unknown ids", () => {
    expect(featureIndex("nope")).toBe(DEFAULT_FEATURE_INDEX);
    expect(featureIndex(null)).toBe(DEFAULT_FEATURE_INDEX);
  });
});

describe("menuKeyAction", () => {
  it("moves down and up with wrap-around", () => {
    expect(menuKeyAction("ArrowDown", 0)).toEqual({ index: 1 });
    expect(menuKeyAction("ArrowDown", 4)).toEqual({ index: 0 });
    expect(menuKeyAction("ArrowUp", 0)).toEqual({ index: 4 });
    expect(menuKeyAction("ArrowUp", 2)).toEqual({ index: 1 });
  });

  it("moves right and left like down and up", () => {
    expect(menuKeyAction("ArrowRight", 1)).toEqual({ index: 2 });
    expect(menuKeyAction("ArrowLeft", 1)).toEqual({ index: 0 });
  });

  it("jumps to the first and last item", () => {
    expect(menuKeyAction("Home", 3)).toEqual({ index: 0 });
    expect(menuKeyAction("End", 1)).toEqual({ index: 4 });
  });

  it("closes and returns focus on Escape", () => {
    expect(menuKeyAction("Escape", 2)).toEqual({ index: 2, close: true, returnFocus: true });
  });

  it("leaves unrelated keys to the browser", () => {
    expect(menuKeyAction("Tab", 2)).toBeNull();
    expect(menuKeyAction("a", 2)).toBeNull();
    expect(menuKeyAction("ArrowDown", 0, 0)).toBeNull();
  });
});

describe("triggerKeyAction", () => {
  it("opens from the closed trigger with ArrowDown", () => {
    expect(triggerKeyAction("ArrowDown", false)).toBe("open");
    expect(triggerKeyAction("ArrowDown", true)).toBeNull();
  });

  it("closes an open trigger with Escape", () => {
    expect(triggerKeyAction("Escape", true)).toBe("close");
    expect(triggerKeyAction("Escape", false)).toBeNull();
  });
});

describe("feature preview metadata", () => {
  it("uses the owner's stage colours and maps Exports to the Writing sheet", () => {
    expect(FEATURE_ITEMS.map((item) => [item.id, item.stage])).toEqual([
      ["research", "#dae5d7"],
      ["notes", "#f5ecca"],
      ["writing", "#d6dfef"],
      ["exports", "#e5dbec"],
      ["history", "#f4e1d6"],
    ]);
    expect(FEATURE_ITEMS.map((item) => item.sheet)).toEqual([
      "research",
      "notes",
      "writing",
      "writing",
      "history",
    ]);
  });
});

describe("highlight menu items", () => {
  it("has the seven short labels from the highlight cards", () => {
    expect(HIGHLIGHT_ITEMS.map((item) => item.label)).toEqual([
      "01 Library",
      "02 Reading",
      "03 Templates",
      "04 Writing",
      "05 Side by side",
      "06 Document Settings",
      "07 History",
    ]);
    expect(HIGHLIGHT_ITEMS.map((item) => item.card)).toEqual([1, 2, 3, 4, 5, 6, 7]);
  });

  it("shortens eyebrows by dropping the middle dot", () => {
    expect(shortHighlightLabel("05 · Side by side")).toBe("05 Side by side");
    expect(shortHighlightLabel(" 07  ·  History ")).toBe("07 History");
  });

  it("splits the number from the name for the desktop menu", () => {
    expect(splitHighlightEyebrow("06 · Document Settings")).toEqual({ number: "06", name: "Document Settings" });
    expect(HIGHLIGHT_ITEMS[0]).toMatchObject({ number: "01", name: "Library" });
  });
});

describe("nav menu coordination", () => {
  it("notifies the other menu when one opens", () => {
    const target = new EventTarget();
    const featuresClosed = vi.fn();
    const highlightsClosed = vi.fn();
    const offF = onOtherMenuOpen("features", featuresClosed, target);
    const offH = onOtherMenuOpen("highlights", highlightsClosed, target);
    announceMenuOpen("features", target);
    expect(featuresClosed).not.toHaveBeenCalled();
    expect(highlightsClosed).toHaveBeenCalledTimes(1);
    announceMenuOpen("highlights", target);
    expect(featuresClosed).toHaveBeenCalledTimes(1);
    expect(highlightsClosed).toHaveBeenCalledTimes(1);
    offF();
    offH();
    announceMenuOpen("highlights", target);
    expect(featuresClosed).toHaveBeenCalledTimes(1);
  });
});

describe("platform popover", () => {
  it("Mac downloads the DMG with requirements and size", () => {
    const mac = platformCard("mac");
    expect(mac.eyebrow).toBe("AVAILABLE NOW");
    expect(mac.title).toBe("Paper Writer for Mac");
    expect(mac.download).toBe(true);
    expect(mac.cta).toBe("Download for Mac");
    expect(mac.href).toMatch(/releases\/latest\/download\/PaperWriter-mac\.dmg$/);
    // One line, like the Windows/Linux card, so the popover keeps its size across platforms.
    expect(mac.meta).toBe("macOS 14 or later · 34 MB");
  });

  it("Windows and Linux point to their roadmap entries instead", () => {
    for (const id of ["windows", "linux"] as const) {
      const card = platformCard(id);
      expect(card.download).toBe(false);
      expect(card.cta).toBe("See the roadmap");
      expect(card.href).toBe(`/paper-writer/roadmap/#${id}`);
      expect(card.eyebrow).toBe("IN PROGRESS");
      expect(card.meta).toBe("Follow along on the roadmap.");
    }
  });
});
