import { describe, expect, it } from "vitest";
import { crashWhen, fileName } from "../format";

describe("crash banner time", () => {
  it("says Today at HH:mm for the same day", () => {
    const now = new Date(2026, 10, 5, 13, 36);
    expect(crashWhen(new Date(2026, 10, 5, 9, 12).toISOString(), now)).toBe("Today at 09:12");
  });

  it("shows the date for an older crash", () => {
    const now = new Date(2026, 10, 6, 9, 0);
    expect(crashWhen(new Date(2026, 10, 5, 9, 12).toISOString(), now)).toBe("5 Nov at 09:12");
  });

  it("reduces a path to its file name", () => {
    expect(fileName("library/papers/x.toml.corrupt")).toBe("x.toml.corrupt");
    expect(fileName("thesis.toml")).toBe("thesis.toml");
  });
});
