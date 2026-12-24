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

  it.each([
    { webview: "reports CSS lengths", reported: 100, factor: 1 },
    { webview: "divides offsets by the zoom", reported: 100 / 1.2, factor: 1.2 },
  ])("turns an offset into a CSS length when the webview $webview", ({ reported, factor }) => {
    const offsetLeft = vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockReturnValue(reported);
    applyUiZoom(1.1); // another level first: the factor is measured per level
    zoomed(1);
    applyUiZoom(1.2);
    expect(zoomed(117)).toBeCloseTo(117 * factor, 5);
    offsetLeft.mockRestore();
  });
});
