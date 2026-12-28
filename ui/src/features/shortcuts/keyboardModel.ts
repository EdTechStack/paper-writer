/**
 * The picture of the user's keyboard (Issue 13 §3): model from `keyboard_layout()`,
 * printed-sign placement of key texts, and the modifier layers. Pure, no DOM.
 */
import type { KeyboardLayout, LayoutKey } from "~/ipc/client";
import { isMac, platform } from "~/lib/platform";
import { comboLabel, type Command } from "~/shell/keyboardMap";
import { parseKeyText } from "~/shell/keyText";
import { currentKeyTexts, setOptionCharLookup } from "./model";
import { KEY_SYMBOLS, MOD_SYMBOLS } from "./symbols";

export type ModToken = "mod" | "ctrl" | "alt" | "shift";
export type Mods = Record<ModToken, boolean>;

export const NO_MODS: Mods = { mod: false, ctrl: false, alt: false, shift: false };
export const MOD_TOKENS: readonly ModToken[] = ["mod", "ctrl", "alt", "shift"];

export function makeMods(partial: Partial<Mods> = {}): Mods {
  return { mod: !!partial.mod, ctrl: !!partial.ctrl, alt: !!partial.alt, shift: !!partial.shift };
}
export function addMods(a: Mods, b: Mods): Mods {
  return { mod: a.mod || b.mod, ctrl: a.ctrl || b.ctrl, alt: a.alt || b.alt, shift: a.shift || b.shift };
}
export function modsEqual(a: Mods, b: Mods): boolean {
  return a.mod === b.mod && a.ctrl === b.ctrl && a.alt === b.alt && a.shift === b.shift;
}
export function modsKey(m: Mods): string {
  return MOD_TOKENS.filter((t) => m[t]).join("+");
}
export function modsFromKey(key: string): Mods {
  const set = new Set(key.split("+").filter(Boolean));
  return makeMods({ mod: set.has("mod"), ctrl: set.has("ctrl"), alt: set.has("alt"), shift: set.has("shift") });
}
export function toggleMod(m: Mods, token: ModToken): Mods {
  return { ...m, [token]: !m[token] };
}
export function isEmptyMods(m: Mods): boolean {
  return !m.mod && !m.ctrl && !m.alt && !m.shift;
}

/** "⌘", "⇧⌘" on the Mac; "Ctrl", "Ctrl+Shift" elsewhere. */
export function modsSymbols(m: Mods): string {
  if (isMac) return `${m.ctrl ? MOD_SYMBOLS.ctrl : ""}${m.alt ? MOD_SYMBOLS.alt : ""}${m.shift ? MOD_SYMBOLS.shift : ""}${m.mod ? MOD_SYMBOLS.mod : ""}`;
  const out: string[] = [];
  if (m.mod) out.push("Ctrl");
  if (m.alt) out.push("Alt");
  if (m.shift) out.push("Shift");
  return out.join("+");
}

/** "Showing ⌘ + key" / "Showing Ctrl + key" / "Showing single keys". */
export function layerText(m: Mods): string {
  if (isEmptyMods(m)) return "single keys";
  if (isMac) return `${modsSymbols(m)} + key`;
  return `${modsSymbols(m)} + key`;
}

export function modsSpoken(m: Mods): string {
  const out: string[] = [];
  if (m.ctrl) out.push("Control");
  if (m.alt) out.push(isMac ? "Option" : "Alt");
  if (m.shift) out.push("Shift");
  if (m.mod) out.push(isMac ? "Command" : "Ctrl");
  return out.join(" ");
}

// ── Layout families and their hidden Option / AltGr signs ───────────────────
const US_KEYS: Array<[string, string, string]> = [
  ["Backquote", "`", "~"], ["Digit1", "1", "!"], ["Digit2", "2", "@"], ["Digit3", "3", "#"],
  ["Digit4", "4", "$"], ["Digit5", "5", "%"], ["Digit6", "6", "^"], ["Digit7", "7", "&"],
  ["Digit8", "8", "*"], ["Digit9", "9", "("], ["Digit0", "0", ")"], ["Minus", "-", "_"],
  ["Equal", "=", "+"], ["KeyQ", "q", "Q"], ["KeyW", "w", "W"], ["KeyE", "e", "E"],
  ["KeyR", "r", "R"], ["KeyT", "t", "T"], ["KeyY", "y", "Y"], ["KeyU", "u", "U"],
  ["KeyI", "i", "I"], ["KeyO", "o", "O"], ["KeyP", "p", "P"], ["BracketLeft", "[", "{"],
  ["BracketRight", "]", "}"], ["Backslash", "\\", "|"], ["KeyA", "a", "A"], ["KeyS", "s", "S"],
  ["KeyD", "d", "D"], ["KeyF", "f", "F"], ["KeyG", "g", "G"], ["KeyH", "h", "H"],
  ["KeyJ", "j", "J"], ["KeyK", "k", "K"], ["KeyL", "l", "L"], ["Semicolon", ";", ":"],
  ["Quote", "'", "\""], ["KeyZ", "z", "Z"], ["KeyX", "x", "X"], ["KeyC", "c", "C"],
  ["KeyV", "v", "V"], ["KeyB", "b", "B"], ["KeyN", "n", "N"], ["KeyM", "m", "M"],
  ["Comma", ",", "<"], ["Period", ".", ">"], ["Slash", "/", "?"], ["Space", " ", " "],
];

