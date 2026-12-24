import { drawCheck, paintIn, setInstantMotion, setReducedMotionOverride, tapMotion } from "../motion";

type Call = { el: Element; to: Record<string, unknown>; transition: Record<string, unknown> };
const calls: Call[] = [];

function path(): SVGPathElement {
  const el = document.createElementNS("http://www.w3.org/2000/svg", "path");
  Object.defineProperty(el, "getTotalLength", { value: () => 100 });
  return el as SVGPathElement;
}

beforeEach(() => {
  calls.length = 0;
  tapMotion((el, to, transition) => calls.push({ el, to: to as Record<string, unknown>, transition: transition as Record<string, unknown> }));
});

afterEach(() => {
  tapMotion(null);
  setReducedMotionOverride(null);
  setInstantMotion(false);
  document.body.innerHTML = "";
});

describe("drawCheck", () => {
  it("draws the stroke from full dash offset to zero", () => {
    const el = path();
    document.body.append(el);

    drawCheck(el);

    expect(el.style.strokeDasharray).toBe("100");
    expect(calls[0]!.to).toEqual({ strokeDashoffset: [100, 0] });
    expect(calls[0]!.transition).toMatchObject({ duration: 0.26, ease: "easeOut" });
  });

  it("fades the whole check under reduced motion", () => {
    setReducedMotionOverride(true);
    const el = path();

    drawCheck(el);

    expect(el.style.strokeDasharray).toBe("");
    expect(calls[0]!.to).toEqual({ opacity: [0, 1] });
  });

  it("reaches the end state in instant mode", () => {
    setInstantMotion(true);
    const el = path();
    const controls = drawCheck(el);
    expect(controls.state).toBe("finished");
    expect(el.style.strokeDashoffset).toBe("0");
  });
});

describe("paintIn", () => {
  it("scales in from the chosen edge", () => {
    const el = document.createElement("span");

    paintIn(el, "right");

    expect(el.style.transformOrigin).toBe("right center");
    expect(calls[0]!.to).toEqual({ scaleX: [0, 1] });
    expect(calls[0]!.transition).toMatchObject({ duration: 0.18, ease: "easeOut" });
  });

  it("fades only under reduced motion", () => {
    setReducedMotionOverride(true);
    const el = document.createElement("span");
    el.style.transform = "scaleX(0)";
    paintIn(el, "left");

    expect(el.style.transform).toBe("");
    expect(calls[0]!.to).toEqual({ opacity: [0, 1] });
    expect(calls[0]!.transition).toMatchObject({ duration: 0.15 });
  });

  it("reaches the end state in instant mode", () => {
    setInstantMotion(true);
    const controls = paintIn(document.createElement("span"));
    expect(controls.state).toBe("finished");
  });
});
