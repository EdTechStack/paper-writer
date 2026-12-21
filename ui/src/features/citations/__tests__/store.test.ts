import { beforeEach, describe, expect, it, vi } from "vitest";
import { citationsVersion, resetCitationTimers, scheduleCitationBump } from "../store";

beforeEach(() => {
  resetCitationTimers();
});

describe("citation change events", () => {
  it("coalesces a burst of saves into one refresh", async () => {
    vi.useFakeTimers();
    const before = citationsVersion("p");
    scheduleCitationBump("p", 10);
    scheduleCitationBump("p", 10);
    scheduleCitationBump("p", 10);
    expect(citationsVersion("p")).toBe(before);
    await vi.advanceTimersByTimeAsync(20);
    expect(citationsVersion("p")).toBe(before + 1);
    vi.useRealTimers();
  });
});
