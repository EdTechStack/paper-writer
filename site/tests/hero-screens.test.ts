import { describe, expect, it } from "vitest";
import { LAPTOP_BOX, scaleRect, screenRects, screenSources } from "~/components/hero/screens";

describe("hero screen rects", () => {
  it("mac uses the exact hero.jsx screen rectangle (stage 62.5 + laptop offset -150)", () => {
    expect(screenRects.mac).toEqual({ left: 186.501, top: 212.5, width: 827, height: 500.5 });
  });

  it("scales measured source pixels to the 1200 × 967 laptop box", () => {
    const r = scaleRect({ left: 177.5, top: 196.5, width: 764.5, height: 447 }, { width: 1120, height: 895 });
    expect(r).toEqual({ left: 190.179, top: 212.308, width: 819.107, height: 482.96 });
    expect(screenRects.windows).toEqual(r);
    expect(screenRects.linux).toEqual({ left: 186.964, top: 211.227, width: 825, height: 469.454 });
  });

  it("keeps every measured screen rect inside the laptop image", () => {
    for (const [id, r] of Object.entries(screenRects)) {
      expect(r.left, id).toBeGreaterThan(0);
      expect(r.top, id).toBeGreaterThan(0);
      expect(r.left + r.width, id).toBeLessThan(LAPTOP_BOX.width);
      expect(r.top + r.height, id).toBeLessThan(LAPTOP_BOX.height);
    }
  });

  it("measured source rectangles lie inside their source images", () => {
    for (const [id, src] of Object.entries(screenSources)) {
      expect(src.pixels.left, id).toBeGreaterThan(0);
      expect(src.pixels.top, id).toBeGreaterThan(0);
      expect(src.pixels.left + src.pixels.width, id).toBeLessThan(src.image.width);
      expect(src.pixels.top + src.pixels.height, id).toBeLessThan(src.image.height);
    }
  });

  it("screens are landscape laptop displays", () => {
    for (const [id, r] of Object.entries(screenRects)) {
      const aspect = r.width / r.height;
      expect(aspect, id).toBeGreaterThan(1.5);
      expect(aspect, id).toBeLessThan(1.9);
    }
  });
});
