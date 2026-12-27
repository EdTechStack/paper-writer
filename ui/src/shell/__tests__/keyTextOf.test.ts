import type { Command } from "../keyboardMap";

type LayoutKey = [code: string, base: string, shift: string];
type Mods = { meta: boolean; ctrl: boolean; alt: boolean; shift: boolean };

function plainLetters(swap: Record<string, [string, string]> = {}): LayoutKey[] {
  const out: LayoutKey[] = [];
  for (const ch of "abcdefghijklmnopqrstuvwxyz") {
    const code = `Key${ch.toUpperCase()}`;
    const [base, shift] = swap[code] ?? [ch, ch.toUpperCase()];
    out.push([code, base, shift]);
  }
  return out;
}

const US: LayoutKey[] = [
  ...plainLetters(),
  ["Digit1", "1", "!"], ["Digit2", "2", "@"], ["Digit3", "3", "#"], ["Digit4", "4", "$"], ["Digit5", "5", "%"],
  ["Digit6", "6", "^"], ["Digit7", "7", "&"], ["Digit8", "8", "*"], ["Digit9", "9", "("], ["Digit0", "0", ")"],
  ["Minus", "-", "_"], ["Equal", "=", "+"], ["BracketLeft", "[", "{"], ["BracketRight", "]", "}"],
  ["Backslash", "\\", "|"], ["Semicolon", ";", ":"], ["Quote", "'", "\""], ["Comma", ",", "<"],
  ["Period", ".", ">"], ["Slash", "/", "?"], ["Backquote", "`", "~"],
  ["Space", " ", " "], ["Enter", "Enter", "Enter"], ["Tab", "Tab", "Tab"], ["Escape", "Escape", "Escape"],
  ["Backspace", "Backspace", "Backspace"], ["Delete", "Delete", "Delete"], ["ArrowLeft", "ArrowLeft", "ArrowLeft"],
  ["ArrowRight", "ArrowRight", "ArrowRight"], ["ArrowUp", "ArrowUp", "ArrowUp"], ["ArrowDown", "ArrowDown", "ArrowDown"],
  ["F1", "F1", "F1"], ["F5", "F5", "F5"], ["F12", "F12", "F12"],
];

const QWERTZ: LayoutKey[] = [
  ...plainLetters({ KeyY: ["z", "Z"], KeyZ: ["y", "Y"] }),
  ["Digit1", "1", "!"], ["Digit2", "2", "\""], ["Digit3", "3", "§"], ["Digit4", "4", "$"], ["Digit5", "5", "%"],
  ["Digit6", "6", "&"], ["Digit7", "7", "/"], ["Digit8", "8", "("], ["Digit9", "9", ")"], ["Digit0", "0", "="],
  ["Minus", "ß", "?"], ["Equal", "´", "`"], ["BracketLeft", "ü", "Ü"], ["BracketRight", "+", "*"],
  ["Backslash", "#", "'"], ["Semicolon", "ö", "Ö"], ["Quote", "ä", "Ä"], ["Comma", ",", ";"],
  ["Period", ".", ":"], ["Slash", "-", "_"], ["Backquote", "^", "°"],
  ["Space", " ", " "], ["Enter", "Enter", "Enter"], ["Tab", "Tab", "Tab"], ["Escape", "Escape", "Escape"],
  ["Backspace", "Backspace", "Backspace"], ["Delete", "Delete", "Delete"], ["ArrowLeft", "ArrowLeft", "ArrowLeft"],
  ["ArrowRight", "ArrowRight", "ArrowRight"], ["ArrowUp", "ArrowUp", "ArrowUp"], ["ArrowDown", "ArrowDown", "ArrowDown"],
  ["F1", "F1", "F1"], ["F5", "F5", "F5"], ["F12", "F12", "F12"],
];

