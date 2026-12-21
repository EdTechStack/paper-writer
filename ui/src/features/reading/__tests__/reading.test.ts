import { dragOffset, dropSlot, moveItem, shiftFor, slotAt } from "../reorder";
import { FLUSH_MS, IDLE_MS, ReadingClock } from "../tracking";

describe("up next reorder", () => {
  it("moves items", () => {
    expect(moveItem(["a", "b", "c", "d"], 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(moveItem(["a", "b", "c"], 2, 0)).toEqual(["c", "a", "b"]);
    expect(moveItem(["a", "b"], 0, 9)).toEqual(["b", "a"]);
  });

  it("tracks 1:1 inside the list and rubber-bands beyond", () => {
    expect(dragOffset(40, 1, 5, 54)).toBe(40);
    const past = dragOffset(-200, 1, 5, 54);
    expect(past).toBeLessThan(-54);
    expect(past).toBeGreaterThan(-200);
  });

  it("picks slots from the position and the flick", () => {
    expect(slotAt(30, 0, 5, 54)).toBe(1);
    expect(slotAt(-1000, 2, 5, 54)).toBe(0);
    expect(dropSlot(10, 0, 0, 5, 54)).toBe(0);
    expect(dropSlot(10, 2000, 0, 5, 54)).toBeGreaterThan(1);
  });

  it("shifts the rows in between", () => {
    expect(shiftFor(1, 0, 2, 54)).toBe(-54);
    expect(shiftFor(3, 0, 2, 54)).toBe(0);
    expect(shiftFor(1, 3, 1, 54)).toBe(54);
    expect(shiftFor(3, 3, 1, 54)).toBe(0);
  });
});

describe("reading clock", () => {
  it("counts only while visible, focused and recently active", () => {
    const c = new ReadingClock(0);
    for (let t = 1000; t <= 10_000; t += 1000) c.tick(t, true, true);
    expect(c.take()).toBe(10);
    c.tick(11_000, false, true);
    c.tick(12_000, true, false);
    expect(c.take()).toBe(0);
    // Idle for more than 2 minutes: stops counting until the next input.
    for (let t = 13_000; t <= 13_000 + IDLE_MS + 5000; t += 1000) c.tick(t, true, true);
    const counted = c.take();
    expect(counted).toBeLessThanOrEqual(IDLE_MS / 1000);
    c.input(200_000);
    c.tick(200_000, true, true);
    c.take();
    c.tick(201_000, true, true);
    expect(c.take()).toBe(1);
    expect(FLUSH_MS).toBe(60_000);
  });

  it("stays inactive when hidden, blurred or idle so the timers can stop", () => {
    const c = new ReadingClock(0);
    expect(c.active(1000, true, true)).toBe(true);
    expect(c.active(1000, false, true)).toBe(false);
    expect(c.active(1000, true, false)).toBe(false);
    expect(c.active(IDLE_MS + 1, true, true)).toBe(false);
    c.input(IDLE_MS + 2);
    expect(c.active(IDLE_MS + 2, true, true)).toBe(true);
  });

  it("caps long gaps (sleep) and carries remainders", () => {
    const c = new ReadingClock(0);
    c.tick(60_000, true, true);
    expect(c.take()).toBe(5);
    c.tick(60_500, true, true);
    expect(c.take()).toBe(0);
    c.tick(61_000, true, true);
    expect(c.take()).toBe(1);
  });
});
