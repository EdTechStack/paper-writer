import { motionIdle, setInstantMotion, setMotionTimeScale, tapMotion, toggleLane } from "../motion";

/** A row: [check?][title][year]; title's left depends on whether the lane is in the flow. */
function setup() {
  const row = document.createElement("div");
  const title = document.createElement("span");
  const year = document.createElement("span");
  row.append(title, year);
  document.body.append(row);
  let check: HTMLElement | null = null;
  const laneInFlow = () => !!check;
  const rect = (left: number) => ({ left, top: 0, right: left + 10, bottom: 10, width: 10, height: 10, x: left, y: 0, toJSON() {} }) as DOMRect;
  title.getBoundingClientRect = () => rect(laneInFlow() ? 42 : 10);
  year.getBoundingClientRect = () => rect(300);
  const mount = (on: boolean) => {
    if (on && !check) {
      check = document.createElement("span");
      check.dataset.check = "";
      row.prepend(check);
    } else if (!on && check) {
      check.remove();
      check = null;
    }
  };
  const opts = () => ({
    rows: () => [row],
    isLane: (c: HTMLElement) => "check" in c.dataset,
    mount,
  });
  return { row, title, year, check: () => check, opts };
}

describe("toggleLane (Select mode, B4)", () => {
  afterEach(() => {
    tapMotion(null);
    setMotionTimeScale(1);
    setInstantMotion(false);
  });

  it("slides the lane in and glides only the cells that moved; right columns stay", () => {
    const t = setup();
    const moved: Element[] = [];
    tapMotion((el, to) => "x" in (to as object) && moved.push(el));
    toggleLane(true, t.opts());
    expect(t.check()).not.toBeNull();
    expect(moved).toContain(t.title);
    expect(moved).toContain(t.check()!);
    expect(moved).not.toContain(t.year);
  });

  it("leaving: the checkboxes vanish at once (no animation), only the title glides back", async () => {
    const t = setup();
    toggleLane(true, t.opts());
    await motionIdle();
    const moved: Element[] = [];
    tapMotion((el, to) => "x" in (to as object) && moved.push(el));
    toggleLane(false, t.opts());
    expect(t.check()).toBeNull();
    expect(moved).toEqual([t.title]);
  });
});

