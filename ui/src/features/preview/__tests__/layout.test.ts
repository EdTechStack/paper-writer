import { describe, expect, it } from "vitest";
import {
  A4,
  anchorAt,
  anchoredScroll,
  BASE_SCALE,
  clampZoom,
  computeLayout,
  currentBox,
  fitWidthScale,
  pageDots,
  positionOf,
  revealTarget,
  rowWindow,
  rubberZoom,
  visiblePages,
  ZOOM_MAX,
  ZOOM_MIN,
  zoomPercent,
  zoomStep,
  type LayoutOptions,
} from "../layout";

const pages = (n: number) => Array.from({ length: n }, (_, page) => ({ page, dims: A4 }));
const PANE: Omit<LayoutOptions, "scale"> = {
  columns: 1,
  gap: 16,
  padTop: 0,
  padBottom: 60,
  padX: 41,
  viewportWidth: 630,
  viewportHeight: 820,
};

describe("page dots", () => {
  it("maps the current page to a relative slot (03A: 23 / 42 → 4th of 6)", () => {
    expect(pageDots(22, 42)).toEqual({ count: 6, active: 3 });
  });
  it("first and last pages hit the end slots", () => {
    expect(pageDots(0, 42).active).toBe(0);
    expect(pageDots(41, 42).active).toBe(5);
  });
  it("short documents get one dot per page", () => {
    expect(pageDots(1, 3)).toEqual({ count: 3, active: 1 });
    expect(pageDots(0, 1)).toEqual({ count: 1, active: 0 });
    expect(pageDots(0, 0)).toEqual({ count: 0, active: 0 });
  });
  it("clamps out-of-range pages", () => {
    expect(pageDots(99, 42).active).toBe(5);
    expect(pageDots(-3, 42).active).toBe(0);
  });
});

describe("layout", () => {
  it("fit width gives the design's 548 px page in a 630 px pane", () => {
    const s = fitWidthScale([A4], 630, 1, 41, 16);
    expect(A4.width_pt * s).toBeCloseTo(548, 5);
    expect(s).toBeCloseTo(BASE_SCALE, 6);
    const l = computeLayout(pages(3), { ...PANE, scale: s });
    expect(l.rows[0]!.boxes[0]).toMatchObject({ x: 41, y: 0 });
    expect(l.rows[0]!.boxes[0]!.w).toBeCloseTo(548);
    expect(l.rows[1]!.top).toBeCloseTo(l.rows[0]!.height + 16);
    expect(l.height).toBeCloseTo(3 * l.rows[0]!.height + 2 * 16 + 60);
  });

  it("spread: two 340 px pages side by side, 24 apart (04A)", () => {
    const s = fitWidthScale([A4], 798, 2, 47, 24);
    const l = computeLayout(pages(2), { columns: 2, gap: 24, padTop: 24, padBottom: 40, padX: 47, viewportWidth: 798, viewportHeight: 856, centerY: true, scale: s });
    const [a, b] = l.rows[0]!.boxes;
    expect(a!.w).toBeCloseTo(340, 0);
    expect(b!.x - (a!.x + a!.w)).toBeCloseTo(24);
    // Vertically centered above the 40 px hint area.
    expect(a!.y).toBeCloseTo((856 - 40 - a!.h) / 2);
  });

  it("zoomed wider than the viewport: content grows and pages stay centered", () => {
    const l = computeLayout(pages(1), { ...PANE, scale: BASE_SCALE * 2 });
    expect(l.width).toBeCloseTo(548 * 2 + 82);
    expect(l.rows[0]!.boxes[0]!.x).toBeCloseTo(41);
  });
});

describe("virtualization window", () => {
  const l = computeLayout(pages(42), { ...PANE, scale: BASE_SCALE });
  const step = l.rows[1]!.top - l.rows[0]!.top;

  it("renders only rows intersecting the viewport (+ overscan)", () => {
    expect(rowWindow(l, 0, 820)).toEqual([0, 1]);
    const top = 22 * step;
    expect(rowWindow(l, top, top + 820)).toEqual([22, 23]);
    expect(rowWindow(l, top, top + 820, 800)).toEqual([21, 24]);
  });

  it("clamps at the ends and handles empty layouts", () => {
    expect(rowWindow(l, l.height + 100, l.height + 900)).toBeNull();
    expect(rowWindow(l, -500, -1, 100)).toEqual([0, 0]);
    expect(rowWindow(computeLayout([], { ...PANE, scale: 1 }), 0, 100)).toBeNull();
  });

  it("visible pages and the current page follow the scroll position", () => {
    const top = 22 * step;
    expect(visiblePages(l, top, 820)).toEqual([22, 23]);
    expect(currentBox(l, top, 820)?.page).toBe(22);
    // Center line in the gap between 22 and 23 → nearest page.
    expect(currentBox(l, 22 * step + l.rows[0]!.height + 4 - 410, 820)?.page).toBe(22);
  });
});

