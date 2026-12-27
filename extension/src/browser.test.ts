import { describe, expect, it } from "vitest";
import { detectBrowser } from "./browser";

describe("detectBrowser", () => {
  it("detects Chrome from userAgentData brands", () => {
    expect(
      detectBrowser({
        userAgent: "Mozilla/5.0 ... Chrome/159.0.0.0 Safari/537.36",
        userAgentData: {
          brands: [
            { brand: "Chromium" },
            { brand: "Google Chrome" },
            { brand: "Not_A Brand" },
          ],
        },
      }),
    ).toBe("chrome");
  });

  it("detects Edge from userAgentData brands", () => {
    expect(
      detectBrowser({
        userAgent: "Mozilla/5.0 ... Chrome/159.0.0.0 Safari/537.36 Edg/159.0.0.0",
        userAgentData: {
          brands: [
            { brand: "Chromium" },
            { brand: "Microsoft Edge" },
            { brand: "Not_A Brand" },
          ],
        },
      }),
    ).toBe("edge");
  });

  it("detects Search: no userAgentData and a Safari-like user agent", () => {
    expect(
      detectBrowser({
        userAgent:
          "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15",
      }),
    ).toBe("search");
  });

  it("returns null for Firefox and other unknown browsers", () => {
    expect(
      detectBrowser({
        userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:128.0) Gecko/20100101 Firefox/128.0",
      }),
    ).toBeNull();
    expect(
      detectBrowser({
        userAgent: "Mozilla/5.0 ... Chrome/120 Safari/537.36",
        userAgentData: { brands: [{ brand: "Chromium" }] },
      }),
    ).toBeNull();
  });

  it("returns null without navigator data", () => {
    expect(detectBrowser({})).toBeNull();
  });
});
