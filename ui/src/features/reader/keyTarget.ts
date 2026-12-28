/**
 * Where reader keys must not act: text fields, popover fields and menus.
 * Plain letters type there instead of running a reader command.
 */
import { isTextTarget } from "~/shell/keyboardMap";

/** True when focus is in a text field, a popover field or a menu. */
export function blockedTarget(target: EventTarget | null | undefined): boolean {
  if (isTextTarget(target)) return true;
  const el = target as Element | null | undefined;
  return !!el?.closest?.('[role="menu"], [role="listbox"], [role="dialog"], [contenteditable="true"]');
}

/** True for a key press without ⌘/Ctrl/Alt (Shift alone still types). */
export function plainEvent(e: KeyboardEvent): boolean {
  return !e.metaKey && !e.ctrlKey && !e.altKey;
}