describe("zoom", () => {
  it("clamps to 50%…400%", () => {
    expect(clampZoom(0.1)).toBe(ZOOM_MIN);
    expect(clampZoom(9)).toBe(ZOOM_MAX);
    expect(clampZoom(1.3)).toBe(1.3);
  });

  it("rubber-bands past the limits: identity inside, monotonic and bounded outside", () => {
    expect(rubberZoom(1.7)).toBe(1.7);
    const a = rubberZoom(4.4);
    const b = rubberZoom(6);
    const c = rubberZoom(100);
    expect(a).toBeGreaterThan(ZOOM_MAX);
    expect(b).toBeGreaterThan(a);
    expect(c).toBeGreaterThan(b);
    expect(c).toBeLessThan(ZOOM_MAX * 1.25);
    // Resistance: displayed overshoot is smaller than the raw overshoot.
    expect(a - ZOOM_MAX).toBeLessThan(0.4);
    const lo = rubberZoom(0.3);
    expect(lo).toBeLessThan(ZOOM_MIN);
    expect(lo).toBeGreaterThan(ZOOM_MIN / 1.25);
    expect(rubberZoom(0.01)).toBeGreaterThan(ZOOM_MIN / 1.25);
  });

  it("steps like Preview.app and shows design-relative percent", () => {
    expect(zoomStep(1, 1)).toBe(1.25);
    expect(zoomStep(1, -1)).toBe(0.75);
    expect(zoomStep(1.1, 1)).toBe(1.25);
    expect(zoomStep(4, 1)).toBe(ZOOM_MAX);
    expect(zoomStep(0.5, -1)).toBe(ZOOM_MIN);
    expect(zoomPercent(BASE_SCALE)).toBe(100);
    expect(zoomPercent(BASE_SCALE * 1.5)).toBe(150);
  });
});

describe("scroll anchoring", () => {
  const before = computeLayout(pages(42), { ...PANE, scale: BASE_SCALE });

  it("anchors map to page + pt and back", () => {
    const b = before.rows[10]!.boxes[0]!;
    const a = anchorAt(before, b.x + 100, b.y + 200)!;
    expect(a.page).toBe(10);
    expect(a.yPt).toBeCloseTo(200 / BASE_SCALE);
    expect(positionOf(before, a)).toEqual({ x: b.x + 100, y: b.y + 200 });
  });

  it("zooming keeps the point under the pointer fixed", () => {
    const after = computeLayout(pages(42), { ...PANE, scale: BASE_SCALE * 2 });
    const scroll = { left: 0, top: 5000 };
    const point = { x: 300, y: 400 };
    const next = anchoredScroll(before, after, scroll, point, { width: 630, height: 820 });
    const a = anchorAt(before, scroll.left + point.x, scroll.top + point.y)!;
    const b = anchorAt(after, next.left + point.x, next.top + point.y)!;
    expect(b.page).toBe(a.page);
    expect(b.yPt).toBeCloseTo(a.yPt, 3);
    expect(b.xPt).toBeCloseTo(a.xPt, 3);
  });

  it("a recompile that changes an earlier page's size keeps the reading position", () => {
    const changed = pages(42).map((p) => (p.page === 3 ? { ...p, dims: { width_pt: A4.width_pt, height_pt: A4.height_pt * 1.5 } } : p));
    const after = computeLayout(changed, { ...PANE, scale: BASE_SCALE });
    const scroll = { left: 0, top: before.rows[20]!.top + 123 };
    const next = anchoredScroll(before, after, scroll, { x: 315, y: 0 }, { width: 630, height: 820 });
    expect(next.top).toBeCloseTo(after.rows[20]!.top + 123);
  });

  it("pages removed by an edit fall back to the nearest page", () => {
    const after = computeLayout(pages(10), { ...PANE, scale: BASE_SCALE });
    const p = positionOf(after, { page: 30, xPt: 0, yPt: 100 })!;
    const last = after.rows[9]!.boxes[0]!;
    expect(p.y).toBeCloseTo(last.y + last.h);
  });
});

describe("reveal (cursor-sync auto-scroll)", () => {
  it("does nothing when the bar is fully visible", () => {
    expect(revealTarget(400, 440, 0, 820, { top: 8, bottom: 60 })).toBeNull();
  });
  it("scrolls when the bar is below or above the viewport, placing it a third down", () => {
    expect(revealTarget(2000, 2040, 0, 820, { top: 8, bottom: 60 })).toBeCloseTo(2000 - 760 / 3);
    expect(revealTarget(500, 540, 1000, 820)).toBeCloseTo(500 - 820 / 3);
  });
  it("prefers showing the bar's page from its top when the bar fits (03A)", () => {
    expect(revealTarget(2400, 2440, 0, 820, { top: 8, bottom: 60 }, 2000)).toBe(2000);
    // Bar too far down the page: fall back to a third down the viewport.
    expect(revealTarget(2790, 2800, 0, 820, { top: 8, bottom: 60 }, 2000)).toBeCloseTo(2790 - 760 / 3);
  });
  it("treats the area under the page pill as off-screen", () => {
    expect(revealTarget(780, 800, 0, 820, { top: 8, bottom: 60 })).not.toBeNull();
  });
});