/** US ANSI labels, used when `keyboard_layout()` cannot be reached. */
export const FALLBACK_LAYOUT: KeyboardLayout = {
  source: "fallback",
  shape: "ansi",
  keys: US_KEYS.map(([code, label, shifted]) => ({ code, label, shifted })),
};

export type LayoutFamily = "us" | "de" | "fr";

type AltEntry = { alt?: string; altShift?: string };
type AltTable = Record<string, AltEntry>;

const MAC_ALT: Record<LayoutFamily, AltTable> = {
  us: {
    KeyK: { alt: "˚" },
    KeyS: { alt: "ß" },
    KeyP: { alt: "π" },
  },
  de: {
    Digit1: { alt: "¡" },
    Digit2: { alt: "“" },
    Digit3: { alt: "”" },
    Digit4: { alt: "¢" },
    Digit5: { alt: "[" },
    Digit6: { alt: "]" },
    Digit7: { alt: "|", altShift: "\\" },
    Digit8: { alt: "{" },
    Digit9: { alt: "}" },
    Digit0: { alt: "≠" },
    KeyE: { alt: "€" },
    KeyL: { alt: "@" },
  },
  fr: {
    Digit2: { alt: "~" },
    Digit3: { alt: "#" },
    Digit4: { alt: "{" },
    Digit5: { alt: "[" },
    Digit6: { alt: "|" },
    Digit7: { alt: "`" },
    Digit8: { alt: "\\" },
    Digit9: { alt: "^" },
    Digit0: { alt: "@" },
    Minus: { alt: "]" },
    Equal: { alt: "}" },
    KeyL: { alt: "|" },
  },
};

const PC_ALT: Record<LayoutFamily, AltTable> = {
  us: {},
  de: {
    Digit7: { alt: "{" },
    Digit8: { alt: "[" },
    Digit9: { alt: "]" },
    Digit0: { alt: "}" },
    Minus: { alt: "\\" },
    KeyQ: { alt: "@" },
    KeyE: { alt: "€" },
    BracketRight: { alt: "~" },
    IntlBackslash: { alt: "|" },
  },
  fr: {
    Digit2: { alt: "~" },
    Digit3: { alt: "#" },
    Digit4: { alt: "{" },
    Digit5: { alt: "[" },
    Digit6: { alt: "|" },
    Digit7: { alt: "`" },
    Digit8: { alt: "\\" },
    Digit9: { alt: "^" },
    Digit0: { alt: "@" },
    Minus: { alt: "]" },
    Equal: { alt: "}" },
  },
};

export function altTableFor(family: LayoutFamily, mac: boolean = isMac): AltTable {
  return mac ? MAC_ALT[family] : PC_ALT[family];
}

export function layoutFamily(layout: Pick<KeyboardLayout, "keys">): LayoutFamily {
  const label = (code: string) => layout.keys.find((k) => k.code === code)?.label.toLowerCase() ?? "";
  if (label("KeyQ") === "a" && label("KeyA") === "q") return "fr";
  if (label("KeyZ") === "y" && label("KeyY") === "z") return "de";
  return "us";
}

// ── Key models ──────────────────────────────────────────────────────────────
export type KeyKind = "layout" | "special" | "modifier";
export type Half = "top" | "bottom" | null;