const AZERTY: LayoutKey[] = [
  ...plainLetters({ KeyQ: ["a", "A"], KeyW: ["z", "Z"], KeyA: ["q", "Q"], KeyZ: ["w", "W"] }),
  ["Digit1", "&", "1"], ["Digit2", "é", "2"], ["Digit3", "\"", "3"], ["Digit4", "'", "4"], ["Digit5", "(", "5"],
  ["Digit6", "-", "6"], ["Digit7", "è", "7"], ["Digit8", "_", "8"], ["Digit9", "ç", "9"], ["Digit0", "à", "0"],
  ["Minus", ")", "°"], ["Equal", "=", "+"], ["BracketLeft", "^", "¨"], ["BracketRight", "$", "£"],
  ["Backslash", "*", "µ"], ["Semicolon", "m", "M"], ["Quote", "ù", "%"], ["Comma", ";", "."],
  ["Period", ":", "/"], ["Slash", "!", "§"], ["Backquote", "²", "²"],
  ["Space", " ", " "], ["Enter", "Enter", "Enter"], ["Tab", "Tab", "Tab"], ["Escape", "Escape", "Escape"],
  ["Backspace", "Backspace", "Backspace"], ["Delete", "Delete", "Delete"], ["ArrowLeft", "ArrowLeft", "ArrowLeft"],
  ["ArrowRight", "ArrowRight", "ArrowRight"], ["ArrowUp", "ArrowUp", "ArrowUp"], ["ArrowDown", "ArrowDown", "ArrowDown"],
  ["F1", "F1", "F1"], ["F5", "F5", "F5"], ["F12", "F12", "F12"],
];

const LAYOUTS = { "ANSI US": US, "ISO QWERTZ": QWERTZ, AZERTY };

function allMods(): Mods[] {
  const out: Mods[] = [];
  for (const meta of [false, true]) for (const ctrl of [false, true]) for (const alt of [false, true]) for (const shift of [false, true]) {
    out.push({ meta, ctrl, alt, shift });
  }
  return out;
}

async function load(platform: "mac" | "windows") {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", platform);
  const keyText = await import("../keyText");
  const shortcuts = await import("../shortcuts");
  const map = await import("../keyboardMap");
  return { keyText, shortcuts, map };
}

function uniqueTexts(commands: readonly Command[], platform: "mac" | "windows", normalize: (t: string) => string | null, raw: (t: string) => string | null): string[] {
  const out = new Set<string>();
  for (const c of commands) {
    const keys = [...(c.defaults[platform] ?? []), ...(c.outsideText?.[platform] ?? [])];
    for (const text of keys) {
      const t = c.locked ? raw(text) : normalize(text);
      if (t) out.add(t);
    }
  }
  return [...out];
}

