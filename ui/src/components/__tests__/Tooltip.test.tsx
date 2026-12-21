import { fireEvent, render, screen } from "@solidjs/testing-library";
import { vi } from "vitest";
import { Tooltip, HOVER_INTENT_MS, INSTANT_WINDOW_MS, resetTooltipIntent, tooltipDelay } from "../Tooltip";

describe("tooltipDelay (macOS hover intent)", () => {
  it("waits 600 ms for a fresh hover", () => {
    expect(tooltipDelay(10_000, -Infinity)).toBe(HOVER_INTENT_MS);
    expect(HOVER_INTENT_MS).toBe(600);
  });

  it("shows instantly for 800 ms after a tooltip appeared", () => {
    expect(INSTANT_WINDOW_MS).toBe(800);
    expect(tooltipDelay(1_000, 500)).toBe(0);
    expect(tooltipDelay(1_300, 500)).toBe(0);
    expect(tooltipDelay(1_301, 500)).toBe(HOVER_INTENT_MS);
  });

  it("honours a caller delay only outside the instant window", () => {
    expect(tooltipDelay(10_000, -Infinity, 120)).toBe(120);
    expect(tooltipDelay(600, 500, 120)).toBe(0);
  });
});

describe("Tooltip", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    resetTooltipIntent();
  });
  afterEach(() => vi.useRealTimers());

  const renderTip = () =>
    render(() => (
      <Tooltip content="LaTeX support is on the way. Typst works today.">
        <button type="button">LaTeX</button>
      </Tooltip>
    ));

  it("waits for the hover intent before showing", () => {
    const { container } = renderTip();
    const wrap = container.querySelector("span")!;
    fireEvent.pointerEnter(wrap);
    vi.advanceTimersByTime(HOVER_INTENT_MS - 1);
    expect(screen.queryByRole("tooltip")).toBeNull();
    vi.advanceTimersByTime(1);
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
  });

  it("describes the trigger for screen readers", async () => {
    renderTip();
    const trigger = screen.getByRole("button");
    await Promise.resolve();
    expect(trigger.getAttribute("aria-describedby")).toMatch(/^tip-/);
  });

  it("hides again on pointer leave", () => {
    const { container } = renderTip();
    const wrap = container.querySelector("span")!;
    fireEvent.pointerEnter(wrap);
    vi.advanceTimersByTime(HOVER_INTENT_MS);
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    fireEvent.pointerLeave(wrap);
    vi.advanceTimersByTime(1);
    const tip = screen.queryByRole("tooltip") as HTMLElement | null;
    // It leaves along the enter path (opacity 0) before unmounting.
    expect(tip === null || tip.style.opacity === "0").toBe(true);
  });

  it("shows the next tooltip instantly within the warm window", () => {
    const { container } = renderTip();
    const wrap = container.querySelector("span")!;
    fireEvent.pointerEnter(wrap);
    vi.advanceTimersByTime(HOVER_INTENT_MS);
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    fireEvent.pointerLeave(wrap);
    vi.advanceTimersByTime(100);
    // A second hover inside the window skips the wait entirely.
    fireEvent.pointerEnter(wrap);
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
  });

  it("does not show when disabled", () => {
    const { container } = render(() => (
      <Tooltip content="no" disabled>
        <button type="button">x</button>
      </Tooltip>
    ));
    fireEvent.pointerEnter(container.querySelector("span")!);
    vi.advanceTimersByTime(HOVER_INTENT_MS * 2);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
