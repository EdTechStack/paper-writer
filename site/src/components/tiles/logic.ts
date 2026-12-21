/** Pure state helpers for the tile glass sheets: query parsing, open/close, focus return. */
export const SHEET_IDS = ["research", "notes", "writing", "history"] as const;

export type SheetId = (typeof SHEET_IDS)[number];

export function isSheetId(value: string | null | undefined): value is SheetId {
  return value != null && (SHEET_IDS as readonly string[]).includes(value);
}

/** `?sheet=research` (snapshot deep link) → the sheet to open, or null if absent/unknown. */
export function parseSheetQuery(search: string): SheetId | null {
  const value = new URLSearchParams(search).get("sheet");
  return isSheetId(value) ? value : null;
}

export type Focusable = { focus: () => void };

export type SheetControllerOptions = {
  focus?: (target: Focusable | null) => void;
  onChange?: (state: { active: SheetId | null; trigger: Focusable | null }) => void;
};

/**
 * One sheet open at a time. Remembers the button that opened it and returns focus
 * there on close, exactly once. Closing while closed is a no-op and does not move focus.
 */
export function createSheetController(options: SheetControllerOptions = {}) {
  const focus = options.focus ?? ((target: Focusable | null) => target?.focus());
  let active: SheetId | null = null;
  let trigger: Focusable | null = null;
  const notify = () => options.onChange?.({ active, trigger });

  return {
    get active() {
      return active;
    },
    get trigger() {
      return trigger;
    },
    /** Open a sheet. Ignored while another sheet is active (modal dialog). */
    open(id: SheetId, from: Focusable | null = null): boolean {
      if (active !== null) return false;
      active = id;
      trigger = from;
      notify();
      return true;
    },
    /** Close the active sheet and return focus to the button that opened it. */
    close(): SheetId | null {
      if (active === null) return null;
      const closed = active;
      const target = trigger;
      active = null;
      trigger = null;
      notify();
      focus(target);
      return closed;
    },
  };
}

/** Backdrop click closes only when the click landed on the dialog surface itself. */
export function isBackdropClick(target: EventTarget | null, dialog: Element): boolean {
  return target === dialog;
}
