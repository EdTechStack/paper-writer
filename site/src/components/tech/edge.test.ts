import { describe, expect, it } from "vitest";
import { edgePoint } from "./edge";

describe("edgePoint", () => {
  const rect = { left: 100, top: 50, width: 288, height: 576 };

  it("maps a pointer inside the cell to cell-local pixels", () => {
    expect(edgePoint(rect, 150, 90)).toEqual({ x: 50, y: 40 });
  });

  it("clamps pointer coordinates to the cell rectangle", () => {
    expect(edgePoint(rect, 0, 0)).toEqual({ x: 0, y: 0 });
    expect(edgePoint(rect, 999, 999)).toEqual({ x: 288, y: 576 });
  });

  it("keeps degenerate cells finite", () => {
    expect(edgePoint({ left: 0, top: 0, width: 0, height: 0 }, 5, 5)).toEqual({ x: 1, y: 1 });
  });
});
