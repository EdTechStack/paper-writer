import { defaultKeymap, historyKeymap, indentWithTab } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { foldKeymap } from "@codemirror/language";
import { closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import type { KeyBinding } from "@codemirror/view";
import { editorKeys } from "~/lib/editorKeys";
import { COMMANDS, COMMAND_BY_ID } from "../keyboardMap";
import { parseKeyText, writeKeyText } from "../keyText";

type Platform = "mac" | "windows";
const stock: readonly KeyBinding[] = [
  ...defaultKeymap,
  ...searchKeymap,
  ...historyKeymap,
  ...foldKeymap,
  ...completionKeymap,
  ...closeBracketsKeymap,
  indentWithTab,
];

const CODE_KEY: Record<string, string> = {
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

/** CodeMirror key spec (`Shift-Mod-g`, `Cmd-Alt-[`, …) → canonical raw key text. */
function bindingText(spec: string, platform: Platform): string | null {
  const parts = spec.split("-");
  let key = parts.pop()!;
  const mods = parts;
  let hasMod = false;
  let hasCtrl = false;
  let alt = false;
  let shift = false;
  for (const m of mods) {
    if (m === "Mod" || m === "Cmd" || m === "Meta") hasMod = true;
    else if (m === "Ctrl") {
      if (platform === "mac") hasCtrl = true;
      else hasMod = true;
    } else if (m === "Alt") alt = true;
    else if (m === "Shift") shift = true;
    else return null;
  }
  if (key.length === 1 && /[A-Z]/.test(key)) {
    shift = true;
    key = key.toLowerCase();
  }
  const name = CODE_KEY[key] ?? (/^F([1-9]|1[0-2])$/.test(key) ? key.toLowerCase() : key.length === 1 ? key.toLowerCase() : key.toLowerCase());
  const tokens: string[] = [];
  if (hasMod) tokens.push("mod");
  if (hasCtrl) tokens.push("ctrl");
  if (alt) tokens.push("alt");
  if (shift) tokens.push("shift");
  tokens.push(name);
  return tokens.join("+");
}

function raw(text: string): string | null {
  const c = parseKeyText(text);
  return c ? writeKeyText(c) : null;
}

function effectiveBindings(platform: Platform): string[] {
  const filtered = editorKeys(stock, platform === "mac");
  const out = new Set<string>();
  for (const b of filtered) {
    const spec = platform === "mac" ? (b.mac ?? b.key) : b.key;
    if (!spec) continue;
    const base = bindingText(spec, platform);
    if (base) out.add(base);
    if (b.shift) {
      const shifted = bindingText(`Shift-${spec}`, platform);
      if (shifted) out.add(shifted);
    }
  }
  return [...out];
}

function lockedTexts(platform: Platform): Set<string> {
  const out = new Set<string>();
  for (const c of COMMANDS) {
    if (!c.locked) continue;
    for (const text of c.defaults[platform] ?? []) {
      const r = raw(text);
      if (r) out.add(r);
    }
  }
  return out;
}

function appTextsInEditor(platform: Platform): Set<string> {
  const out = new Set<string>();
  for (const c of COMMANDS) {
    if (c.locked) continue;
    if (c.place !== "editor" && c.place !== "everywhere") continue;
    for (const text of c.defaults[platform] ?? []) {
      const r = raw(text);
      if (r) out.add(r);
    }
  }
  return out;
}

describe("locked editor keys match the real CodeMirror keymaps", () => {
  for (const platform of ["mac", "windows"] as const) {
    it(`${platform}: every binding is locked or won by an app command`, () => {
      const bindings = effectiveBindings(platform);
      const locked = lockedTexts(platform);
      const app = appTextsInEditor(platform);
      expect(bindings.length).toBeGreaterThan(20);
      for (const key of bindings) {
        if (app.has(key)) {
          expect(locked.has(key), `${platform} app command wins over ${key}; must not be locked`).toBe(false);
        } else {
          expect(locked.has(key), `${platform} binding ${key} must be a locked command`).toBe(true);
        }
      }
    });

    it(`${platform}: no editor-library locked entry without a real binding`, () => {
      const bindings = new Set(effectiveBindings(platform));
      for (const c of COMMANDS) {
        if (!c.locked || !c.id.startsWith("cm.")) continue;
        for (const text of c.defaults[platform] ?? []) {
          const key = raw(text);
          expect(bindings.has(key!), `${platform} ${c.id} ${key}`).toBe(true);
        }
      }
    });
  }

  it("Mac Block comment is Ctrl-Shift-A and Ctrl-A is Start of line", () => {
    expect(COMMAND_BY_ID.get("cm.block-comment")?.defaults.mac).toContain("ctrl+shift+a");
    expect(COMMAND_BY_ID.get("cm.block-comment")?.defaults.mac).not.toContain("ctrl+a");
    const ctrlA = COMMANDS.filter((c) => c.locked && (c.defaults.mac ?? []).includes("ctrl+a"));
    expect(ctrlA.map((c) => c.id)).toContain("key.home");
  });

  it("includes the emacs-style Mac keys, doc keys, completion and Spotlight", () => {
    const has = (platform: Platform, key: string) =>
      COMMANDS.some((c) => c.locked && (c.defaults[platform] ?? []).some((t) => raw(t) === key));
    for (const key of ["ctrl+a", "ctrl+e", "ctrl+b", "ctrl+f", "ctrl+p", "ctrl+n", "ctrl+d", "ctrl+h", "ctrl+k", "ctrl+o", "ctrl+t", "ctrl+v", "ctrl+alt+h"]) {
      expect(has("mac", key), key).toBe(true);
    }
    for (const key of ["mod+up", "mod+down", "mod+home", "mod+end", "ctrl+up", "ctrl+down", "mod+space", "ctrl+space", "alt+`", "alt+i"]) {
      expect(has("mac", key), key).toBe(true);
    }
    expect(has("windows", "mod+space")).toBe(true);
    expect(has("mac", "mod+alt+g")).toBe(true);
  });
});
