import { applyUiZoom, uiZoom, zoomed } from "../zoom";

afterEach(() => applyUiZoom(1));

describe("design zoom primitive", () => {
  it("defaults to 100 %", () => {
    document.documentElement.style.removeProperty("--ui-zoom");
    expect(uiZoom()).toBe(1);
    expect(zoomed(100)).toBe(100);
  });

  it("writes the root custom property", () => {
    applyUiZoom(1.3);
    expect(document.documentElement.style.getPropertyValue("--ui-zoom")).toBe("1.3");
    expect(uiZoom()).toBe(1.3);
  });

  it("converts unzoomed layout offsets to painted offsets", () => {
    applyUiZoom(1.2);
    // WebKit keeps offsetTop in unzoomed units while absolute `top` paints zoomed.
    expect(zoomed(117)).toBeCloseTo(140.4, 5);
  });
});
