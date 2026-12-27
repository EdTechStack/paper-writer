/**
 * CodeMirror keymap from the one command map: `editorKeys(place, handlers)`
 * returns an Extension that keeps a Compartment in sync with the shortcuts store.
 * A change reconfigures only that compartment, so the editor state and its undo
 * history stay alive.
 */
import { Compartment, type Extension } from "@codemirror/state";
import { EditorView, keymap, ViewPlugin, type KeyBinding } from "@codemirror/view";
import { COMMANDS, type CommandPlace } from "./keyboardMap";
import { parseKeyText } from "./keyText";
import { effectiveKeys, onShortcutChange, shortcutsPaused } from "./shortcuts";

export type EditorHandlers = Record<string, (view: EditorView) => boolean>;

const CM_CODE: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Backspace",
  Delete: "Delete",
  Escape: "Escape",
  ArrowLeft: "ArrowLeft",
  ArrowRight: "ArrowRight",
  ArrowUp: "ArrowUp",
  ArrowDown: "ArrowDown",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  Insert: "Insert",
  NumpadAdd: "NumpadAdd",
  NumpadSubtract: "NumpadSubtract",
  NumpadMultiply: "NumpadMultiply",
  NumpadDivide: "NumpadDivide",
  NumpadDecimal: "NumpadDecimal",
};

function cmKeyName(code: string): string {
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^Key[A-Z]$/.test(code)) return code.slice(3).toLowerCase();
  if (/^Numpad[0-9]$/.test(code)) return code;
  return CM_CODE[code] ?? code;
}

/** CodeMirror key spec of key text (`mod+shift+e` → `Mod-Shift-e`). */
export function editorKeySpec(text: string): string | null {
  const combo = parseKeyText(text);
  if (!combo) return null;
  const base = combo.key ?? (combo.code ? cmKeyName(combo.code) : undefined);
  if (!base) return null;
  const mods: string[] = [];
  if (!combo.bare) mods.push("Mod");
  if (combo.ctrl) mods.push("Ctrl");
  if (combo.alt) mods.push("Alt");
  if (combo.shift) mods.push("Shift");
  return [...mods, base].join("-");
}

/** The keymap entries for a place; pure snapshot of the current store. */
export function editorKeyBindings(place: CommandPlace, handlers: EditorHandlers): KeyBinding[] {
  const out: KeyBinding[] = [];
  for (const cmd of COMMANDS) {
    if (cmd.locked) continue;
    if (cmd.place !== place && cmd.place !== "everywhere") continue;
    const handler = handlers[cmd.id];
    if (!handler) continue;
    for (const text of effectiveKeys(cmd.id)) {
      const key = editorKeySpec(text);
      if (!key) continue;
      out.push({
        key,
        run: (view) => (shortcutsPaused() ? false : handler(view)),
      });
    }
  }
  return out;
}

/** A CodeMirror keymap in a compartment that follows the shortcuts store. */
export function editorKeys(place: CommandPlace, handlers: EditorHandlers): Extension {
  const compartment = new Compartment();
  const build = () => keymap.of(editorKeyBindings(place, handlers));
  const views = new Set<EditorView>();
  let off: (() => void) | undefined;
  const viewsPlugin = ViewPlugin.define((view) => {
    views.add(view);
    return {
      destroy() {
        views.delete(view);
        if (views.size === 0) {
          off?.();
          off = undefined;
        }
      },
    };
  });
  off = onShortcutChange(() => {
    const next = build();
    for (const view of views) view.dispatch({ effects: compartment.reconfigure(next) });
  });
  return [compartment.of(build()), viewsPlugin];
}
