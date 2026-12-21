import { describe, expect, it } from "vitest";
import { IMAGE_RETRY_DELAYS, retryDelay, retryUrl } from "../retry";

describe("page image retry (4b #3)", () => {
  it("backs off and eventually gives up", () => {
    expect(retryDelay(0)).toBe(IMAGE_RETRY_DELAYS[0]);
    expect(retryDelay(IMAGE_RETRY_DELAYS.length - 1)).toBe(IMAGE_RETRY_DELAYS[IMAGE_RETRY_DELAYS.length - 1]);
    expect(retryDelay(IMAGE_RETRY_DELAYS.length)).toBeNull();
    expect(IMAGE_RETRY_DELAYS.every((d, i) => i === 0 || d > IMAGE_RETRY_DELAYS[i - 1]!)).toBe(true);
  });

  it("keeps the first URL and cache-busts later attempts", () => {
    expect(retryUrl("twpdf://p/s/0/low.png", 0)).toBe("twpdf://p/s/0/low.png");
    expect(retryUrl("twpdf://p/s/0/low.png", 2)).toBe("twpdf://p/s/0/low.png?r=2");
    expect(retryUrl("twpdf://p/s/0/2.00/0_0.png?x=1", 1)).toBe("twpdf://p/s/0/2.00/0_0.png?x=1&r=1");
  });
});
