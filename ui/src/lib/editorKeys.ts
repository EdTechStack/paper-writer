import { redo } from "@codemirror/commands";
import type { KeyBinding } from "@codemirror/view";
import { COMMANDS, type CommandPlace } from "~/shell/keyboardMap";
import { isMac } from "./platform";

const KEY_NAME: Record<string, string> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
  Space: "space",
  Enter: "enter",
  Tab: "tab",
  Backspace: "backspace",
  Delete: "delete",
  Escape: "escape",
  Home: "home",
  End: "end",
  PageUp: "pageup",
  PageDown: "pagedown",
  Insert: "insert",
};

/** CodeMirror key spec (`Shift-Mod-g`, `Cmd-Alt-[`, …) → canonical key text. */
export function bindingText(spec: string, mac: boolean, shifted = false): string | null {
  let rest = spec;
  let mod = false;
  let ctrl = false;
  let alt = false;
  let shift = shifted;
  for (;;) {
    const m = /^(Mod|Cmd|Meta|Ctrl|Control|Alt|Shift)-/.exec(rest);
    if (!m) break;
    const name = m[1]!;
    if (name === "Mod" || name === "Cmd" || name === "Meta") mod = true;
    else if (name === "Ctrl" || name === "Control") {
      if (mac) ctrl = true;
      else mod = true;
    } else if (name === "Alt") alt = true;
    else if (name === "Shift") shift = true;
    rest = rest.slice(m[0].length);
  }
  if (!rest) return null;
  let key = rest;
  if (key.length === 1 && /[A-Z]/.test(key)) {
    shift = true;
    key = key.toLowerCase();
  }
  const name = KEY_NAME[key] ?? key.toLowerCase();
  const tokens: string[] = [];
  if (mod) tokens.push("mod");
  if (ctrl) tokens.push("ctrl");
  if (alt) tokens.push("alt");
  if (shift) tokens.push("shift");
  tokens.push(name);
  return tokens.join("+");
}

/** Standard keys of changeable commands that reach an editor (editor and everywhere). */
function changeableKeys(mac: boolean): Set<string> {
  const platform = mac ? "mac" : "windows";
  const reachesEditor = (place: CommandPlace) => place === "editor" || place === "everywhere";
  const out = new Set<string>();
  for (const cmd of COMMANDS) {
    if (cmd.locked || !reachesEditor(cmd.place)) continue;
    for (const text of cmd.defaults[platform] ?? []) out.add(text);
  }
  return out;
}

/**
 * CodeMirror's stock bindings, made fit for the app: on the Mac Mod-[ / Mod-]
 * (⌘[ / ⌘]) are Back/Forward everywhere (Issue 13), also inside the editor.
 * Bindings that collide with a changeable app command's standard keys are
 * removed here (from COMMANDS, not by hand), so after the user moves that
 * command the old key is dead instead of running the library's command.
 * Off the Mac Ctrl+[ / Ctrl+] keep changing the indent; Ctrl+Alt is AltGr
 * (typing `[` on a German keyboard must not fold), Alt+←/→ is Back/Forward,
 * and redo answers to Ctrl+Shift+Z next to CodeMirror's own Ctrl+Y.
 */
export function editorKeys(stock: readonly KeyBinding[], mac = isMac): readonly KeyBinding[] {
  const owned = changeableKeys(mac);
  const isOwned = (spec: string, shifted = false) => {
    const text = bindingText(spec, mac, shifted);
    return text !== null && owned.has(text);
  };
  const kept: KeyBinding[] = [];
  for (const b of stock) {
    const spec = mac ? (b.mac ?? b.key) : b.key;
    if (!spec) kept.push(b);
    else if (!mac && /^(Ctrl|Mod)-Alt-/.test(spec)) continue; // AltGr
    else if (isOwned(spec)) continue;
    else if (b.shift && isOwned(spec, true)) kept.push({ ...b, shift: undefined });
    else kept.push(b);
  }
  if (!mac) kept.push({ key: "Ctrl-Shift-z", run: redo, preventDefault: true });
  return kept;
}