export type KeyModel = {
  id: string;
  kind: KeyKind;
  code?: string;
  layoutKey?: LayoutKey;
  /** Row 0 = function row, 1..4 = main rows, 5 = modifier row. */
  row: number;
  /** Start in keyboard units and width in units (1u … 2.25u). */
  s: number;
  units: number;
  half?: Half;
  /** ISO Enter: tall key over rows 2 and 3. */
  tall?: boolean;
  /** Printed (main) label, already capitalised; empty for Space. */
  label: string;
  /** Modifier token of this key, for clicking/holding layers. */
  token?: ModToken;
  /** Physical KeyboardEvent.code of a modifier key (left vs right lighting). */
  modifierCode?: string;
  /** Always filled gray (system keys: Win/Super, AltGr). */
  system?: boolean;
  /** Small fixed name under the label (System, @ { [ ]). */
  name?: string;
  /** Accessible key name, e.g. Escape, Left arrow, Space. */
  spoken: string;
  /** cap label if no command lights it (glyphs like ⌫, ↩, ⇥). */
  glyph?: string;
};

export type KeyboardModel = {
  family: LayoutFamily;
  shape: KeyboardLayout["shape"];
  keys: KeyModel[];
  byId: Map<string, KeyModel>;
  layout: KeyboardLayout;
};

export function capitalise(label: string): string {
  if (!label) return "";
  if (label === "ß") return "ß";
  return label.toUpperCase();
}

export function keyDisplayLabel(layoutKey: LayoutKey): string {
  const primary = layoutKey.label === " " ? "" : layoutKey.label || layoutKey.shifted;
  return capitalise(primary);
}

