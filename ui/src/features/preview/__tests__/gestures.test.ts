import { createPressTracker, DOUBLE_CLICK_MS } from "../gestures";

const ev = (x: number, y: number, detail = 1, metaKey = false) => new MouseEvent("mouseup", { button: 0, clientX: x, clientY: y, detail, metaKey });

function tracker() {
  const clicks: { x: number }[] = [];
  let drags = 0;
  const t = createPressTracker({ capture: (e) => ({ x: e.clientX }), onClick: (hit) => clicks.push(hit), onDrag: () => drags++ });
  return { t, clicks, drags: () => drags };
}

describe("press tracker", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("< 4 px is a click (after the double-click window), ≥ 4 px a drag", () => {
    const { t, clicks, drags } = tracker();
    t.mousedown(ev(100, 100));
    t.mouseup(ev(102, 102)); // 2.8 px
    expect(clicks).toHaveLength(0);
    vi.advanceTimersByTime(DOUBLE_CLICK_MS);
    expect(clicks).toEqual([{ x: 102 }]);

    t.mousedown(ev(100, 100));
    t.mouseup(ev(104, 100)); // 4 px
    vi.advanceTimersByTime(DOUBLE_CLICK_MS);
    expect(clicks).toHaveLength(1);
    expect(drags()).toBe(1);
  });

  it("double and triple clicks never fire the click", () => {
    const { t, clicks } = tracker();
    t.mousedown(ev(50, 50, 1));
    t.mouseup(ev(50, 50, 1));
    vi.advanceTimersByTime(120);
    t.mousedown(ev(50, 50, 2));
    t.mouseup(ev(50, 50, 2));
    t.mousedown(ev(50, 50, 3));
    t.mouseup(ev(50, 50, 3));
    vi.advanceTimersByTime(1000);
    expect(clicks).toHaveLength(0);
  });

  it("⌘-click fires at once (links)", () => {
    const { t, clicks } = tracker();
    t.mousedown(ev(10, 10));
    t.mouseup(ev(10, 10, 1, true));
    expect(clicks).toHaveLength(1);
  });

  it("immediate mode (Document Settings): one action per click, double-click acts once, small moves still click", () => {
    const clicks: { x: number }[] = [];
    const t = createPressTracker({ capture: (e) => ({ x: e.clientX }), onClick: (hit) => clicks.push(hit), immediate: true });
    t.mousedown(ev(10, 10, 1));
    t.mouseup(ev(10, 10, 1));
    expect(clicks).toHaveLength(1);
    t.mousedown(ev(10, 10, 2));
    t.mouseup(ev(10, 10, 2));
    vi.advanceTimersByTime(1000);
    expect(clicks).toHaveLength(1);
    t.mousedown(ev(10, 10, 1));
    t.mouseup(ev(16, 10, 1));
    expect(clicks).toEqual([{ x: 10 }, { x: 16 }]);
  });
});
