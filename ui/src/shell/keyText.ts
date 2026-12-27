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
  const anyMod = hasMod || hasCtrl || hasAlt || hasShift;

  let key: string | undefined;
  let code: string | undefined;
  if (Object.prototype.hasOwnProperty.call(NAMED_CODES, rest)) {
    code = NAMED_CODES[rest as keyof typeof NAMED_CODES];
  } else if (/^[0-9]$/.test(rest)) {
    code = `Digit${rest}`;
  } else if (/^[a-z]$/.test(rest)) {
    key = rest;
    // With modifiers a letter also matches by physical key (⌥⌘K may report ˚).
    if (anyMod) code = `Key${rest.toUpperCase()}`;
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
  if (isMac) {
    // Bare keys and ⌃ combos pin ⌃; plain ⌘ combos keep today's "either ⌃" rule.
    if (hasCtrl) combo.ctrl = true;
    else if (!hasMod) combo.ctrl = false;
  }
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

/** Canonical key text of some text (modifier order fixed); `null` when unreadable. */
export function normalizeKeyText(text: string): string | null {
  const combo = parseKeyText(text);
  return combo ? writeKeyText(combo) : null;
}

/** Is this key text one of the named physical keys or an F1–F12 key? */
export function isFunctionKeyText(text: string): boolean {
  const combo = parseKeyText(text);
  return !!combo?.code && /^F([1-9]|1[0-2])$/.test(combo.code);
}