export function buildKeyboard(layout: KeyboardLayout): KeyboardModel {
  const family = layoutFamily(layout);
  const shape = layout.shape;
  const ansi = shape === "ansi";
  const keys: KeyModel[] = [];
  const add = (key: KeyModel) => keys.push(key);

  const layoutKeys = layout.keys;
  const spaceIndex = layoutKeys.length - 1;
  const numberStart = 0;
  const numberEnd = 13;
  const topStart = 13;
  const topEnd = ansi ? 26 : 25;
  const homeStart = topEnd;
  const homeEnd = ansi ? 37 : 37;
  const bottomStart = homeEnd;
  const bottomEnd = spaceIndex;
  const bottomStartS = ansi ? 2.25 : 1.25;

  for (let i = 0; i < layoutKeys.length; i++) {
    const lk = layoutKeys[i]!;
    const label = keyDisplayLabel(lk);
    const isSpace = i === spaceIndex || lk.code === "Space";
    if (isSpace) {
      add({
        id: `code:${lk.code}`,
        kind: "layout",
        code: lk.code,
        layoutKey: lk,
        row: 5,
        s: isMac ? 4.25 : 3.75,
        units: isMac ? 5 : 4,
        half: null,
        label: "",
        spoken: "Space",
      });
      continue;
    }
    if (i >= numberStart && i < numberEnd) {
      add({ id: `code:${lk.code}`, kind: "layout", code: lk.code, layoutKey: lk, row: 1, s: i, units: 1, label, spoken: label });
    } else if (i >= topStart && i < topEnd) {
      const s = 1.5 + (i - topStart);
      add({ id: `code:${lk.code}`, kind: "layout", code: lk.code, layoutKey: lk, row: 2, s, units: 1, label, spoken: label });
    } else if (i >= homeStart && i < homeEnd) {
      const s = 1.75 + (i - homeStart);
      add({ id: `code:${lk.code}`, kind: "layout", code: lk.code, layoutKey: lk, row: 3, s, units: 1, label, spoken: label });
    } else if (i >= bottomStart && i < bottomEnd) {
      const s = bottomStartS + (i - bottomStart);
      add({ id: `code:${lk.code}`, kind: "layout", code: lk.code, layoutKey: lk, row: 4, s, units: 1, label, spoken: label });
    }
  }

  // Function row.
  add({ id: "fixed:esc", kind: "special", row: 0, s: 0, units: 1.5, label: isMac ? "esc" : "Esc", spoken: "Escape" });
  for (let n = 1; n <= 12; n++) {
    add({ id: `fixed:F${n}`, kind: "special", row: 0, s: 1.5 + (n - 1), units: 1, label: `F${n}`, spoken: `F${n}` });
  }
  if (isMac) {
    add({ id: "fixed:power", kind: "special", row: 0, s: 13.5, units: 1, label: "", spoken: "Power" });
  } else {
    add({ id: "fixed:del", kind: "special", row: 0, s: 13.5, units: 1, label: "Del", spoken: "Delete forward" });
  }

  // Backspace.
  add({ id: "fixed:bksp", kind: "special", row: 1, s: 13, units: 1.5, label: KEY_SYMBOLS.bksp, glyph: KEY_SYMBOLS.bksp, spoken: "Backspace" });

  // Tab and Return.
  add({ id: "fixed:tab", kind: "special", row: 2, s: 0, units: 1.5, label: isMac ? KEY_SYMBOLS.tab : "Tab", glyph: isMac ? KEY_SYMBOLS.tab : undefined, spoken: "Tab" });
  const enterLabel = isMac ? KEY_SYMBOLS.enter : "↵";
  if (ansi) {
    add({ id: "fixed:return", kind: "special", row: 3, s: 12.75, units: 1.75, label: enterLabel, glyph: enterLabel, spoken: "Return" });
  } else {
    add({ id: "fixed:return", kind: "special", row: 2, s: 13.5, units: 1, tall: true, label: enterLabel, glyph: enterLabel, spoken: "Return" });
  }

  // Caps and Shift keys.
  add({ id: "fixed:caps", kind: "special", row: 3, s: 0, units: 1.75, label: isMac ? KEY_SYMBOLS.caps : "Caps", glyph: isMac ? KEY_SYMBOLS.caps : undefined, spoken: "Caps Lock" });
  const shiftLabel = isMac ? MOD_SYMBOLS.shift : "Shift";
  add({ id: "fixed:lshift", kind: "modifier", token: "shift", modifierCode: "ShiftLeft", row: 4, s: 0, units: ansi ? 2.25 : 1.25, label: shiftLabel, glyph: isMac ? MOD_SYMBOLS.shift : undefined, spoken: "Shift" });
  add({ id: "fixed:rshift", kind: "modifier", token: "shift", modifierCode: "ShiftRight", row: 4, s: 12.25, units: 2.25, label: shiftLabel, glyph: isMac ? MOD_SYMBOLS.shift : undefined, spoken: "Shift" });

  if (isMac) {
    add({ id: "fixed:fn", kind: "special", row: 5, s: 0, units: 1, label: "fn", spoken: "Function" });
    add({ id: "fixed:lctrl", kind: "modifier", token: "ctrl", modifierCode: "ControlLeft", row: 5, s: 1, units: 1, label: MOD_SYMBOLS.ctrl, glyph: MOD_SYMBOLS.ctrl, spoken: "Control" });
    add({ id: "fixed:lalt", kind: "modifier", token: "alt", modifierCode: "AltLeft", row: 5, s: 2, units: 1, label: MOD_SYMBOLS.alt, glyph: MOD_SYMBOLS.alt, spoken: "Option" });
    add({ id: "fixed:lcmd", kind: "modifier", token: "mod", modifierCode: "MetaLeft", row: 5, s: 3, units: 1.25, label: MOD_SYMBOLS.mod, glyph: MOD_SYMBOLS.mod, spoken: "Command" });
    add({ id: "fixed:rcmd", kind: "modifier", token: "mod", modifierCode: "MetaRight", row: 5, s: 9.25, units: 1.25, label: MOD_SYMBOLS.mod, glyph: MOD_SYMBOLS.mod, spoken: "Command" });
    add({ id: "fixed:ralt", kind: "modifier", token: "alt", modifierCode: "AltRight", row: 5, s: 10.5, units: 1, label: MOD_SYMBOLS.alt, glyph: MOD_SYMBOLS.alt, spoken: "Option" });
  } else {
    add({ id: "fixed:lctrl", kind: "modifier", token: "mod", modifierCode: "ControlLeft", row: 5, s: 0, units: 1.25, label: "Ctrl", spoken: "Control" });
    add({ id: "fixed:win", kind: "special", row: 5, s: 1.25, units: 1.25, label: platform === "linux" ? "Super" : "Win", system: true, name: "System", spoken: platform === "linux" ? "Super" : "Windows" });
    add({ id: "fixed:lalt", kind: "modifier", token: "alt", modifierCode: "AltLeft", row: 5, s: 2.5, units: 1.25, label: "Alt", spoken: "Alt" });
    add({ id: "fixed:altgr", kind: "special", row: 5, s: 7.75, units: 1.25, label: "AltGr", system: true, name: "@ { [ ]", spoken: "AltGr" });
    add({ id: "fixed:menu", kind: "special", row: 5, s: 9, units: 1.25, label: "≡", glyph: "≡", spoken: "Menu" });
    add({ id: "fixed:rctrl", kind: "modifier", token: "mod", modifierCode: "ControlRight", row: 5, s: 10.25, units: 1.25, label: "Ctrl", spoken: "Control" });
  }

  // Arrow keys: left/right on the lower half, up/down in one column.
  add({ id: "fixed:left", kind: "special", row: 5, s: 11.5, units: 1, half: "bottom", label: "←", glyph: "←", spoken: "Left arrow" });
  add({ id: "fixed:up", kind: "special", row: 5, s: 12.5, units: 1, half: "top", label: "↑", glyph: "↑", spoken: "Up arrow" });
  add({ id: "fixed:down", kind: "special", row: 5, s: 12.5, units: 1, half: "bottom", label: "↓", glyph: "↓", spoken: "Down arrow" });
  add({ id: "fixed:right", kind: "special", row: 5, s: 13.5, units: 1, half: "bottom", label: "→", glyph: "→", spoken: "Right arrow" });

  keys.sort((a, b) => a.row - b.row || a.s - b.s);
  return { family, shape, keys, byId: new Map(keys.map((k) => [k.id, k])), layout };
}

