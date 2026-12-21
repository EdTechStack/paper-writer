import { fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal, onCleanup } from "solid-js";
import { motionIdle, setInstantMotion, setMotionTimeScale, setReducedMotionOverride, tapMotion, type Keyframes } from "../motion";
import { Swap } from "../motion/swap";

const tick = () => new Promise((r) => setTimeout(r, 0));

afterEach(() => {
  setMotionTimeScale(1);
  setInstantMotion(false);
  setReducedMotionOverride(null);
  tapMotion(null);
});

function buttons(container: HTMLElement) {
  return Array.from(container.querySelectorAll("button"));
}

describe("Swap", () => {
  it("renders the first child unwrapped and without animation", () => {
    const seen: Keyframes[] = [];
    tapMotion((_el, to) => seen.push(to));
    const [key] = createSignal(1);
    const { container } = render(() => <Swap key={key()}>{() => <button>v{key()}</button>}</Swap>);
    expect(buttons(container).map((b) => b.textContent)).toEqual(["v1"]);
    expect(seen).toHaveLength(0);
  });

  // Motion's JS clock in jsdom can jump under a loaded full-suite run and end the
  // ghost fade before the check; retry instead of asserting on wall time.
  it("keeps the old children as an inert ghost while the new ones are clickable", { retry: 2 }, async () => {
    // Slow time so a busy full-suite run cannot finish the 120 ms fade first.
    setMotionTimeScale(10);
    const [key, setKey] = createSignal(1);
    let clicked = false;
    const { container } = render(() => (
      <Swap key={key()}>
        {() => <button onClick={() => (clicked = true)}>v{key()}</button>}
      </Swap>
    ));
    setKey(2);
    await tick();

    const all = buttons(container);
    expect(all.map((b) => b.textContent).sort()).toEqual(["v1", "v2"]);
    const ghost = container.querySelector<HTMLElement>('[aria-hidden="true"]');
    expect(ghost).not.toBeNull();
    expect(ghost?.textContent).toContain("v1");
    expect(ghost?.style.pointerEvents).toBe("none");

    // The new view is interactive from the first frame, not after the fade.
    fireEvent.click(screen.getByText("v2"));
    expect(clicked).toBe(true);

    await motionIdle();
    expect(buttons(container).map((b) => b.textContent)).toEqual(["v2"]);
  });

  // Motion's JS clock in jsdom can jump under a loaded full-suite run and end the
  // ghost fade before the check; retry instead of asserting on wall time.
  it("strips ids from the ghost so the live view keeps them unique", { retry: 2 }, async () => {
    // The ghost must still be there when the assertion runs (120 ms fade under load).
    setMotionTimeScale(10);
    const [key, setKey] = createSignal(1);
    const { container } = render(() => (
      <Swap key={key()}>
        {() => (
          <div id="pane">
            <span id="label">v{key()}</span>
          </div>
        )}
      </Swap>
    ));
    setKey(2);
    await tick();
    const ghost = container.querySelector<HTMLElement>('[aria-hidden="true"]');
    expect(ghost?.textContent).toContain("v1");
    expect(ghost?.querySelectorAll("[id]")).toHaveLength(0);
    expect(container.querySelectorAll("#pane")).toHaveLength(1);
  });

  // Motion's JS clock in jsdom can jump under a loaded full-suite run and end the
  // ghost fade before the check; retry instead of asserting on wall time.
  it("drops the oldest ghost when a second change interrupts the first", { retry: 2 }, async () => {
    // Slow time so a busy machine cannot finish the 120 ms ghost fade before the check.
    setMotionTimeScale(10);
    const [key, setKey] = createSignal(1);
    const { container } = render(() => <Swap key={key()}>{() => <button>v{key()}</button>}</Swap>);
    setKey(2);
    await tick();
    setKey(3);

    // The key change swaps synchronously: exactly one ghost (the v2 view) right away.
    const ghosts = container.querySelectorAll('[aria-hidden="true"]');
    expect(ghosts).toHaveLength(1);
    expect(ghosts[0]?.textContent).toContain("v2");
    expect(buttons(container).map((b) => b.textContent)).toContain("v3");
  });

  it("swaps at once with no ghost in instant mode", async () => {
    setInstantMotion(true);
    const [key, setKey] = createSignal(1);
    const { container } = render(() => <Swap key={key()}>{() => <button>v{key()}</button>}</Swap>);
    setKey(2);
    await tick();
    expect(container.querySelector('[aria-hidden="true"]')).toBeNull();
    expect(buttons(container).map((b) => b.textContent)).toEqual(["v2"]);
  });

  it("does not ghost a re-render that keeps the same key", async () => {
    const [key, setKey] = createSignal(1, { equals: false });
    const { container } = render(() => <Swap key={key()}>{() => <button>v{key()}</button>}</Swap>);
    setKey(1);
    await tick();
    expect(container.querySelector('[aria-hidden="true"]')).toBeNull();
    expect(buttons(container).map((b) => b.textContent)).toEqual(["v1"]);
  });

  it("keeps the live view reactive when a re-render keeps the key", async () => {
    // The Library inspector case: key = paper id, content = the paper's state.
    const [paper, setPaper] = createSignal({ id: "a", read: false });
    const { container } = render(() => (
      <Swap key={paper().id}>{() => <button>{paper().read ? "read" : "unread"}</button>}</Swap>
    ));
    setPaper({ id: "a", read: true });
    await tick();
    expect(container.querySelector('[aria-hidden="true"]')).toBeNull();
    expect(buttons(container).map((b) => b.textContent)).toEqual(["read"]);
  });

  it("clones the leaving view before its cleanups run", async () => {
    setMotionTimeScale(10);
    const [key, setKey] = createSignal(1);
    let cleaned = 0;
    const View = (p: { n: number }) => {
      onCleanup(() => cleaned++);
      return <button>v{p.n}</button>;
    };
    const { container } = render(() => <Swap key={key()}>{() => <View n={key()} />}</Swap>);
    setKey(2);
    // The ghost holds the old view; its component is torn down only afterwards.
    expect(container.querySelector('[aria-hidden="true"]')?.textContent).toContain("v1");
    await tick();
    expect(cleaned).toBe(1);
  });

  it("fades opacity only under reduced motion, even with a position hint", async () => {
    setReducedMotionOverride(true);
    const seen: Array<Record<string, unknown>> = [];
    tapMotion((_el, to) => seen.push(to as Record<string, unknown>));
    const [key, setKey] = createSignal(1);
    render(() => (
      <Swap key={key()} from={{ x: 12, y: 4 }}>
        {() => <button>v{key()}</button>}
      </Swap>
    ));
    setKey(2);
    await tick();
    expect(seen.length).toBeGreaterThan(0);
    for (const to of seen) expect(Object.keys(to)).toEqual(["opacity"]);
  });

  it("uses the `from` hint for the entrance and leaves rest untouched", async () => {
    const seen: Keyframes[] = [];
    tapMotion((_el, to) => seen.push(to));
    const [key, setKey] = createSignal(1);
    render(() => (
      <Swap key={key()} from={(prev, next) => ({ x: (next as number) > (prev as number) ? 12 : -12 })}>
        {() => <button>v{key()}</button>}
      </Swap>
    ));
    setKey(2);
    await tick();
    const entrance = seen.find((to) => "x" in to);
    expect(entrance).toMatchObject({ x: [12, 0] });
    // The new view stays opaque under the fading ghost (true cross-dissolve, no dip).
    expect(entrance).not.toHaveProperty("opacity");
  });
});
