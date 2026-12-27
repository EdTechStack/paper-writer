/**
 * Next / previous change in every History compare (Writing, Notes, Papers):
 * the keys come from the command map (`history.next-change` / `history.previous-change`)
 * and the pill labels follow the store, so a changed or removed key updates all three.
 */
import { onCleanup, onMount } from "solid-js";
import { isTextTarget } from "~/shell/keyboardMap";
import { matchCommand, withShortcut } from "~/shell/shortcuts";

/** "Next change (J)" while the command has a key, else "Next change". */
export function changeTitle(label: string, delta: 1 | -1): string {
  return withShortcut(label, delta > 0 ? "history.next-change" : "history.previous-change");
}

function inMenu(target: EventTarget | null): boolean {
  const el = target as Element | null;
  return !!el?.closest?.('[role="menu"], [role="listbox"], [role="dialog"]');
}

/** Step through changes while the compare view is mounted. */
export function useChangeKeys(go: (delta: 1 | -1) => void): void {
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isTextTarget(e.target) || inMenu(e.target)) return;
      if (document.querySelector("[data-overlay-layer] [role=dialog]")) return;
      const id = matchCommand(e, "history");
      if (id === "history.next-change") go(1);
      else if (id === "history.previous-change") go(-1);
      else return;
      e.preventDefault();
    };
    document.addEventListener("keydown", onKey);
    onCleanup(() => document.removeEventListener("keydown", onKey));
  });
}
