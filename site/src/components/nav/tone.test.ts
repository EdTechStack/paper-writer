import { describe, expect, it } from "vitest";
import { navLineRootMargin, resolveNavTone, toneOf } from "./tone";

describe("resolveNavTone", () => {
  it("defaults to light when no section is at the nav line", () => {
    expect(resolveNavTone([])).toBe("light");
  });

  it("uses the tone of the single active section", () => {
    expect(resolveNavTone([{ order: 1, tone: "dark" }])).toBe("dark");
  });

  it("picks the later section in DOM order at a shared boundary", () => {
    expect(
      resolveNavTone([
        { order: 3, tone: "light" },
        { order: 4, tone: "dark" },
      ]),
    ).toBe("dark");
    expect(
      resolveNavTone([
        { order: 4, tone: "dark" },
        { order: 3, tone: "light" },
      ]),
    ).toBe("dark");
  });
});

describe("tone helpers", () => {
  it("only treats the literal dark value as dark", () => {
    expect(toneOf("dark")).toBe("dark");
    expect(toneOf("light")).toBe("light");
    expect(toneOf(undefined)).toBe("light");
    expect(toneOf("")).toBe("light");
  });

  it("puts a 1 px intersection strip at the nav bottom", () => {
    expect(navLineRootMargin(900)).toBe("-44px 0px -855px 0px");
    expect(navLineRootMargin(30)).toBe("-44px 0px -0px 0px");
  });
});
