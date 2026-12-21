import {
  BASE_K,
  clampZoom,
  pageColumn,
  bounds,
  clientRectsToPdf,
  currentPage,
  dragRect,
  fitWidthZoom,
  readerFitZoom,
  rubberBetween,
  rubberZoom,
  layoutPages,
  leaderAnchor,
  mergeLines,
  nearestPage,
  scrollTopFor,
  stepZoom,
  tileScale,
  tilesFor,
  tileUrl,
  lowUrl,
  visiblePages,
  withNeighbours,
  COLUMN_PAD_TOP,
  PAGE_GAP,
} from "../geometry";

const letter = { w: 612, h: 792 };

describe("page layout", () => {
  it("is 620 px wide for a letter page at 100 %", () => {
    const { boxes } = layoutPages([letter], BASE_K);
    expect(boxes[0]!.width).toBeCloseTo(620, 5);
    expect(boxes[0]!.top).toBe(COLUMN_PAD_TOP);
  });

  it("stacks pages with a gap and finds visible / current pages", () => {
    const k = 1;
    const { boxes, height } = layoutPages([letter, letter, letter], k);
    expect(boxes[1]!.top).toBe(COLUMN_PAD_TOP + 792 + PAGE_GAP);
    expect(height).toBeGreaterThan(3 * 792);
    expect(visiblePages(boxes, 0, 900)).toEqual([0, 1]);
    expect(visiblePages(boxes, 900, 300)).toEqual([1]);
    expect(currentPage(boxes, 0, 800)).toBe(0);
    expect(currentPage(boxes, 1700, 800)).toBe(2);
  });

  it("scrolls to a page (and an offset in it)", () => {
    const { boxes } = layoutPages([letter, letter], 1);
    expect(scrollTopFor(boxes, 1, 1)).toBe(boxes[1]!.top - COLUMN_PAD_TOP);
    expect(scrollTopFor(boxes, 1, 2, 100, 0)).toBe(boxes[1]!.top + 200);
    expect(scrollTopFor(boxes, 99, 1)).toBe(boxes[1]!.top - COLUMN_PAD_TOP);
  });

  it("adds neighbours within the document", () => {
    expect(withNeighbours([0, 1], 3, 1)).toEqual([0, 1, 2]);
    expect(withNeighbours([5], 6, 2)).toEqual([3, 4, 5]);
    expect(withNeighbours([], 6)).toEqual([]);
  });

  it("treats null page sizes as letter", () => {
    const { boxes } = layoutPages([{ w: null, h: null }], 1);
    expect(boxes[0]!.w).toBe(612);
  });
});

describe("zoom", () => {
  it("steps through the zoom ladder and clamps", () => {
    expect(stepZoom(1, 1)).toBe(1.1);
    expect(stepZoom(1, -1)).toBe(0.9);
    expect(stepZoom(2, 1)).toBe(2);
    expect(stepZoom(1.75, 1)).toBe(2);
    expect(clampZoom(3)).toBe(2);
    expect(stepZoom(0.5, -1)).toBe(0.5);
  });

  it("fits the widest page to the width", () => {
    expect(fitWidthZoom([letter], 620)).toBeCloseTo(1, 5);
    expect(fitWidthZoom([letter], 310)).toBeCloseTo(0.5, 5);
  });

  it("fits the Reader page between the floating cards (02A/02E)", () => {
    // 1520 window, paper note 342 + margin notes 330: a 798 px page, not a tiny one.
    expect(readerFitZoom([letter], 1520, { left: 342, right: 330 })).toBeCloseTo(798 / 620, 4);
    expect(readerFitZoom([letter], 670)).toBeCloseTo(1, 5);
  });
});

describe("tiles", () => {
  it("covers the page with 512 px tiles (edge tiles smaller)", () => {
    const scale = 2;
    const tiles = tilesFor(612, 792, scale);
    // 1224 × 1584 px → 3 × 4 tiles
    expect(tiles).toHaveLength(12);
    const last = tiles[tiles.length - 1]!;
    expect(last.tx).toBe(2);
    expect(last.ty).toBe(3);
    expect(last.w).toBeCloseTo((1224 - 1024) / 2, 5);
    expect(last.x).toBe(512);
  });

  it("formats the scale with two decimals and builds URLs", () => {
    expect(tileScale(BASE_K, 2)).toBe("2.03");
    expect(tileScale(1, 1)).toBe("1.00");
    expect(tileUrl("P1", "abc", 3, "2.03", 1, 0)).toBe("twpdf://P1/abc/3/2.03/1_0.png");
    expect(lowUrl("P1", "abc", 0)).toBe("twpdf://P1/abc/0/low.png");
  });
});