describe("keyTextOf", () => {
  afterEach(() => vi.unstubAllEnvs());

  it("Mac: letters, signs, digits, named keys, Option changed signs and nulls", async () => {
    const { keyText } = await load("mac");
    const ev = (code: string, key: string, mods: Partial<KeyboardEvent> = {}) =>
      ({ code, key, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods }) as KeyboardEvent;

    expect(keyText.keyTextOf(ev("KeyE", "e", { metaKey: true }))).toBe("mod+e");
    expect(keyText.keyTextOf(ev("KeyE", "E", { metaKey: true, shiftKey: true }))).toBe("mod+shift+e");
    expect(keyText.keyTextOf(ev("Digit7", "/", { metaKey: true, shiftKey: true }))).toBe("mod+/");
    expect(keyText.keyTextOf(ev("Digit5", "[", { metaKey: true, altKey: true }))).toBe("mod+[");
    expect(keyText.keyTextOf(ev("Digit1", "1"))).toBe("1");
    expect(keyText.keyTextOf(ev("Digit1", "!", { shiftKey: true }))).toBe("!");
    expect(keyText.keyTextOf(ev("KeyK", "˚", { metaKey: true, altKey: true }))).toBe("mod+alt+k");
    expect(keyText.keyTextOf(ev("BracketLeft", "“", { metaKey: true, altKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("ArrowLeft", "ArrowLeft", { metaKey: true }))).toBe("mod+left");
    expect(keyText.keyTextOf(ev("F12", "F12"))).toBe("f12");
    expect(keyText.keyTextOf(ev("Space", " "))).toBe("space");
    expect(keyText.keyTextOf(ev("KeyK", "Dead", { altKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("MetaLeft", "Meta", { metaKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("ShiftLeft", "Shift", { shiftKey: true }))).toBeNull();
    // Bare plain letters ignore Shift (reader keys are case-insensitive).
    expect(keyText.keyTextOf(ev("KeyG", "G", { shiftKey: true }))).toBe("g");
    // A Cyrillic letter uses the letter of the physical key.
    expect(keyText.keyTextOf(ev("KeyE", "у", { metaKey: true }))).toBe("mod+e");
  });

  it("Mac: ⌥⌘ + digit stays the digit although ⌥ changes the sign", async () => {
    const { keyText, shortcuts } = await load("mac");
    const e = { key: "¡", code: "Digit1", metaKey: true, ctrlKey: false, altKey: true, shiftKey: false };
    expect(keyText.keyTextOf(e)).toBe("mod+alt+1");
    expect(shortcuts.matchCommand(e as KeyboardEvent, "editor")).toBe("editor.heading-1");
  });

  it("Windows: AltGr is null; Ctrl is mod", async () => {
    const { keyText } = await load("windows");
    const ev = (code: string, key: string, mods: Partial<KeyboardEvent> = {}) =>
      ({ code, key, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods }) as KeyboardEvent;
    expect(keyText.keyTextOf(ev("KeyQ", "@", { ctrlKey: true, altKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("KeyQ", "@", { getModifierState: (k: string) => k === "AltGraph" }))).toBeNull();
    expect(keyText.keyTextOf(ev("KeyE", "e", { ctrlKey: true }))).toBe("mod+e");
    expect(keyText.keyTextOf(ev("KeyP", "p", { ctrlKey: true, altKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("KeyK", "k", { metaKey: true }))).toBeNull();
    expect(keyText.keyTextOf(ev("Digit7", "/", { ctrlKey: true, shiftKey: true }))).toBe("mod+/");
  });

  it("canonicalizes hand-written signs (changeable) and keeps locked modifiers", () => {
    expect(keyTextNormalizeMac("mod+shift+/")).toBe("mod+/");
    expect(keyTextNormalizeMac("mod+alt+[")).toBe("mod+[");
    expect(keyTextNormalizeMac("mod+shift+e")).toBe("mod+shift+e");
    expect(keyTextNormalizeMac("shift+g")).toBe("g");
  });

  for (const platform of ["mac", "windows"] as const) {
    it(`property over ANSI US, ISO QWERTZ, AZERTY and all modifier sets (${platform})`, async () => {
      const { keyText, shortcuts, map } = await load(platform);
      void uniqueTexts;
      void map;
      for (const [layoutName, layout] of Object.entries(LAYOUTS)) {
        for (const [code, base, shift] of layout) {
          for (const mods of allMods()) {
            let key = mods.shift ? shift : base;
            // On the Mac ⌥ changes the printed character; use a non-Latin sign
            // for letters/digits/signs (named keys keep their name).
            if (platform === "mac" && mods.alt && !/^(Space|Enter|Tab|Escape|Backspace|Delete|Arrow|F\d)/.test(code)) {
              key = code.startsWith("Key") ? "˚" : code.startsWith("Digit") ? "™" : "“";
            }
            const e = {
              code,
              key,
              metaKey: mods.meta,
              ctrlKey: mods.ctrl,
              altKey: mods.alt,
              shiftKey: mods.shift,
            } as KeyboardEvent;
            const label = `${platform} ${layoutName} ${code} ${JSON.stringify(mods)} key=${JSON.stringify(key)}`;
            const t = keyText.keyTextOf(e);
            if (t === null) continue;
            expect(keyText.normalizeKeyText(t), `${label} canonical ${t}`).toBe(t);
            expect(shortcuts.keyTextMatchesEvent(t, e), `${label} t=${t}`).toBe(true);
            for (const place of ["everywhere", "editor", "notes", "reader", "history"] as const) {
              const id = shortcuts.matchCommand(e, place);
              if (!id) continue;
              const keys = shortcuts.effectiveTexts(id);
              expect(keys, `${label} ${place} ${id} t=${t}`).toContain(t);
              const matching = keys.filter((u) => shortcuts.keyTextMatchesEvent(u, e));
              expect(new Set(matching), `${label} ${place} ${id} t=${t}`).toEqual(new Set([t]));
            }
          }
        }
      }
    });
  }
});

// Static Mac import for the canonicalization test.
import { normalizeKeyText as keyTextNormalizeMac } from "../keyText";
