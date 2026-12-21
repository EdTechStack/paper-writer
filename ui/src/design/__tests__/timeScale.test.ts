import { animate, fade, motionTimeScale, setInstantMotion, setMotionTimeScale, spring, tapMotion, type Keyframes, type Transition } from "../motion";

afterEach(() => {
  setMotionTimeScale(1);
  setInstantMotion(false);
  tapMotion(null);
  document.documentElement.style.removeProperty("--fade-fast");
  document.documentElement.style.removeProperty("--fade-base");
});

function capture() {
  const calls: Array<{ to: Keyframes; transition: Transition }> = [];
  tapMotion((_el, to, transition) => calls.push({ to, transition }));
  return calls;
}

function numeric(value: unknown) {
  return (value as { duration?: number; delay?: number } | undefined) ?? {};
}

describe("slow motion time scale", () => {
  it("clamps to 1–10 and defaults to 1", () => {
    expect(motionTimeScale()).toBe(1);
    setMotionTimeScale(0);
    expect(motionTimeScale()).toBe(1);
    setMotionTimeScale(50);
    expect(motionTimeScale()).toBe(10);
    setMotionTimeScale(Number.NaN);
    expect(motionTimeScale()).toBe(1);
  });

  it("multiplies tween durations and delays in animate()", () => {
    const calls = capture();
    setMotionTimeScale(5);
    const el = document.createElement("div");
    const controls = animate(el, { opacity: 1 }, { ...fade.base, delay: 0.1 });
    controls.stop();
    const t = numeric(calls[0]?.transition);
    expect(t.duration).toBeCloseTo(1, 6);
    expect(t.delay).toBeCloseTo(0.5, 6);
    // Values stay untouched on the exported curve.
    expect(fade.base.duration).toBe(0.2);
  });

  it("multiplies spring durations", () => {
    const calls = capture();
    setMotionTimeScale(3);
    const el = document.createElement("div");
    animate(el, { x: 0 }, spring.default).stop();
    expect(numeric(calls[0]?.transition).duration).toBeCloseTo(1.05, 6);
  });

  it("passes every animate() call to the tap hook and removes it on null", () => {
    const calls = capture();
    const el = document.createElement("div");
    animate(el, { opacity: 1 }, fade.fast).stop();
    expect(calls).toHaveLength(1);
    tapMotion(null);
    animate(el, { opacity: 0 }, fade.fast).stop();
    expect(calls).toHaveLength(1);
  });

  it("scales the CSS fade tokens and restores them at 1", () => {
    setMotionTimeScale(5);
    const root = document.documentElement;
    expect(root.style.getPropertyValue("--fade-fast")).toBe("600ms ease-out");
    expect(root.style.getPropertyValue("--fade-base")).toBe("1000ms ease-out");
    setMotionTimeScale(1);
    expect(root.style.getPropertyValue("--fade-fast")).toBe("");
    expect(root.style.getPropertyValue("--fade-base")).toBe("");
  });
});