describe("selection rects", () => {
  it("converts word rects to one PDF rect per line", () => {
    const rects = [
      { left: 110, top: 220, right: 150, bottom: 232 },
      { left: 154, top: 221, right: 190, bottom: 232 },
      { left: 110, top: 240, right: 140, bottom: 252 },
    ];
    const out = clientRectsToPdf(rects, { left: 100, top: 200 }, 2);
    expect(out).toEqual([
      { x0: 5, y0: 10, x1: 45, y1: 16 },
      { x0: 5, y0: 20, x1: 20, y1: 26 },
    ]);
  });

  it("drops empty rects and merges overlapping ones", () => {
    expect(clientRectsToPdf([{ left: 1, top: 1, right: 1, bottom: 5 }], { left: 0, top: 0 }, 1)).toEqual([]);
    expect(mergeLines([{ x0: 0, y0: 0, x1: 10, y1: 10 }, { x0: 12, y0: 1, x1: 20, y1: 11 }])).toEqual([{ x0: 0, y0: 0, x1: 20, y1: 11 }]);
  });

  it("anchors leaders at the end of the first line", () => {
    const rects = [
      { x0: 100, y0: 50, x1: 500, y1: 62 },
      { x0: 64, y0: 64, x1: 300, y1: 76 },
    ];
    expect(leaderAnchor(rects)).toEqual({ x: 500, y: 56 });
    expect(bounds(rects)).toEqual({ x0: 64, y0: 50, x1: 500, y1: 76 });
    expect(leaderAnchor([])).toBeNull();
  });

  it("finds the page nearest a content y (pointer-anchored zoom in the gaps)", () => {
    const { boxes } = layoutPages([letter, letter, letter], 1);
    expect(nearestPage(boxes, boxes[1]!.top + 10)).toBe(1);
    expect(nearestPage(boxes, boxes[0]!.top + boxes[0]!.height + 2)).toBe(0);
    expect(nearestPage(boxes, boxes[1]!.top - 2)).toBe(1);
    expect(nearestPage(boxes, -100)).toBe(0);
    expect(nearestPage(boxes, 100_000)).toBe(2);
    expect(nearestPage([], 10)).toBe(0);
  });

  it("normalises area drags and clamps them to the page", () => {
    expect(dragRect({ x: 50, y: 80 }, { x: 10, y: -5 }, 612, 792)).toEqual({ x0: 10, y0: 0, x1: 50, y1: 80 });
    expect(dragRect({ x: 600, y: 10 }, { x: 700, y: 20 }, 612, 792).x1).toBe(612);
  });
});

describe("pageColumn (02A / 02C)", () => {
  const insets = { left: 342, right: 330 };
  it("centres the page in the window when it fits between the cards (02A, 110 %)", () => {
    expect(pageColumn(1520, 682, insets)).toEqual({ contentWidth: 1520, left: 419 });
  });
  it("grows the content so the page can be scrolled out from under both cards (02C, 200 %)", () => {
    const { contentWidth, left } = pageColumn(1520, 1240, insets);
    expect(contentWidth).toBe(1240 + 342 + 330 + 48);
    expect(left).toBe(342 + 24);
    expect(contentWidth - left - 1240).toBe(330 + 24);
  });
  it("without insets behaves like a centred column", () => {
    expect(pageColumn(800, 620, { left: 0, right: 0 })).toEqual({ contentWidth: 800, left: 90 });
  });
});

describe("pinch rubber band (owner review 5 #3)", () => {
  it("is 1:1 inside the limits and resists past them", () => {
    expect(rubberZoom(0.5)).toBe(0.5);
    expect(rubberZoom(1)).toBe(1);
    expect(rubberZoom(2)).toBe(2);
    // Past a limit the displayed zoom keeps following, but with resistance and never past the raw value.
    expect(rubberZoom(3)).toBeGreaterThan(2);
    expect(rubberZoom(3)).toBeLessThan(3);
    expect(rubberZoom(0.25)).toBeLessThan(0.5);
    expect(rubberZoom(0.25)).toBeGreaterThan(0.25);
  });

  it("takes the pane's fit factor range", () => {
    expect(rubberBetween(1.4, 0.9, 1.8)).toBe(1.4);
    expect(rubberBetween(2.4, 0.9, 1.8)).toBeGreaterThan(1.8);
    expect(rubberBetween(2.4, 0.9, 1.8)).toBeLessThan(2.4);
    expect(rubberBetween(0.5, 0.9, 1.8)).toBeLessThan(0.9);
  });
});

describe("reader zoom spring flag", () => {
  it("is set by a control and read once by the next zoom commit", async () => {
    const { createReaderState } = await import("../state");
    const st = createReaderState();
    expect(st.takeZoomSpring()).toBe(false);
    st.springNextZoom();
    expect(st.takeZoomSpring()).toBe(true);
    expect(st.takeZoomSpring()).toBe(false);
  });
});
