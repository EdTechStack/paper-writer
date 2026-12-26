import { redo } from "@codemirror/commands";
import type { KeyBinding } from "@codemirror/view";
import { isMac } from "./platform";

/**
 * CodeMirror's stock bindings, made fit for the app off the Mac: Ctrl+Alt is AltGr
 * (typing `[` on a German keyboard must not fold), Alt+←/→ is Back/Forward, and
 * redo answers to Ctrl+Shift+Z next to CodeMirror's own Ctrl+Y.
 */
export function editorKeys(stock: readonly KeyBinding[], mac = isMac): readonly KeyBinding[] {
  if (mac) return stock;
  const taken = /^(Ctrl-Alt-|Mod-Alt-|Alt-Arrow(Left|Right)$)/;
  return [...stock.filter((b) => !taken.test(b.key ?? "")), { key: "Ctrl-Shift-z", run: redo, preventDefault: true }];
}