export function keyById(kb: KeyboardModel, id: string): KeyModel | undefined {
  return kb.byId.get(id);
}

// ── Geometry: one function for the drawing and its tests ────────────────────
export type KeyMetrics = {
  width: number;
  keyHeight: number;
  fHeight: number;
  gap: number;
  halfGap: number;
};

export type KeyRect = { left: number; top: number; width: number; height: number };
export type KeySegment = KeyRect & { row: number };
export type KeyBox = KeyRect & {
  shape: "rect" | "isoEnter";
  segments: KeySegment[];
  /** Units step (1u + gap), used by the ISO Enter notch. */
  step: number;
  /** x offset of the lower ISO Enter part (0.25u). */
  bottomOffset: number;
};

export const KEY_METRICS_WIDE: KeyMetrics = { width: 976, keyHeight: 48, fHeight: 28, gap: 6, halfGap: 3 };
export const KEY_METRICS_NARROW: KeyMetrics = { width: 932, keyHeight: 40, fHeight: 24, gap: 6, halfGap: 3 };

export function keyGeometry(kb: KeyboardModel, metrics: KeyMetrics): Map<string, KeyBox> {
  const { width, keyHeight, fHeight, gap, halfGap } = metrics;
  const stepU = (width + gap) / 14.5;
  const rowTop = (row: number) => (row === 0 ? 0 : fHeight + gap + (row - 1) * (keyHeight + gap));
  const out = new Map<string, KeyBox>();
  for (const key of kb.keys) {
    const left = stepU * key.s;
    const w = stepU * key.units - gap;
    if (key.tall) {
      const top = rowTop(key.row);
      const h = keyHeight * 2 + gap;
      const bottomOffset = stepU * 0.25;
      const segments: KeySegment[] = [
        { row: key.row, left, top, width: w, height: keyHeight },
        { row: key.row + 1, left: left + bottomOffset, top: rowTop(key.row + 1), width: w - bottomOffset, height: keyHeight },
      ];
      out.set(key.id, { left, top, width: w, height: h, shape: "isoEnter", segments, step: stepU, bottomOffset });
    } else if (key.half) {
      const h = (keyHeight - halfGap) / 2;
      const top = key.half === "top" ? rowTop(key.row) : rowTop(key.row) + (keyHeight + halfGap) / 2;
      const segments: KeySegment[] = [{ row: key.row, left, top, width: w, height: h }];
      out.set(key.id, { left, top, width: w, height: h, shape: "rect", segments, step: stepU, bottomOffset: 0 });
    } else {
      const h = key.row === 0 ? fHeight : keyHeight;
      const top = rowTop(key.row);
      const segments: KeySegment[] = [{ row: key.row, left, top, width: w, height: h }];
      out.set(key.id, { left, top, width: w, height: h, shape: "rect", segments, step: stepU, bottomOffset: 0 });
    }
  }
  return out;
}

/** SVG path of the ISO Enter key (top 1u, lower part 0.75u at the right). */
export function isoEnterPath(width: number, height: number, keyHeight: number, bottomOffset: number): string {
  const r = Math.min(6, width / 2, keyHeight / 2, height / 2);
  const ox = Math.min(Math.max(bottomOffset, r + 1), width - r - 1);
  const b = keyHeight;
  return [
    `M${r} 0`,
    `H${width - r}`,
    `Q${width} 0 ${width} ${r}`,
    `V${height - r}`,
    `Q${width} ${height} ${width - r} ${height}`,
    `H${ox + r}`,
    `Q${ox} ${height} ${ox} ${height - r}`,
    `V${b + r}`,
    `Q${ox} ${b} ${ox - r} ${b}`,
    `H${r}`,
    `Q0 ${b} 0 ${b - r}`,
    `V${r}`,
    `Q0 0 ${r} 0`,
    "Z",
  ].join(" ");
}

