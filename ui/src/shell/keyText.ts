/**
 * Key text (Issue 13 contract): `mod+shift+e`, stored in `settings.toml` and sent
 * to the Mac menu. Modifiers come in this order: `mod` (⌘ / Ctrl), `ctrl` (only ⌃
 * on the Mac), `alt`, `shift`. Then one key: a printed sign (`e`, `[`, `+`) or a
 * named physical key (`1`, `left`, `f12`, `space`, `numpadadd`).
 *
 * Letters and signs follow the printed sign; digits, arrows, F keys and other
 * named keys follow the physical key — the same rules `Combo` has today.
 */
import { isMac } from "~/lib/platform";
import type { Combo } from "./keyboardMap";

/** Named physical keys: name in key text → KeyboardEvent.code. */
export const NAMED_CODES = {
  space: "Space",
  enter: "Enter",
  tab: "Tab",
  backspace: "Backspace",
  delete: "Delete",
  escape: "Escape",
  left: "ArrowLeft",
  right: "ArrowRight",
  up: "ArrowUp",
  down: "ArrowDown",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  pagedown: "PageDown",
  insert: "Insert",
  f1: "F1",
  f2: "F2",
  f3: "F3",
  f4: "F4",
  f5: "F5",
  f6: "F6",
  f7: "F7",
  f8: "F8",
  f9: "F9",
  f10: "F10",
  f11: "F11",
  f12: "F12",
  numpadadd: "NumpadAdd",
  numpadsubtract: "NumpadSubtract",
  numpadmultiply: "NumpadMultiply",
  numpaddivide: "NumpadDivide",
  numpaddecimal: "NumpadDecimal",
  numpad0: "Numpad0",
  numpad1: "Numpad1",
  numpad2: "Numpad2",
  numpad3: "Numpad3",
  numpad4: "Numpad4",
  numpad5: "Numpad5",
  numpad6: "Numpad6",
  numpad7: "Numpad7",
  numpad8: "Numpad8",
  numpad9: "Numpad9",
} as const;

const CODE_NAMES: Record<string, string> = Object.fromEntries(
  Object.entries(NAMED_CODES).map(([name, code]) => [code, name]),
);

/** KeyboardEvent.key names of the named physical keys (when code is missing). */
const EVENT_KEY_CODES: Record<string, string> = {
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
  " ": "Space",
  ...Object.fromEntries(Array.from({ length: 12 }, (_, i) => [`F${i + 1}`, `F${i + 1}`])),
};

const MODIFIER_KEYS = new Set([
  "Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "Fn", "FnLock", "OS", "Hyper", "Super", "Symbol", "SymbolLock",
]);
const DEAD_KEYS = new Set(["Dead", "Unidentified", "Process", "Compose"]);

type Mod = "mod" | "ctrl" | "alt" | "shift";

/** Parse key text into a `Combo`; `null` when the text is not a key text on this system. */
export function parseKeyText(text: string): Combo | null {
  if (typeof text !== "string") return null;
  let rest = text.trim().toLowerCase();
  if (!rest) return null;
  const mods = new Set<Mod>();
  for (;;) {
    const m = /^(mod|ctrl|alt|shift)\+/.exec(rest);
    if (!m) break;
    const mod = m[1] as Mod;
    if (mods.has(mod)) return null;
    mods.add(mod);
    rest = rest.slice(m[0].length);
  }
  if (!rest) return null;
  // ⌃ is a Mac-only extra modifier; Ctrl elsewhere is `mod`.
  if (mods.has("ctrl") && !isMac) return null;

  const hasMod = mods.has("mod");
  const hasCtrl = mods.has("ctrl");
  const hasAlt = mods.has("alt");
  const hasShift = mods.has("shift");

  let key: string | undefined;
  let code: string | undefined;
  if (Object.prototype.hasOwnProperty.call(NAMED_CODES, rest)) {
    code = NAMED_CODES[rest as keyof typeof NAMED_CODES];
  } else if (/^[0-9]$/.test(rest)) {
    code = `Digit${rest}`;
  } else if (/^[a-z]$/.test(rest)) {
    key = rest;
    // A letter also has its physical key as fallback (⌥⌘K may report ˚, Cyrillic
    // layouts report another letter, and bare reader keys follow the key).
    code = `Key${rest.toUpperCase()}`;
  } else if (Array.from(rest).length === 1 && !/\s/.test(rest)) {
    key = rest;
  } else {
    return null;
  }

  const combo: Combo = {};
  if (key !== undefined) combo.key = key;
  if (code !== undefined) combo.code = code;
  if (hasShift) combo.shift = true;
  if (hasAlt) combo.alt = true;
  if (!hasMod) combo.bare = true;
  if (isMac) combo.ctrl = hasCtrl;
  return combo;
}

/** Write a `Combo` as key text; `null` when it has no key. */
export function writeKeyText(combo: Combo): string | null {
  let key: string | undefined;
  if (combo.code) {
    if (CODE_NAMES[combo.code]) key = CODE_NAMES[combo.code];
    else if (/^Digit[0-9]$/.test(combo.code)) key = combo.code.slice(5);
    else if (/^Key[A-Z]$/.test(combo.code)) key = combo.code.slice(3).toLowerCase();
    else if (combo.key) key = combo.key.toLowerCase();
  } else if (combo.key) {
    key = combo.key.length === 1 ? combo.key.toLowerCase() : combo.key;
  }
  if (!key) return null;

  const tokens: string[] = [];
  if (!combo.bare) tokens.push("mod");
  if (isMac && combo.ctrl) tokens.push("ctrl");
  if (combo.alt) tokens.push("alt");
  if (combo.shift) tokens.push("shift");
  tokens.push(key);
  return tokens.join("+");
}

