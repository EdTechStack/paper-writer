import { computePosition } from "../lib/position";

const viewport = { width: 1520, height: 930 };
const size = { width: 356, height: 291 };

describe("computePosition", () => {
  it("places bottom-start under the anchor with the offset (00E switcher)", () => {
    // Sidebar project header: x 18, y 56, 224×43 → popover at (18, 104) with offset 5.
    const p = computePosition({ x: 18, y: 56, width: 224, height: 43 }, size, viewport, "bottom-start", 5);
    expect(p).toMatchObject({ x: 18, y: 104, placement: "bottom-start" });
    // Origin at the anchor's horizontal centre, top edge.
    expect(p.origin).toEqual({ x: 112, y: 0 });
  });

  it("flips to the top when there is no room below", () => {
    const p = computePosition({ x: 100, y: 800, width: 100, height: 30 }, size, viewport, "bottom-start", 6);
    expect(p.placement).toBe("top-start");
    expect(p.y).toBe(800 - 6 - 291);
    expect(p.origin.y).toBe(291);
  });

  it("keeps the preferred side when neither side fits better", () => {
    const tall = { width: 200, height: 900 };
    const p = computePosition({ x: 100, y: 10, width: 50, height: 20 }, tall, viewport, "bottom", 6);
    expect(p.placement).toBe("bottom");
    // Shifted to stay inside the 8 px margin.
    expect(p.y).toBeGreaterThanOrEqual(8);
    expect(p.y + tall.height).toBeLessThanOrEqual(viewport.height - 8 + 0.5);
  });

  it("shifts along the cross axis to respect the 8 px margin", () => {
    const right = computePosition({ x: 1450, y: 100, width: 60, height: 30 }, size, viewport, "bottom-start");
    expect(right.x).toBe(1520 - 8 - 356);
    // Origin still points at the anchor (clamped into the box).
    expect(right.origin.x).toBe(1480 - right.x);
    const left = computePosition({ x: 0, y: 100, width: 20, height: 30 }, size, viewport, "bottom-end");
    expect(left.x).toBe(8);
  });

  it("handles left/right placements and centring", () => {
    const r = computePosition({ x: 200, y: 300, width: 40, height: 40 }, { width: 100, height: 60 }, viewport, "right", 6);
    expect(r).toMatchObject({ x: 246, y: 290, placement: "right" });
    expect(r.origin).toEqual({ x: 0, y: 30 });
    const l = computePosition({ x: 50, y: 300, width: 40, height: 40 }, { width: 100, height: 60 }, viewport, "left", 6);
    expect(l.placement).toBe("right"); // no room on the left → flipped
  });
});
