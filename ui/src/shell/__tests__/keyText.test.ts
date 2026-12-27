import { NAMED_CODES, normalizeKeyText, parseKeyText, writeKeyText } from "../keyText";

const LETTERS = "abcdefghijklmnopqrstuvwxyz".split("");
const DIGITS = "0123456789".split("");
const SIGNS = ["-", "=", "[", "]", "\\", ";", "'", ",", ".", "/", "`", "+", "_", "~", "|", "@", "{", "}", "€", ":", "\"", "<", ">", "?", "!"];
const NAMED = Object.keys(NAMED_CODES);

describe("key text", () => {
  afterEach(() => vi.unstubAllEnvs());

  it("reads and writes the brief's example and the modifier order", () => {
    expect(writeKeyText(parseKeyText("mod+shift+e")!)).toBe("mod+shift+e");
    expect(normalizeKeyText("shift+mod+e")).toBe("mod+shift+e");
    expect(normalizeKeyText("MOD+e")).toBe("mod+e");
    expect(parseKeyText("mod+shift+e")).toMatchObject({ key: "e", code: "KeyE", shift: true });
    expect(parseKeyText("alt+shift+left")).toMatchObject({ code: "ArrowLeft", alt: true, shift: true, bare: true });
    expect(writeKeyText({ key: "+" })).toBe("mod++");
    expect(writeKeyText({ key: "+", bare: true })).toBe("+");
    expect(writeKeyText({ code: "Digit1", shift: true, bare: true })).toBe("shift+1");
    expect(writeKeyText({ code: "F12", bare: true })).toBe("f12");
    expect(writeKeyText({ key: "b", code: "KeyB" })).toBe("mod+b");
    expect(writeKeyText({ key: "b", code: "KeyB", bare: true })).toBe("b");
  });

  it("round-trips every standard key on the Mac with all modifiers", () => {
    vi.stubEnv("VITE_TW_PLATFORM", "mac");
    vi.resetModules();
    return import("../keyText").then((m) => {
      for (const mods of [[], ["mod"], ["ctrl"], ["alt"], ["shift"], ["mod", "ctrl"], ["mod", "alt"], ["mod", "shift"], ["mod", "alt", "shift"], ["mod", "ctrl", "alt", "shift"]]) {
        const prefix = mods.length ? `${mods.join("+")}+` : "";
        for (const key of [...LETTERS, ...DIGITS, ...SIGNS, ...NAMED]) {
          const text = `${prefix}${key}`;
          const combo = m.parseKeyText(text);
          expect(combo, text).not.toBeNull();
          expect(m.writeKeyText(combo!), text).toBe(text);
          expect(m.parseKeyText(m.writeKeyText(combo!)!), text).toEqual(combo);
        }
      }
    });
  });

  it("round-trips every standard key on Windows and Linux", () => {
    vi.stubEnv("VITE_TW_PLATFORM", "windows");
    vi.resetModules();
    return import("../keyText").then((m) => {
      for (const mods of [[], ["mod"], ["alt"], ["shift"], ["mod", "alt"], ["mod", "shift"], ["mod", "alt", "shift"]]) {
        const prefix = mods.length ? `${mods.join("+")}+` : "";
        for (const key of [...LETTERS, ...DIGITS, ...SIGNS, ...NAMED]) {
          const text = `${prefix}${key}`;
          const combo = m.parseKeyText(text);
          expect(combo, text).not.toBeNull();
          expect(m.writeKeyText(combo!), text).toBe(text);
          expect(m.parseKeyText(m.writeKeyText(combo!)!), text).toEqual(combo);
        }
      }
      // ⌃ is a Mac modifier; Ctrl elsewhere is `mod`.
      expect(m.parseKeyText("ctrl+mod+e")).toBeNull();
      expect(m.parseKeyText("ctrl+e")).toBeNull();
    });
  });

  it("rejects unreadable text", () => {
    expect(parseKeyText("")).toBeNull();
    expect(parseKeyText("mod+")).toBeNull();
    expect(parseKeyText("mod+mod+e")).toBeNull();
    expect(parseKeyText("mod+hyper+e")).toBeNull();
    expect(parseKeyText("mod+ab")).toBeNull();
    expect(writeKeyText({})).toBeNull();
  });
});
