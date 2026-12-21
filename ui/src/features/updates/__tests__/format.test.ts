import { describe, expect, it } from "vitest";
import { checkedAt, versionLine } from "../format";

const now = new Date("2026-11-05T14:36:00");

describe("update row copy", () => {
  it("says today / yesterday in local time", () => {
    expect(checkedAt("2026-11-05T08:12:00", now)).toBe("today at 08:12");
    expect(checkedAt("2026-11-04T17:40:00", now)).toBe("yesterday at 17:40");
    expect(checkedAt("2026-10-30T09:12:00", now)).toBe("30 Oct at 09:12");
  });

  it("builds the version line under the state", () => {
    const status = { state: { state: "up_to_date" as const }, current: "0.9.0", last_checked: "2026-11-05T08:12:00" };
    expect(versionLine(status, now)).toBe("Version 0.9.0 · Checked today at 08:12");
  });

  it("omits the check time before the first check", () => {
    const status = { state: { state: "up_to_date" as const }, current: "0.9.0", last_checked: null };
    expect(versionLine(status, now)).toBe("Version 0.9.0");
    expect(checkedAt(null, now)).toBe("");
  });
});
