import { flip, setInstantMotion, setReducedMotionOverride, tapMotion } from "../motion";

function rect(top: number, left = 0, height = 52): DOMRect {
  return { x: left, y: top, top, left, width: 100, height, right: left + 100, bottom: top + height, toJSON: () => ({}) } as DOMRect;
}

function item(key: string, positions: Map<string, number>): HTMLDivElement {
  const el = document.createElement("div");
  el.setAttribute("data-flip-key", key);
  el.getBoundingClientRect = () => rect(positions.get(key) ?? 0);
  return el;
}

type Call = { el: Element; key: string | null; to: Record<string, unknown> };

const calls: Call[] = [];

beforeEach(() => {
  calls.length = 0;
  tapMotion((el, to) => calls.push({ el, key: el.getAttribute("data-flip-key"), to: to as Record<string, unknown> }));
});

afterEach(() => {
  tapMotion(null);
  setReducedMotionOverride(null);
  setInstantMotion(false);
  document.body.innerHTML = "";
});

describe("flip", () => {
  it("glides only the items that stayed, never the unmoved ones", async () => {
    const container = document.createElement("div");
    const positions = new Map([
      ["a", 0],
      ["b", 52],
      ["c", 104],
    ]);
    const a = item("a", positions);
    const b = item("b", positions);
    const c = item("c", positions);
    container.append(a, b, c);
    document.body.append(container);

    await flip(container, () => {
      // b/a swap places; c did not move.
      container.append(b, a, c);
      positions.set("b", 0);
      positions.set("a", 52);
    });

    const keys = calls.map((c) => c.key);
    expect(keys).toContain("a");
    expect(keys).toContain("b");
    expect(keys).not.toContain("c");
    expect(calls.find((c) => c.key === "a")!.to).toEqual({ x: 0, y: 0 });
  });

  it("fades new items in", async () => {
    const container = document.createElement("div");
    const positions = new Map([["a", 0]]);
    container.append(item("a", positions));
    document.body.append(container);

    await flip(container, () => {
      positions.set("b", 52);
      container.append(item("b", positions));
    });

    const added = calls.find((c) => c.key === "b");
    expect(added?.to).toEqual({ opacity: [0, 1] });
  });

  it("cross-fades the container instead when more than 40 visible items moved", async () => {
    const container = document.createElement("div");
    const positions = new Map<string, number>();
    const items: HTMLDivElement[] = [];
    for (let i = 0; i < 41; i++) {
      positions.set(`k${i}`, i * 52);
      items.push(item(`k${i}`, positions));
    }
    container.append(...items);
    document.body.append(container);

    await flip(container, () => {
      for (let i = 0; i < 41; i++) positions.set(`k${i}`, (i + 1) * 52);
    });

    expect(calls).toHaveLength(1);
    expect(calls[0]!.el).toBe(container);
    expect(calls[0]!.to).toEqual({ opacity: [0.4, 1] });
  });

  it("only mutates under reduced motion", async () => {
    setReducedMotionOverride(true);
    const container = document.createElement("div");
    const positions = new Map([["a", 0]]);
    container.append(item("a", positions));
    document.body.append(container);

    await flip(container, () => {
      positions.set("a", 52);
    });

    expect(calls).toHaveLength(0);
  });

  it("lands items at their new place in instant mode", async () => {
    setInstantMotion(true);
    const container = document.createElement("div");
    const positions = new Map([
      ["a", 0],
      ["b", 52],
    ]);
    const a = item("a", positions);
    const b = item("b", positions);
    container.append(a, b);
    document.body.append(container);

    await flip(container, () => {
      container.append(b, a);
      positions.set("b", 0);
      positions.set("a", 52);
    });

    expect(a.style.transform).toBe("");
    expect(b.style.transform).toBe("");
  });

  it("leaves a fading ghost when asked", async () => {
    const container = document.createElement("div");
    const positions = new Map([
      ["a", 0],
      ["b", 52],
    ]);
    const a = item("a", positions);
    const b = item("b", positions);
    container.append(a, b);
    document.body.append(container);

    await flip(
      container,
      () => {
        b.remove();
        positions.set("a", 0);
      },
      { ghost: true },
    );

    expect(document.querySelector("[data-flip-ghost]")).not.toBeNull();
  });
});
