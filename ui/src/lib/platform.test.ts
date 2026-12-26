import { describe, expect, it } from "vitest";
import { byPlatform, detectHttpSchemes, detectPlatform } from "./platform";

describe("platform", () => {
  it("recognises the three webviews", () => {
    expect(detectPlatform({ platform: "MacIntel", userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)" })).toBe("mac");
    expect(detectPlatform({ platform: "Win32", userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143" })).toBe("windows");
    expect(detectPlatform({ platform: "Linux x86_64", userAgent: "Mozilla/5.0 (X11; Linux x86_64)" })).toBe("linux");
    expect(detectPlatform(undefined)).toBe("linux");
  });

  it("lets a dev build force a platform and ignores unknown values", () => {
    expect(detectPlatform({ platform: "MacIntel" }, "windows")).toBe("windows");
    expect(detectPlatform({ platform: "MacIntel" }, "beos")).toBe("mac");
  });

  it("detects WebView2 by its real user agent", () => {
    expect(detectHttpSchemes({ userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143" })).toBe(true);
    expect(detectHttpSchemes({ userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)" })).toBe(false);
    expect(detectHttpSchemes(undefined)).toBe(false);
  });

  it("falls back from Linux to the Windows value", () => {
    expect(byPlatform({ mac: "a", windows: "b" }, "linux")).toBe("b");
    expect(byPlatform({ mac: "a", windows: "b", linux: "c" }, "linux")).toBe("c");
    expect(byPlatform({ mac: "a", windows: "b" }, "mac")).toBe("a");
  });
});
