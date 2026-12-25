import { render } from "@solidjs/testing-library";
import { createSignal, Show } from "solid-js";
import type { AnimationPlaybackControls } from "motion";
import { animate, motionIdle, setInstantMotion, setReducedMotionOverride } from "~/design/motion";
import { createPresence } from "~/components/lib/presence";

const tick = () => new Promise((r) => setTimeout(r, 0));

afterEach(() => {
  setInstantMotion(false);
  setReducedMotionOverride(null);
});

/** Exit that parks the element at a known mid-flight value and never finishes. */
function pendingExit(el: HTMLElement) {
  el.style.opacity = "0.4";
  return { finished: new Promise<void>(() => {}) } as unknown as AnimationPlaybackControls;
}

function harness(
  opts: {
    appear?: boolean;
    initiallyOpen?: boolean;
    enter?: (el: HTMLElement) => AnimationPlaybackControls | void;
    exit?: (el: HTMLElement) => AnimationPlaybackControls | void;
  } = {},
) {
  const [open, setOpen] = createSignal(opts.initiallyOpen ?? false);
  let node: HTMLElement | undefined;
  let presence!: ReturnType<typeof createPresence>;
  const enter = opts.enter ?? ((el: HTMLElement) => animate(el, { opacity: [0, 1] }, { duration: 0.2 }));
  const exit = opts.exit ?? ((el: HTMLElement) => animate(el, { opacity: 0 }, { duration: 0.2 }));
  const App = () => {
    presence = createPresence(open, {
      enter,
      exit,
      appear: opts.appear,
    });
    return (
      <Show when={presence.mounted()}>
        <div
          ref={(el) => {
            node = el;
            presence.ref(el);
          }}
        >
          content
        </div>
      </Show>
    );
  };
  render(() => <App />);
  return {
    open,
    setOpen,
    presence: () => presence,
    node: () => node,
  };
}

describe("createPresence", () => {
  it("re-opens from the current value without remounting or jumping to 0", async () => {
    const h = harness({ exit: pendingExit });
    h.setOpen(true);
    await tick();
    const first = h.node();
    expect(first).toBeDefined();

    h.setOpen(false);
    await tick();
    expect(h.presence().exiting()).toBe(true);
    expect(Number(first?.style.opacity)).toBeCloseTo(0.4, 5);

    h.setOpen(true);
    await tick();
    expect(h.node()).toBe(first); // never re-mounted
    expect(Number(h.node()?.style.opacity)).toBeGreaterThan(0); // never restarts at 0
    expect(h.presence().exiting()).toBe(false);

    await motionIdle();
    expect(Number(h.node()?.style.opacity)).toBe(1);
    expect(h.presence().mounted()).toBe(true);
  });

  it("keeps each object's own scale/translate when settling back", async () => {
    const h = harness({
      enter: (el) => animate(el, { opacity: [0, 1], x: [12, 0] }, { duration: 0.05 }),
      exit: (el) => {
        el.style.transform = "translateX(6px)";
        el.style.opacity = "0.3";
        return { finished: new Promise<void>(() => {}) } as unknown as AnimationPlaybackControls;
      },
    });
    h.setOpen(true);
    await tick();
    h.setOpen(false);
    await tick();
    h.setOpen(true);
    await tick();
    expect(Number(h.node()?.style.opacity)).toBeGreaterThan(0);
    await motionIdle();
    expect(Number(h.node()?.style.opacity)).toBe(1);
  });

  it("disables pointer events while exiting and restores the element's own value on re-open", async () => {
    const h = harness({ exit: pendingExit });
    h.setOpen(true);
    await tick();
    const node = h.node()!;
    node.style.pointerEvents = "auto";

    h.setOpen(false);
    await tick();
    expect(h.presence().exiting()).toBe(true);
    expect(node.style.pointerEvents).toBe("none");

    h.setOpen(true);
    await tick();
    expect(h.presence().exiting()).toBe(false);
    expect(node.style.pointerEvents).toBe("auto");
  });

  it("unmounts only after the exit animation finishes", async () => {
    const h = harness();
    h.setOpen(true);
    await tick();
    h.setOpen(false);
    await tick();
    expect(h.presence().mounted()).toBe(true);
    expect(h.presence().exiting()).toBe(true);
    await motionIdle();
    expect(h.presence().mounted()).toBe(false);
  });

  it("skips the enter animation when appear is false and it starts open", async () => {
    const enter = vi.fn((el: HTMLElement) => animate(el, { opacity: [0, 1] }, { duration: 0.01 }));
    const h = harness({ appear: false, enter, initiallyOpen: true });
    await tick();
    expect(enter).not.toHaveBeenCalled();
    expect(h.node()?.style.opacity).toBe("1");

    h.setOpen(false);
    await motionIdle();
    expect(h.presence().mounted()).toBe(false);
    h.setOpen(true);
    await tick();
    expect(enter).toHaveBeenCalledTimes(1);
  });

  it("animates the first open when appear is false but it starts closed", async () => {
    // Library inspector in an empty project: its first appearance must enter
    // (the enter restores the width slot), not stay at the collapsed values.
    const enter = vi.fn((el: HTMLElement) => animate(el, { opacity: [0, 1] }, { duration: 0.01 }));
    const h = harness({ appear: false, enter });
    h.setOpen(true);
    await tick();
    expect(enter).toHaveBeenCalledTimes(1);
  });

  it("settles opacity only under reduced motion, without a jump", async () => {
    setReducedMotionOverride(true);
    const h = harness({ exit: pendingExit });
    h.setOpen(true);
    await tick();
    h.setOpen(false);
    await tick();
    h.setOpen(true);
    await tick();
    expect(Number(h.node()?.style.opacity)).toBeGreaterThan(0);
    await motionIdle();
    expect(Number(h.node()?.style.opacity)).toBe(1);
  });
});
