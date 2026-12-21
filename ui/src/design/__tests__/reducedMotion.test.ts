import { press, reduceKeyframes, reducedMotion, setReducedMotionOverride } from "../motion";

afterEach(() => setReducedMotionOverride(null));

describe("reduced motion", () => {
  it("follows the dev override and falls back to the system preference", () => {
    setReducedMotionOverride(true);
    expect(reducedMotion()).toBe(true);
    setReducedMotionOverride(false);
    expect(reducedMotion()).toBe(false);
    setReducedMotionOverride(null);
    expect(typeof reducedMotion()).toBe("boolean");
  });

  it("skips every spring: spatial values jump, only opacity fades", () => {
    const to = { x: 40, scale: 0.96, y: 8, opacity: [0, 1] };
    const reduced = reduceKeyframes(to, true);
    expect(reduced.instant).toEqual({ x: 40, scale: 0.96, y: 8 });
    expect(reduced.animated).toEqual({ opacity: [0, 1] });
  });

  it("keeps the full keyframes when motion is allowed", () => {
    const to = { x: 40, opacity: 0 };
    expect(reduceKeyframes(to, false)).toEqual({ instant: {}, animated: to });
  });

  it("has no opacity to fade when the target is purely spatial", () => {
    expect(reduceKeyframes({ x: 12 }, true)).toEqual({ instant: { x: 12 }, animated: {} });
  });

  it("does not animate press feedback", () => {
    setReducedMotionOverride(true);
    const node = document.createElement("div");
    const release = press(node);
    expect(node.style.transform).toBe("");
    expect(typeof release).toBe("function");
  });
});