// ── Placement ───────────────────────────────────────────────────────────────
function comboMods(combo: NonNullable<ReturnType<typeof parseKeyText>>): Mods {
  return makeMods({
    mod: !combo.bare,
    ctrl: isMac && !!combo.ctrl,
    alt: !!combo.alt,
    shift: !!combo.shift,
  });
}

export type Placement = {
  keyId: string;
  mods: Mods;
  /** Printed sign or named key used, for tests and reasons. */
  sign?: string;
};

function findLayoutKey(kb: KeyboardModel, predicate: (lk: LayoutKey) => boolean): LayoutKey | undefined {
  return kb.layout.keys.find(predicate);
}

const NAMED_TO_KEY_ID: Record<string, string> = {
  ArrowLeft: "fixed:left",
  ArrowRight: "fixed:right",
  ArrowUp: "fixed:up",
  ArrowDown: "fixed:down",
  Enter: "fixed:return",
  Tab: "fixed:tab",
  Backspace: "fixed:bksp",
  Escape: "fixed:esc",
  F1: "fixed:F1",
  F2: "fixed:F2",
  F3: "fixed:F3",
  F4: "fixed:F4",
  F5: "fixed:F5",
  F6: "fixed:F6",
  F7: "fixed:F7",
  F8: "fixed:F8",
  F9: "fixed:F9",
  F10: "fixed:F10",
  F11: "fixed:F11",
  F12: "fixed:F12",
};

function namedKeyId(kb: KeyboardModel, code: string): string | null {
  if (code === "Space") return kb.byId.has("code:Space") ? "code:Space" : null;
  if (code === "Delete") return kb.byId.has("fixed:del") ? "fixed:del" : null;
  return NAMED_TO_KEY_ID[code] ?? null;
}

function altExtra(kb: KeyboardModel, code: string, sign: string): { token: "alt" | "altgr"; shift: boolean } | null {
  const entry = altTableFor(kb.family)[code];
  if (!entry) return null;
  if (entry.alt === sign) return { token: isMac ? "alt" : "altgr", shift: false };
  if (entry.altShift === sign) return { token: isMac ? "alt" : "altgr", shift: true };
  return null;
}

function altMods(token: "alt" | "altgr", shift: boolean): Mods {
  if (token === "altgr") return makeMods({ mod: true, alt: true, shift });
  return makeMods({ alt: true, shift });
}

/** Find a key text on this keyboard: physical key and the modifiers needed on this layout. */
export function resolveKeyText(text: string, kb: KeyboardModel): Placement | null {
  const combo = parseKeyText(text);
  if (!combo) return null;
  const mods = comboMods(combo);

  if (combo.key && /^[a-z]$/.test(combo.key)) {
    const letter = combo.key;
    let found: LayoutKey | undefined;
    let baseShift = false;
    found = findLayoutKey(kb, (lk) => lk.label.toLowerCase() === letter);
    if (!found) {
      found = findLayoutKey(kb, (lk) => lk.shifted.toLowerCase() === letter);
      if (found) baseShift = true;
    }
    if (!found) return null;
    return {
      keyId: `code:${found.code}`,
      mods: addMods(mods, makeMods({ shift: baseShift })),
      sign: letter,
    };
  }

  if (combo.key !== undefined) {
    const sign = combo.key;
    // Printed sign without Shift.
    let lk = findLayoutKey(kb, (k) => k.label === sign);
    if (lk) return { keyId: `code:${lk.code}`, mods, sign };
    // Printed sign with Shift.
    lk = findLayoutKey(kb, (k) => k.shifted === sign);
    if (lk) return { keyId: `code:${lk.code}`, mods: addMods(mods, makeMods({ shift: true })), sign };
    // Option (Mac) / AltGr (PC) layer sign, on a layout that hides it there.
    for (const key of kb.layout.keys) {
      const extra = altExtra(kb, key.code, sign);
      if (extra) return { keyId: `code:${key.code}`, mods: addMods(mods, altMods(extra.token, extra.shift)), sign };
    }
    return null;
  }

  if (combo.code) {
    if (/^Digit[0-9]$/.test(combo.code) || combo.code === "Space") {
      const keyId = `code:${combo.code}`;
      if (!kb.byId.has(keyId)) return null;
      return { keyId, mods, sign: combo.code };
    }
    const keyId = namedKeyId(kb, combo.code);
    if (!keyId) return null;
    return { keyId, mods: mods, sign: combo.code };
  }

  return null;
}

