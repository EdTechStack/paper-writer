import { describe, expect, it } from "vitest";
import { isUlid, makeUlid } from "./ulid";

describe("makeUlid", () => {
  it("makes 26 Crockford base32 characters", () => {
    const id = makeUlid(1700000000000);
    expect(id).toHaveLength(26);
    expect(isUlid(id)).toBe(true);
    expect(id).toMatch(/^[0-9A-HJKMNP-TV-Z]{26}$/);
  });

  it("sorts by time and uses random bits", () => {
    const random = new Uint8Array(10).fill(7);
    const a = makeUlid(1000, random);
    const b = makeUlid(2000, random);
    expect(a < b).toBe(true);
    const c = makeUlid(1000);
    const d = makeUlid(1000);
    expect(c).not.toBe(d);
  });

  it("rejects bad characters", () => {
    expect(isUlid("01ARZ3NDEKTSV4RRFFQ69G5FAV")).toBe(true);
    expect(isUlid("01ARZ3NDEKTSV4RRFFQ69G5FAU")).toBe(false);
  });
});
