import { describe, expect, it } from "vitest";
import { detectPlatform, platformFromQuery } from "~/lib/os";

describe("detectPlatform", () => {
  it.each([
    ["Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15", "mac"],
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64)", "windows"],
    ["Mozilla/5.0 (X11; Linux x86_64)", "linux"],
    ["Mozilla/5.0 (Linux; Android 14)", "mac"],
  ])("%s → %s", (ua, want) => expect(detectPlatform(ua)).toBe(want));
});

describe("platformFromQuery", () => {
  it("reads the forced ?os= snapshot query", () => {
    expect(platformFromQuery("?os=windows")).toBe("windows");
    expect(platformFromQuery("?card=3&os=linux")).toBe("linux");
    expect(platformFromQuery("?os=mac")).toBe("mac");
    expect(platformFromQuery("?os=beos")).toBeNull();
    expect(platformFromQuery("")).toBeNull();
  });
});
