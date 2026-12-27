import { redo } from "@codemirror/commands";
import type { KeyBinding } from "@codemirror/view";
import { isMac } from "./platform";

/**
 * CodeMirror's stock bindings, made fit for the app: on the Mac Mod-[ / Mod-]
 * (⌘[ / ⌘]) are Back/Forward everywhere (Issue 13), also inside the editor.
 * Off the Mac Ctrl+[ / Ctrl+] keep changing the indent; Ctrl+Alt is AltGr
 * (typing `[` on a German keyboard must not fold), Alt+←/→ is Back/Forward,
 * and redo answers to Ctrl+Shift+Z next to CodeMirror's own Ctrl+Y.
 */
export function editorKeys(stock: readonly KeyBinding[], mac = isMac): readonly KeyBinding[] {
  const backForward = (b: KeyBinding) => b.key === "Mod-[" || b.key === "Mod-]";
  if (mac) {
    if (!stock.some(backForward)) return stock;
    return stock.filter((b) => !backForward(b));
  }
  const taken = /^(Ctrl-Alt-|Mod-Alt-|Alt-Arrow(Left|Right)$)/;
  return [
    ...stock.filter((b) => !taken.test(b.key ?? "")),
    { key: "Ctrl-Shift-z", run: redo, preventDefault: true },
  ];
}
