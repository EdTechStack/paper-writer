import { applyZoom, clampZoom, initZoom, MAX_ZOOM, MIN_ZOOM, nextZoom, zoom, zoomIn, zoomOut, zoomReset } from "../zoom";

const KEY = "tw.ui-zoom";

beforeEach(() => {
  localStorage.clear();
  document.documentElement.style.removeProperty("--ui-zoom");
});

describe("zoom levels", () => {
  it("clamps to the 90–130 % range and rounds to 2 decimals", () => {
    expect(clampZoom(0.5)).toBe(MIN_ZOOM);
    expect(clampZoom(2)).toBe(MAX_ZOOM);
    expect(clampZoom(1.234)).toBe(1.23);
    expect(clampZoom(Number.NaN)).toBe(1);
  });

  it("steps through 90/100/110/120/130 and stops at the ends", () => {
    expect(nextZoom(1, 1)).toBe(1.1);
    expect(nextZoom(1, -1)).toBe(0.9);
    expect(nextZoom(1.3, 1)).toBe(1.3);
    expect(nextZoom(0.9, -1)).toBe(0.9);
    // A hand-set level between steps moves to the next step in that direction.
    expect(nextZoom(0.95, 1)).toBe(1);
    expect(nextZoom(0.95, -1)).toBe(0.9);
  });
});

describe("zoom persistence", () => {
  it("applies the level to the root element and remembers it", () => {
    applyZoom(1.2);
    expect(zoom()).toBe(1.2);
    expect(document.documentElement.style.getPropertyValue("--ui-zoom")).toBe("1.2");
    expect(localStorage.getItem(KEY)).toBe("1.2");
  });

  it("restores the saved level at boot", () => {
    localStorage.setItem(KEY, "1.3");
    expect(initZoom()).toBe(1.3);
    expect(zoom()).toBe(1.3);
  });

  it("ignores a corrupt saved value", () => {
    localStorage.setItem(KEY, "huge");
    expect(initZoom()).toBe(1);
  });

  it("resets to 100 % without persisting (deterministic deep links)", () => {
    localStorage.setItem(KEY, "1.3");
    expect(initZoom(true)).toBe(1);
    expect(localStorage.getItem(KEY)).toBe("1.3");
  });

  it("zoomIn / zoomOut / zoomReset move one step and persist", () => {
    applyZoom(1);
    zoomIn();
    expect(zoom()).toBe(1.1);
    zoomIn();
    expect(localStorage.getItem(KEY)).toBe("1.2");
    zoomOut();
    expect(zoom()).toBe(1.1);
    zoomReset();
    expect(zoom()).toBe(1);
    expect(localStorage.getItem(KEY)).toBe("1");
  });
});
