/**
 * Issue 5b budgets (perf-motion rows) stay encoded: A1/C1 drop none, A3/B1/C2/C3
 * drop at most two, no observed task over 16 ms in any row.
 */
import { describe, expect, it } from "vitest";
import { LONG_TASK_MS, motionBudget, type LongTaskStats } from "~/dev/frameStats";

const long = (supported: boolean, max = 0): LongTaskStats => ({ supported, count: max ? 1 : 0, max_ms: max });

describe("Issue 5b motion budgets", () => {
  it("A1 needs zero dropped frames", () => {
    expect(motionBudget(0, long(true), 0).pass).toBe(true);
    expect(motionBudget(1, long(true), 0)).toMatchObject({ pass: false, dropped_ok: false });
  });

  it("A3/B1/C2/C3 allow at most two dropped frames", () => {
    for (const budget of [2, 2, 2, 2]) {
      expect(motionBudget(2, long(true), budget).pass).toBe(true);
      expect(motionBudget(3, long(true), budget)).toMatchObject({ pass: false, dropped_ok: false });
    }
  });

  it("fails a main-thread task over 16 ms", () => {
    expect(motionBudget(0, long(true, LONG_TASK_MS + 1), 0)).toMatchObject({ pass: false, long_task_ok: false });
    expect(motionBudget(0, long(true, LONG_TASK_MS), 0).pass).toBe(true);
  });

  it("judges WebKit by frame gaps when longtask entries are missing", () => {
    expect(motionBudget(1, long(false, 80), 2).pass).toBe(true);
    expect(motionBudget(3, long(false, 0), 2).pass).toBe(false);
  });
});
