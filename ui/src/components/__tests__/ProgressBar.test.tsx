import { render } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { tapMotion } from "~/design/motion";
import { ProgressBar } from "../ProgressBar";

const tick = () => new Promise((r) => setTimeout(r, 0));

describe("ProgressBar (D5)", () => {
  it("moves forward with snappy and never jumps back", async () => {
    const [value, setValue] = createSignal(0.2);
    render(() => <ProgressBar value={value()} label="Export" />);
    const taps: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    try {
      setValue(0.6);
      await tick();
      expect(taps.at(-1)?.x).toBe("-40%");
      // A later, lower report (e.g. a reset from a stale event) must not jump back.
      setValue(0.1);
      await tick();
      expect(taps.at(-1)?.x).toBe("-40%");
    } finally {
      tapMotion(null);
    }
  });

  it("keeps a static 100 % bar visible (no fade at rest)", async () => {
    vi.useFakeTimers();
    const taps: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => taps.push(to as Record<string, unknown>));
    try {
      render(() => <ProgressBar value={1} label="Done" />);
      vi.advanceTimersByTime(600);
      expect(taps.some((to) => to.opacity === 0)).toBe(false);
    } finally {
      tapMotion(null);
      vi.useRealTimers();
    }
  });
});
