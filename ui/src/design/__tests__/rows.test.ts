import { insertRow, removeRow, setInstantMotion, setReducedMotionOverride, tapMotion } from "../motion";

function row(height = 52): HTMLDivElement {
  const el = document.createElement("div");
  el.getBoundingClientRect = () =>
    ({ x: 0, y: 0, top: 0, left: 0, width: 100, height, right: 100, bottom: height, toJSON: () => ({}) }) as DOMRect;
  return el;
}

type Call = { to: Record<string, unknown>; transition: Record<string, unknown> };
const calls: Call[] = [];

beforeEach(() => {
  calls.length = 0;
  tapMotion((_el, to, transition) => calls.push({ to: to as Record<string, unknown>, transition: transition as Record<string, unknown> }));
});

afterEach(() => {
  tapMotion(null);
  setReducedMotionOverride(null);
  setInstantMotion(false);
  document.body.innerHTML = "";
});

describe("insertRow", () => {
  it("expands from height 0 and fades in, then restores the row styles", async () => {
    const el = row();
    const flash = document.createElement("span");
    const controls = insertRow(el, flash);

    expect(el.style.height).toBe("0px");
    expect(el.style.minHeight).toBe("0");
    expect(calls[0]!.to).toMatchObject({ height: "52px", opacity: [0, 1] });
    expect(calls[1]!.to).toEqual({ opacity: 0 });

    controls.complete();
    await controls.finished;
    expect(el.style.height).toBe("");
    expect(el.style.minHeight).toBe("");
    expect(el.style.overflow).toBe("");
  });

  it("jumps to the end state in instant mode", async () => {
    setInstantMotion(true);
    const el = row();
    const controls = insertRow(el);
    expect(controls.state).toBe("finished");
    await Promise.resolve();
    expect(el.style.height).toBe("");
  });

  it("animates opacity only under reduced motion", () => {
    setReducedMotionOverride(true);
    insertRow(row());
    expect(calls).toHaveLength(1);
    expect(calls[0]!.to).toEqual({ opacity: [0, 1] });
    expect(calls[0]!.transition).toMatchObject({ duration: 0.15 });
  });
});

describe("removeRow", () => {
  it("collapses to height 0 and fades out", () => {
    const el = row();
    removeRow(el);
    expect(el.style.height).toBe("52px");
    expect(el.style.minHeight).toBe("0");
    expect(calls[0]!.to).toEqual({ height: "0px", opacity: 0 });
  });

  it("reaches the end state in instant mode", () => {
    setInstantMotion(true);
    const el = row();
    const controls = removeRow(el);
    expect(controls.state).toBe("finished");
    expect(el.style.height).toBe("0px");
    expect(el.style.opacity).toBe("0");
  });

  it("animates opacity only under reduced motion", () => {
    setReducedMotionOverride(true);
    removeRow(row());
    expect(calls).toHaveLength(1);
    expect(calls[0]!.to).toEqual({ opacity: 0 });
  });
});