export function placementReason(text: string, _kb: KeyboardModel): string {
  void _kb;
  const combo = parseKeyText(text);
  if (!combo) return "Unreadable key text";
  if (combo.key !== undefined) return `This keyboard doesn’t print “${combo.key}”`;
  if (combo.code) {
    if (combo.code.startsWith("Numpad")) return "This picture has no number block";
    return `This picture has no ${combo.code.replace(/^Key|^Digit/, "")} key`;
  }
  return "Not on this keyboard";
}

export function optionCharForTextImpl(
  text: string,
  layout?: { keys: Array<{ code: string; label: string; shifted: string }>; shape: string },
): string | undefined {
  if (!layout) return undefined;
  const combo = parseKeyText(text);
  if (!combo) return undefined;
  const family = layoutFamily(layout);
  const table = altTableFor(family);
  if (combo.key && /^[a-z]$/.test(combo.key)) {
    const lk = layout.keys.find((k) => k.label.toLowerCase() === combo.key || k.shifted.toLowerCase() === combo.key);
    if (lk) return table[lk.code]?.alt;
    return undefined;
  }
  if (combo.code?.startsWith("Digit")) {
    return table[combo.code]?.alt;
  }
  return undefined;
}
setOptionCharLookup(optionCharForTextImpl);

// ── Key text for a key in a layer (popovers, choosing a command) ────────────
function tokensText(mods: Mods, keyName: string, alt = mods.alt, shift = mods.shift): string {
  const tokens: string[] = [];
  if (mods.mod) tokens.push("mod");
  if (isMac && mods.ctrl) tokens.push("ctrl");
  if (alt) tokens.push("alt");
  if (shift) tokens.push("shift");
  tokens.push(keyName);
  return tokens.join("+");
}