/** Sign shortcuts ignore Shift/Alt (the layout needs them to type the sign). */
function signOf(combo: Combo): boolean {
  return combo.code === undefined && combo.key !== undefined && !/^[a-z]$/.test(combo.key);
}

/** Canonical key text of some text (modifier order fixed; signs without Shift/Alt); `null` when unreadable. */
export function normalizeKeyText(text: string): string | null {
  const combo = parseKeyText(text);
  if (!combo) return null;
  if (signOf(combo)) {
    const canonical = { ...combo };
    delete canonical.shift;
    delete canonical.alt;
    return writeKeyText(canonical);
  }
  if (
    combo.bare && !combo.alt && !combo.ctrl &&
    combo.key !== undefined && /^[a-z]$/.test(combo.key)
  ) {
    const canonical = { ...combo };
    delete canonical.shift;
    return writeKeyText(canonical);
  }
  return writeKeyText(combo);
}

export type KeyEventLike = Pick<KeyboardEvent, "key" | "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey"> & {
  getModifierState?: (key: string) => boolean;
  isComposing?: boolean;
};

let layoutKeys = new Map<string, { label: string; shifted: string }>();

/** What each key of the user's keyboard types (from `keyboard_layout()`), for `printedKey`. */
export function setLayoutKeys(keys: readonly { code: string; label: string; shifted: string }[]) {
  layoutKeys = new Map(keys.map((k) => [k.code, k]));
}

/**
 * `KeyboardEvent.key` with Shift applied. While ⌘ is held the Mac leaves Shift out: ⌘/ on a
 * German keyboard (⇧7) reports "7". The user's layout says what the key prints with Shift.
 */
export function printedKey(e: Pick<KeyboardEvent, "metaKey" | "shiftKey"> & { key?: string; code?: string }): string | undefined {
  if (!isMac || !e.metaKey || !e.shiftKey || !e.code) return e.key;
  const known = layoutKeys.get(e.code);
  return known && known.shifted && e.key === known.label ? known.shifted : e.key;
}

function printableAsciiSign(ch: string): boolean {
  return ch.length === 1 && /[!-/:-@[-`{-~]/.test(ch);
}

/**
 * Key text of a keydown event, the inverse of the matcher: `null` for a
 * modifier alone, a dead key, AltGr, or an unmappable character.
 * Letters and signs follow the printed sign; signs drop Shift/Alt (the layout
 * needs them to type the sign); digits and named keys follow the physical key.
 */
export function keyTextOf(e: KeyEventLike): string | null {
  if (!e || typeof e.key !== "string" || !e.key) return null;
  if (e.isComposing || MODIFIER_KEYS.has(e.key) || DEAD_KEYS.has(e.key)) return null;
  if (!isMac && ((e.ctrlKey && e.altKey) || e.metaKey || e.getModifierState?.("AltGraph"))) return null;

  const hasMod = isMac ? e.metaKey : e.ctrlKey;
  const hasCtrl = isMac && e.ctrlKey;
  const hasAlt = e.altKey;
  const hasShift = e.shiftKey;
  const tokens = (key: string, alt = hasAlt, shift = hasShift): string => {
    const mods: string[] = [];
    if (hasMod) mods.push("mod");
    if (hasCtrl) mods.push("ctrl");
    if (alt) mods.push("alt");
    if (shift) mods.push("shift");
    mods.push(key);
    return mods.join("+");
  };
  // Plain letters ignore Shift (G and g are the same bare key).
  const letter = (key: string): string => {
    const plain = !hasMod && !hasCtrl && !hasAlt;
    return tokens(key, hasAlt, plain ? false : hasShift);
  };

  const printed = printedKey(e) ?? e.key;

  // Named physical keys (arrows, F keys, Space, Enter, Numpad, …) and digits.
  const namedCode = CODE_NAMES[e.code] ? e.code : EVENT_KEY_CODES[e.key];
  if (namedCode) {
    const name = CODE_NAMES[namedCode];
    if (name) return tokens(name);
  }
  const digitCode = /^Digit([0-9])$/.exec(e.code)?.[0];
  if (digitCode) {
    const digit = digitCode.slice(5);
    // Digits stay physical; off the Mac Alt alone is not AltGr.
    if (!hasShift && (!hasAlt || !isMac)) return tokens(digit, hasAlt, false);
    if (/^[0-9]$/.test(printed)) return tokens(printed);
    if (printableAsciiSign(printed)) return tokens(printed, false, false);
    // ⌥ changed the sign on the Mac (⌥⌘1 reports ¡): the digit is the physical key.
    return tokens(digit);
  }

  if (/^[a-zA-Z]$/.test(printed)) return letter(printed.toLowerCase());
  if (/^[0-9]$/.test(printed)) return tokens(printed);
  if (printableAsciiSign(printed)) return tokens(printed, false, false);

  // Non-Latin letters and ⌥-changed letters use the letter of the physical key.
  const letterCode = /^Key([A-Z])$/.exec(e.code)?.[1];
  if (letterCode && Array.from(printed).length === 1) return letter(letterCode.toLowerCase());
  return null;
}

/** Is this key text one of the named physical keys or an F1–F12 key? */
export function isFunctionKeyText(text: string): boolean {
  const combo = parseKeyText(text);
  return !!combo?.code && /^F([1-9]|1[0-2])$/.test(combo.code);
}
