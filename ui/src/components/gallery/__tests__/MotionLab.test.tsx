import { fireEvent, render, screen } from "@solidjs/testing-library";
import { ToastHost } from "~/components/Toast";
import * as motion from "~/design/motion";
import { tapMotion } from "~/design/motion";
import { MotionLab } from "../MotionLab";

vi.mock("~/design/motion", async (importOriginal) => {
  const actual = await importOriginal<typeof import("~/design/motion")>();
  return {
    ...actual,
    setInstantMotion: vi.fn(actual.setInstantMotion),
    setMotionTimeScale: vi.fn(actual.setMotionTimeScale),
    setReducedMotionOverride: vi.fn(actual.setReducedMotionOverride),
  };
});

const CODES = [
  "A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "A12", "A13",
  "B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9",
  "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9",
  "D1", "D2", "D3", "D4", "D5", "D6",
];

describe("MotionLab", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("renders one card per catalogue row, each with a trigger", () => {
    render(() => <MotionLab />);
    expect(document.querySelectorAll("[data-motion-row]")).toHaveLength(CODES.length);
    for (const code of CODES) {
      const row = document.querySelector<HTMLElement>(`[data-motion-row="${code}"]`);
      expect(row, code).not.toBeNull();
      expect(row!.querySelector("button, [role='button']"), code).not.toBeNull();
    }
  });

  it("turns instant motion off while mounted and restores the boot value on cleanup", () => {
    motion.setInstantMotion(true);
    const view = render(() => <MotionLab />);
    expect(motion.instantMotion()).toBe(false);
    view.unmount();
    expect(motion.instantMotion()).toBe(true);
  });

  it("slow-motion and reduce-motion switches call the motion API", () => {
    render(() => <MotionLab />);
    fireEvent.click(screen.getByRole("switch", { name: "Slow motion ×5" }));
    expect(motion.setMotionTimeScale).toHaveBeenCalledWith(5);
    fireEvent.click(screen.getByRole("switch", { name: "Reduce motion" }));
    expect(motion.setReducedMotionOverride).toHaveBeenCalledWith(true);
  });

  it("puts the dev overrides back on unmount", () => {
    const view = render(() => <MotionLab />);
    fireEvent.click(screen.getByRole("switch", { name: "Slow motion ×5" }));
    fireEvent.click(screen.getByRole("switch", { name: "Reduce motion" }));
    view.unmount();
    expect(motion.setMotionTimeScale).toHaveBeenLastCalledWith(1);
    expect(motion.setReducedMotionOverride).toHaveBeenLastCalledWith(null);
  });

  it("every row starts a real motion (B5 is the deliberate no-motion row)", async () => {
    // jsdom has no layout: give every element a 200×24 box at its sibling index
    // so FLIP sees rows move. Restored after the walk.
    const rectSpy = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const parent = this.parentElement;
      const index = parent ? Array.prototype.indexOf.call(parent.children, this) : 0;
      const top = index * 30;
      return { x: 0, y: top, top, left: 0, right: 200, bottom: top + 24, width: 200, height: 24, toJSON: () => ({}) } as DOMRect;
    });
    const view = render(() => (
      <>
        <MotionLab />
        <ToastHost />
      </>
    ));
    const taps: string[] = [];
    tapMotion((el, to) => taps.push(`${el.tagName}:${Object.keys(to).join(",")}`));
    try {
      for (const code of CODES) {
        if (code === "B5") continue;
        taps.length = 0;
        await TRIGGERS[code]!(card(code));
        await new Promise((resolve) =>
          setTimeout(resolve, code === "A9" ? 610 : code === "B8" ? 220 : code === "B9" || code === "B1" ? 80 : 0),
        );
        expect(taps.length, code).toBeGreaterThan(0);
      }
    } finally {
      tapMotion(null);
      rectSpy.mockRestore();
      view.unmount();
    }
  });
});

function card(code: string): HTMLElement {
  const el = document.querySelector<HTMLElement>(`[data-motion-row="${code}"]`);
  if (!el) throw new Error(`missing row ${code}`);
  return el;
}

function clickText(root: HTMLElement, text: string): void {
  const button = [...root.querySelectorAll<HTMLElement>("button, [role='button']")].find((el) => el.textContent?.includes(text));
  if (!button) throw new Error(`no trigger "${text}"`);
  fireEvent.click(button);
}

const TRIGGERS: Record<string, (root: HTMLElement) => void | Promise<void>> = {
  A1: (root) => clickText(root, "Notes"),
  A2: (root) => clickText(root, "Back"),
  A3: (root) => clickText(root, "Retrieval Strategies"),
  A4: (root) => clickText(root, "Filter unread"),
  A5: (root) => clickText(root, "Enter Select mode"),
  A6: (root) => clickText(root, "Notes"),
  A7: (root) => clickText(root, "Collapse sidebar"),
  A8: (root) => clickText(root, "Open menu"),
  A9: (root) => {
    const button = [...root.querySelectorAll<HTMLElement>("button")].find((el) => el.textContent?.includes("Hover: Add"));
    if (!button?.parentElement) throw new Error("no tooltip trigger");
    fireEvent.pointerEnter(button.parentElement);
  },
  A10: (root) => clickText(root, "Advanced"),
  A11: (root) => clickText(root, "new"),
  A12: (root) => clickText(root, "Show real toast"),
  A13: (root) => clickText(root, "Relaunch"),
  B1: (root) => clickText(root, "Reverse order"),
  B2: (root) => clickText(root, "Insert paper"),
  B3: (root) => clickText(root, "Remove first"),
  B4: (root) => clickText(root, "Enter Select mode"),
  B5: () => {},
  B6: (root) => clickText(root, "Show select bar"),
  B7: (root) => clickText(root, "Replay grid"),
  B8: (root) => clickText(root, "Load rows"),
  B9: (root) => {
    const handle = root.querySelector<HTMLElement>("[aria-label='Drag Paper 01']");
    const list = root.querySelector<HTMLElement>("[aria-label='Reorder rows']");
    if (!handle || !list) throw new Error("no drag target");
    fireEvent.pointerDown(handle, { button: 0, clientY: 0, pointerId: 1 });
    fireEvent.pointerMove(list, { clientY: 30, pointerId: 1 });
    fireEvent.pointerUp(list, { clientY: 30, pointerId: 1 });
  },
  C1: (root) => clickText(root, "Evaluation"),
  C2: (root) => clickText(root, "Hide inspector"),
  C3: (root) => clickText(root, "Notes"),
  C4: (root) => clickText(root, "Enter focus"),
  C5: (root) => clickText(root, "Reading queue"),
  C6: (root) => clickText(root, "Paint highlight"),
  C7: (root) => {
    const dot = root.querySelector<HTMLElement>("[aria-label='v20']");
    if (!dot) throw new Error("no timeline dot");
    fireEvent.click(dot);
  },
  C8: (root) => clickText(root, "Show diagnostic"),
  C9: (root) => clickText(root, "Typst"),
  D1: (root) => {
    const button = [...root.querySelectorAll<HTMLElement>("button")].find((el) => el.textContent?.includes("Create project"));
    if (!button) throw new Error("no press target");
    button.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 }));
  },
  D2: (root) => clickText(root, "Pin"),
  D3: (root) => clickText(root, "Draw check"),
  D4: (root) => clickText(root, "Next state"),
  D5: (root) => clickText(root, "Advance"),
  D6: (root) => clickText(root, "Next"),
};
