import { describe, expect, it } from "vitest";
import { clipUtf8 } from "./limits";

describe("clipUtf8", () => {
  it("cuts by UTF-8 bytes without splitting a character", () => {
    expect(clipUtf8("hello", 10)).toBe("hello");
    const clipped = clipUtf8("é".repeat(300), 5);
    expect(new TextEncoder().encode(clipped).length).toBeLessThanOrEqual(5);
    expect(clipped).toBe("éé");
    const emoji = clipUtf8("a" + "😀".repeat(5), 6);
    expect(new TextEncoder().encode(emoji).length).toBeLessThanOrEqual(6);
    expect(emoji).toBe("a😀");
  });
});