const PRINTABLE_ASCII_SIGN = /^[!-/:-@[-`{-~]$/;

function producedChar(key: KeyModel, kb: KeyboardModel, mods: Mods): string {
  const lk = key.layoutKey;
  if (!lk) return "";
  let ch = mods.shift ? lk.shifted : lk.label;
  const entry = altTableFor(kb.family)[lk.code];
  if (mods.alt && entry) {
    if (mods.shift && entry.altShift) ch = entry.altShift;
    else if (entry.alt) ch = entry.alt;
  }
  return ch;
}

/** Key text `keyTextOf` would give for pressing this key with these modifiers, or null. */
export function keyTextForLayerKey(key: KeyModel, mods: Mods, kb: KeyboardModel): string | null {
  if (!isMac && mods.mod && mods.alt) return null; // Ctrl+Alt is AltGr, never recorded
  if (key.kind === "special" || key.kind === "modifier") {
    if (key.id.startsWith("fixed:F")) return tokensText({ ...mods, alt: false, shift: mods.shift }, key.id.slice("fixed:".length).toLowerCase());
    if (key.id === "fixed:esc") return tokensText({ ...mods, alt: false, shift: mods.shift }, "escape");
    if (key.id === "fixed:tab") return tokensText({ ...mods, alt: false, shift: mods.shift }, "tab");
    if (key.id === "fixed:return") return tokensText(mods, "enter");
    if (key.id === "fixed:bksp") return tokensText(mods, "backspace");
    if (key.id === "fixed:del") return tokensText(mods, "delete");
    if (key.id === "fixed:left") return tokensText(mods, "left");
    if (key.id === "fixed:right") return tokensText(mods, "right");
    if (key.id === "fixed:up") return tokensText(mods, "up");
    if (key.id === "fixed:down") return tokensText(mods, "down");
    return null;
  }
  if (!key.layoutKey) return null;
  if (key.code === "Space") return tokensText(mods, "space");
  const ch = producedChar(key, kb, mods);
  if (!ch) return null;
  if (/^Digit[0-9]$/.test(key.code ?? "")) {
    const digit = key.code!.slice(5);
    if (!mods.shift && (!mods.alt || !isMac)) return tokensText({ ...mods, shift: false }, digit, mods.alt, false);
    if (/^[0-9]$/.test(ch)) return tokensText(mods, ch);
    if (PRINTABLE_ASCII_SIGN.test(ch)) return tokensText(mods, ch, false, false);
    return tokensText(mods, digit, mods.alt, mods.shift);
  }
  if (/^[a-zA-Z]$/.test(ch)) {
    const plain = !mods.mod && !mods.ctrl && !mods.alt;
    return tokensText(mods, ch.toLowerCase(), mods.alt, plain ? false : mods.shift);
  }
  if (/^[0-9]$/.test(ch)) return tokensText(mods, ch);
  if (PRINTABLE_ASCII_SIGN.test(ch)) return tokensText(mods, ch, false, false);
  // Non-ASCII letter/sign: the recorder falls back to the physical letter key.
  const letter = /^Key([A-Z])$/.exec(key.code ?? "")?.[1];
  if (letter) {
    const plain = !mods.mod && !mods.ctrl && !mods.alt;
    return tokensText(mods, letter.toLowerCase(), mods.alt, plain ? false : mods.shift);
  }
  return null;
}

export type LayerCombo = { key: KeyModel; text: string | null; label: string; spoken: string };

/** The combo shown in a key popover at the current layer. */
export function layerCombo(key: KeyModel, mods: Mods, kb: KeyboardModel): LayerCombo {
  if (key.kind === "modifier" && key.token) {
    const on = mods[key.token];
    const label = on ? modsSymbols(mods) : modsSymbols(mods);
    return { key, text: null, label, spoken: modsSpoken(mods) };
  }
  const text = keyTextForLayerKey(key, mods, kb);
  if (text) {
    const combo = parseKeyText(text);
    return {
      key,
      text,
      label: combo ? comboLabel(combo) : modsSymbols(mods) + (key.label || ""),
      spoken: `${modsSpoken(mods)} ${key.label || key.spoken}`.trim(),
    };
  }
  const label = `${modsSymbols(mods)}${key.label}`;
  return { key, text: null, label, spoken: `${modsSpoken(mods)} ${key.spoken}`.trim() };
}

// ── Commands on the picture ─────────────────────────────────────────────────
export type PlacementEntry = {
  keyId: string;
  mods: Mods;
  modsKey: string;
  text: string;
  command: Command;
  locked: boolean;
};

/** All placements of these commands (current keys), independent of the shown layer. */
export function placementsForCommands(commands: readonly Command[], kb: KeyboardModel): PlacementEntry[] {
  const out: PlacementEntry[] = [];
  for (const command of commands) {
    for (const text of currentKeyTexts(command)) {
      const p = resolveKeyText(text, kb);
      if (!p) continue;
      out.push({
        keyId: p.keyId,
        mods: p.mods,
        modsKey: modsKey(p.mods),
        text,
        command,
        locked: !!command.locked,
      });
    }
  }
  return out;
}

export type KeyEntries = {
  all: PlacementEntry[];
  locked: PlacementEntry[];
  changeable: PlacementEntry[];
  /** Winner shown on the key: everywhere wins, else first in COMMANDS order. */
  shown?: PlacementEntry;
  state: "fixed" | "used";
};

export function groupPlacementEntries(entries: readonly PlacementEntry[]): Map<string, KeyEntries> {
  const map = new Map<string, KeyEntries>();
  for (const e of entries) {
    const bucket = map.get(e.keyId) ?? { all: [], locked: [], changeable: [], state: "used" as const };
    bucket.all.push(e);
    if (e.locked) bucket.locked.push(e);
    else bucket.changeable.push(e);
    map.set(e.keyId, bucket);
  }
  for (const bucket of map.values()) {
    const ordered = [...bucket.all].sort((a, b) => {
      const ae = a.command.place === "everywhere" ? 0 : 1;
      const be = b.command.place === "everywhere" ? 0 : 1;
      if (ae !== be) return ae - be;
      return 0;
    });
    bucket.shown = ordered[0];
    bucket.state = bucket.locked.length > 0 ? "fixed" : "used";
  }
  return map;
}

export function entriesInLayer(entries: readonly PlacementEntry[], mods: Mods): PlacementEntry[] {
  const key = modsKey(mods);
  return entries.filter((e) => e.modsKey === key);
}

export function layerEntriesByKey(entries: readonly PlacementEntry[], mods: Mods): Map<string, KeyEntries> {
  return groupPlacementEntries(entriesInLayer(entries, mods));
}

/** Spoken combo for a key (`K, Command K`). */
export function spokenCombo(mods: Mods, key: KeyModel): string {
  const parts = modsSpoken(mods);
  return parts ? `${parts} ${key.label || key.spoken}` : "";
}

export function modifierKeyIdsFor(mods: Mods, kb: KeyboardModel): string[] {
  const ids: string[] = [];
  for (const key of kb.keys) {
    if (key.kind === "modifier" && key.token && mods[key.token]) ids.push(key.id);
  }
  return ids;
}
