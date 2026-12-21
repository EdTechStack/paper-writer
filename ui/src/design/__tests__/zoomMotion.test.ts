import { setReducedMotionOverride, tapMotion, type Keyframes } from "../motion";
import { markZoomSource, takeZoomSource, zoomFrom, zoomTo } from "../motion/zoom";

const rect = (left: number, top: number, width: number, height: number) =>
  ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) }) as DOMRect;

afterEach(() => {
  setReducedMotionOverride(null);
  tapMotion(null);
  vi.restoreAllMocks();
});

function tapOnce() {
  const seen: Keyframes[] = [];
  tapMotion((_el, to) => seen.push(to as Keyframes));
  return seen;
}

describe("zoom primitive", () => {
  it("grows from the source rect's centre and fades in", () => {
    const el = document.createElement("div");
    vi.spyOn(el, "getBoundingClientRect").mockReturnValue(rect(0, 0, 800, 600));
    const seen = tapOnce();
    zoomFrom(el, rect(100, 50, 200, 40)).stop();
    // Centre of the source (200, 70) in the element's own coordinates.
    expect(el.style.transformOrigin).toBe("200px 70px");
    expect(seen[0]).toMatchObject({ opacity: [0, 1], scale: [0.96, 1] });
  });

  it("shrinks back into the source rect", () => {
    const el = document.createElement("div");
    vi.spyOn(el, "getBoundingClientRect").mockReturnValue(rect(10, 10, 500, 400));
    const seen = tapOnce();
    zoomTo(el, rect(110, 60, 100, 20)).stop();
    expect(el.style.transformOrigin).toBe("150px 60px");
    expect(seen[0]).toMatchObject({ opacity: 0, scale: 0.96 });
  });

  it("fades opacity only under reduced motion", () => {
    setReducedMotionOverride(true);
    const el = document.createElement("div");
    const seen = tapOnce();
    zoomFrom(el, rect(0, 0, 10, 10)).stop();
    expect(el.style.transformOrigin).toBe("");
    expect(seen[0]).toEqual({ opacity: [0, 1] });
  });

  it("holds one zoom source, expires after 1 s and clears on take", () => {
    const el = document.createElement("div");
    const now = vi.spyOn(performance, "now").mockReturnValue(1_000);
    markZoomSource(el);
    expect(takeZoomSource()?.el).toBe(el);
    expect(takeZoomSource()).toBeUndefined();

    now.mockReturnValue(2_000);
    markZoomSource(el);
    now.mockReturnValue(3_001);
    expect(takeZoomSource()).toBeUndefined();
  });
});
