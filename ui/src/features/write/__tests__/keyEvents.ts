/**
 * Test helpers for the command-map tests: key text → realistic KeyboardEvent
 * (with keyCode so CodeMirror's stock keymap sees Shift-Mod-g like a browser).
 */
import { parseKeyText, NAMED_CODES } from "~/shell/keyText";
import { isMac } from "~/lib/platform";

const CODE_OF_KEY: Record<string, string> = {
  "[": "BracketLeft",
  "]": "BracketRight",
  "/": "Slash",
  ".": "Period",
  ";": "Semicolon",
  ",": "Comma",
  "-": "Minus",
  "=": "Equal",
  "+": "Equal",
  "\\": "Backslash",
  "`": "Backquote",
};

const KEYCODE_NAMED: Record<string, number> = {
  ArrowLeft: 37,
  ArrowUp: 38,
  ArrowRight: 39,
  ArrowDown: 40,
  Enter: 13,
  Escape: 27,
  Backspace: 8,
  Tab: 9,
  " ": 32,
  PageUp: 33,
  PageDown: 34,
  End: 35,
  Home: 36,
  Delete: 46,
};

const CODE_KEYCODE: Record<string, number> = {
  Period: 190,
  Comma: 188,
  Slash: 191,
  Semicolon: 186,
  BracketLeft: 219,
  BracketRight: 221,
  Backslash: 220,
  Minus: 189,
  Equal: 187,
  Backquote: 192,
  Quote: 222,
};

function keyCodeOf(code: string | undefined, key: string | undefined): number {
  if (code && /^Key[A-Z]$/.test(code)) return code.charCodeAt(3);
  if (code && /^Digit[0-9]$/.test(code)) return code.charCodeAt(5);
  if (code && /^F([1-9]|1[0-2])$/.test(code)) return 111 + Number(code.slice(1));
  if (code && KEYCODE_NAMED[code]) return KEYCODE_NAMED[code]!;
  if (code && CODE_KEYCODE[code]) return CODE_KEYCODE[code]!;
  if (key && KEYCODE_NAMED[key]) return KEYCODE_NAMED[key]!;
  if (key && key.length === 1) return key.toUpperCase().charCodeAt(0);
  return 0;
}

const EVENT_KEY: Record<string, string> = {
  left: "ArrowLeft",
  right: "ArrowRight",
  up: "ArrowUp",
  down: "ArrowDown",
  space: " ",
  enter: "Enter",
  tab: "Tab",
  backspace: "Backspace",
  delete: "Delete",
  escape: "Escape",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  pagedown: "PageDown",
  insert: "Insert",
};

/** KeyboardEventInit for key text (`mod+shift+g`, `alt+1`, `f12`, `g`). */
export function eventInitFor(text: string, overrides: KeyboardEventInit = {}): KeyboardEventInit {
  const combo = parseKeyText(text);
  if (!combo) throw new Error(`bad key text: ${text}`);
  const key =
    combo.key ??
    (combo.code && /^Key[A-Z]$/.test(combo.code)
      ? combo.code.slice(3).toLowerCase()
      : combo.code && /^Digit[0-9]$/.test(combo.code)
        ? combo.code.slice(5)
        : combo.code && /^F/.test(combo.code)
          ? combo.code
          : (() => {
              const name = Object.keys(NAMED_CODES).find((n) => NAMED_CODES[n as keyof typeof NAMED_CODES] === combo.code);
              return name ? (EVENT_KEY[name] ?? name) : "Unidentified";
            })());
  const shiftedKey = combo.shift && /^[a-z]$/.test(key) ? key.toUpperCase() : key;
  return {
    key: shiftedKey,
    code: combo.code ?? CODE_OF_KEY[key] ?? "",
    metaKey: isMac ? !combo.bare : false,
    ctrlKey: isMac ? !!combo.ctrl : !combo.bare,
    altKey: !!combo.alt,
    shiftKey: !!combo.shift,
    bubbles: true,
    cancelable: true,
    ...overrides,
  };
}

/** Dispatch a keydown on `target` and give it the keyCode CodeMirror reads. */
export function pressKey(target: EventTarget, text: string, overrides: KeyboardEventInit = {}): KeyboardEvent {
  const init = eventInitFor(text, overrides);
  const e = new KeyboardEvent("keydown", init);
  const keyCode = keyCodeOf(init.code ?? undefined, init.key ?? undefined);
  if (keyCode) Object.defineProperty(e, "keyCode", { value: keyCode, configurable: true });
  target.dispatchEvent(e);
  return e;
}
