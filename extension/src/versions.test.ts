import { describe, expect, it } from "vitest";
import { manifestVersions } from "../scripts/versions.mjs";

describe("manifestVersions", () => {
  it("writes a numeric Chrome version and always keeps version_name", () => {
    expect(manifestVersions("0.10.0")).toEqual({ version: "0.10.0", version_name: "0.10.0" });
    expect(manifestVersions("0.11.0-rc.1")).toEqual({ version: "0.11.0", version_name: "0.11.0-rc.1" });
    expect(manifestVersions("1.2.3.4-beta.2")).toEqual({
      version: "1.2.3.4",
      version_name: "1.2.3.4-beta.2",
    });
    expect(manifestVersions("2.0.0+build.5")).toEqual({
      version: "2.0.0",
      version_name: "2.0.0+build.5",
    });
  });

  it("rejects versions Chrome cannot take", () => {
    expect(() => manifestVersions("")).toThrow();
    expect(() => manifestVersions("v1.2.3")).toThrow();
    expect(() => manifestVersions("1.2.3.4.5")).toThrow();
    expect(() => manifestVersions("1.2.70000")).toThrow();
  });
});
