import { describe, expect, it, vi } from "vitest";
import {
  createSheetController,
  isBackdropClick,
  isSheetId,
  parseSheetQuery,
  type Focusable,
  type SheetId,
} from "./logic";

function fakeButton() {
  return { focus: vi.fn() } satisfies Focusable;
}

describe("parseSheetQuery", () => {
  it("accepts the four known sheet ids", () => {
    for (const id of ["research", "notes", "writing", "history"] as const) {
      expect(parseSheetQuery(`?sheet=${id}`)).toBe(id);
    }
  });

  it("ignores unknown, missing and other params", () => {
    expect(parseSheetQuery("")).toBeNull();
    expect(parseSheetQuery("?sheet=exports")).toBeNull();
    expect(parseSheetQuery("?sheet=")).toBeNull();
    expect(parseSheetQuery("?other=research")).toBeNull();
  });

  it("reads the sheet param next to other params", () => {
    expect(parseSheetQuery("?utm=x&sheet=notes&ref=y")).toBe("notes");
    expect(isSheetId("notes")).toBe(true);
    expect(isSheetId("Notes")).toBe(false);
    expect(isSheetId(null)).toBe(false);
  });
});

describe("sheet open / close state", () => {
  it("opens from closed, notifies, and closes back to closed", () => {
    const states: Array<SheetId | null> = [];
    const c = createSheetController({ onChange: ({ active }) => states.push(active) });
    expect(c.active).toBeNull();
    expect(c.open("research")).toBe(true);
    expect(c.active).toBe("research");
    expect(c.close()).toBe("research");
    expect(c.active).toBeNull();
    expect(states).toEqual(["research", null]);
  });

  it("ignores a second open while one sheet is active", () => {
    const c = createSheetController();
    expect(c.open("notes")).toBe(true);
    expect(c.open("history")).toBe(false);
    expect(c.active).toBe("notes");
  });

  it("closing while closed is a no-op", () => {
    const focus = vi.fn();
    const c = createSheetController({ focus });
    expect(c.close()).toBeNull();
    expect(focus).not.toHaveBeenCalled();
  });
});

describe("focus return", () => {
  it("focuses the button that opened the sheet on close", () => {
    const trigger = fakeButton();
    const c = createSheetController();
    c.open("writing", trigger);
    expect(c.trigger).toBe(trigger);
    c.close();
    expect(trigger.focus).toHaveBeenCalledTimes(1);
  });

  it("does not steal focus from a newer trigger after closing", () => {
    const first = fakeButton();
    const second = fakeButton();
    const c = createSheetController();
    c.open("research", first);
    c.close();
    c.open("notes", second);
    c.close();
    expect(first.focus).toHaveBeenCalledTimes(1);
    expect(second.focus).toHaveBeenCalledTimes(1);
  });

  it("forgets the trigger once closed so a second close cannot refocus it", () => {
    const trigger = fakeButton();
    const c = createSheetController();
    c.open("history", trigger);
    c.close();
    c.close();
    expect(c.trigger).toBeNull();
    expect(trigger.focus).toHaveBeenCalledTimes(1);
  });
});

describe("backdrop click", () => {
  it("closes only on the dialog surface, not its panel or children", () => {
    const dialog = {} as Element;
    const panel = {} as Element;
    expect(isBackdropClick(dialog, dialog)).toBe(true);
    expect(isBackdropClick(panel, dialog)).toBe(false);
    expect(isBackdropClick(null, dialog)).toBe(false);
  });
});
