import { createLaunchGate } from "../launchGate";
import { pickQuote, QUOTES } from "../quotes";

describe("launch gate (00A shows only after 400 ms)", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  const gate = (enabled = true) => {
    const onShow = vi.fn();
    const onHide = vi.fn();
    const g = createLaunchGate({ threshold: 400, minVisible: 700, enabled: () => enabled, onShow, onHide, now: () => Date.now() });
    return { g, onShow, onHide };
  };

  it("never shows when startup finishes within the threshold", () => {
    const { g, onShow, onHide } = gate();
    g.start();
    vi.advanceTimersByTime(399);
    g.done();
    vi.advanceTimersByTime(5000);
    expect(onShow).not.toHaveBeenCalled();
    expect(onHide).not.toHaveBeenCalled();
  });

  it("shows after 400 ms and stays at least the minimum time", () => {
    const { g, onShow, onHide } = gate();
    g.start();
    vi.advanceTimersByTime(400);
    expect(onShow).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(100);
    g.done();
    expect(onHide).not.toHaveBeenCalled();
    vi.advanceTimersByTime(599);
    expect(onHide).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(onHide).toHaveBeenCalledTimes(1);
  });

  it("hides immediately when work ends after the minimum time", () => {
    const { g, onHide } = gate();
    g.start();
    vi.advanceTimersByTime(400 + 900);
    g.done();
    expect(onHide).toHaveBeenCalledTimes(1);
  });

  it("respects settings.general.show_launch_quote = false", () => {
    const { g, onShow } = gate(false);
    g.start();
    vi.advanceTimersByTime(1000);
    expect(onShow).not.toHaveBeenCalled();
    expect(g.state).toBe("done");
  });

  it("counts time already elapsed before start", () => {
    const { g, onShow } = gate();
    g.start(350);
    vi.advanceTimersByTime(50);
    expect(onShow).toHaveBeenCalledTimes(1);
  });

  it("cancel hides a visible launch screen", () => {
    const { g, onHide } = gate();
    g.start();
    vi.advanceTimersByTime(400);
    g.cancel();
    expect(onHide).toHaveBeenCalledTimes(1);
  });
});

describe("quotes", () => {
  it("has 12 attributed quotes and picks one", () => {
    expect(QUOTES).toHaveLength(12);
    expect(QUOTES.every((q) => q.text && q.author)).toBe(true);
    expect(pickQuote(() => 0)).toBe(QUOTES[0]);
    expect(pickQuote(() => 0.9999)).toBe(QUOTES[11]);
  });
});
