import { describe, expect, it } from "vitest";
import { manifestVersion } from "./version";

describe("manifestVersion", () => {
  it("uses version_name when present and falls back to version", () => {
    expect(manifestVersion({ version: "0.11.0", version_name: "0.11.0-rc.1" })).toBe("0.11.0-rc.1");
    expect(manifestVersion({ version: "0.10.0" })).toBe("0.10.0");
    expect(manifestVersion({ version: "0.11.0", version_name: "  " })).toBe("0.11.0");
    expect(manifestVersion(undefined)).toBe("0.0.0");
  });
});
