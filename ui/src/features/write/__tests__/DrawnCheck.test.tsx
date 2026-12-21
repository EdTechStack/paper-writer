import { render, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setInstantMotion, setReducedMotionOverride, tapMotion } from "~/design/motion";
import { DrawnCheck } from "../DrawnCheck";

afterEach(() => {
  setInstantMotion(false);
  setReducedMotionOverride(null);
  tapMotion(null);
  vi.restoreAllMocks();
});

describe("DrawnCheck (D3)", () => {
  it("draws the check stroke (260 ms) instead of popping it in", async () => {
    // jsdom has no SVG geometry; WebKit does, so give the path a length here.
    Object.defineProperty(SVGElement.prototype, "getTotalLength", {
      configurable: true,
      value: () => 100,
    });
    setInstantMotion(true);
    const seen: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    const { container } = render(() => <DrawnCheck />);
    const path = container.querySelector("path")!;
    await waitFor(() => expect(seen.some((to) => Array.isArray(to.strokeDashoffset))).toBe(true));
    expect(path.style.strokeDasharray).toBe("100");
    expect(path.style.strokeDashoffset).toBe("0");
  });
});
