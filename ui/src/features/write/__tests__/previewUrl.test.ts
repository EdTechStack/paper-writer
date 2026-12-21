import { describe, expect, it } from "vitest";
import { previewUrl } from "../session";

describe("previewUrl", () => {
  it("asks for PNG in the pane and SVG in zoomable views", () => {
    expect(previewUrl("p", 3, "0f")).toBe("twpreview://p/3.svg?h=0f");
    expect(previewUrl("p", 3, "0f", true)).toBe("twpreview://p/3.png?h=0f");
  });
});
