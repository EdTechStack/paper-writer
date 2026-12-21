import { createVelocityTracker, project, rubberband, snapTarget } from "../motion";

describe("rubberband", () => {
  it("is ~linear for small overshoot and approaches the dimension asymptotically", () => {
    expect(rubberband(0, 300)).toBe(0);
    expect(rubberband(1, 300)).toBeCloseTo(0.55, 2);
    expect(rubberband(300, 300)).toBeCloseTo((300 * 300 * 0.55) / (300 + 0.55 * 300), 6);
    expect(rubberband(1e6, 300)).toBeLessThan(300);
    expect(rubberband(1e6, 300)).toBeGreaterThan(299);
  });
  it("keeps the sign and is monotonic", () => {
    expect(rubberband(-50, 300)).toBeCloseTo(-rubberband(50, 300), 9);
    expect(rubberband(100, 300)).toBeGreaterThan(rubberband(50, 300));
  });
});

describe("project", () => {
  it("matches Apple's deceleration formula (px/s in, px out)", () => {
    expect(project(1000)).toBeCloseTo(499, 6);
    expect(project(-1000)).toBeCloseTo(-499, 6);
    expect(project(1000, 0.99)).toBeCloseTo(99, 6);
    expect(project(0)).toBe(0);
  });
  it("picks the snap point nearest the projected landing position", () => {
    // Released at 120 px moving right at 600 px/s → lands near 419 → snaps to 400, not 0.
    expect(snapTarget(120, 600, [0, 400])).toBe(400);
    expect(snapTarget(120, 0, [0, 400])).toBe(0);
    expect(snapTarget(300, -900, [0, 400])).toBe(0);
  });
});

describe("velocity tracker", () => {
  it("computes px/s over the recent window", () => {
    const t = createVelocityTracker(100);
    t.push(0, 0);
    t.push(10, 50);
    t.push(30, 100);
    expect(t.velocity()).toBeCloseTo(300, 6);
    t.push(30, 400); // older samples drop out of the window
    expect(t.velocity()).toBe(0);
  });
});
