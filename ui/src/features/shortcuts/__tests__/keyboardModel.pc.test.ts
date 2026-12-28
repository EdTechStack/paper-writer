import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";
import { DE_ISO, FR_ISO, US_ANSI } from "./testLayouts";

let model: typeof import("../model");
let keyboard: typeof import("../keyboardModel");
let commands: typeof import("~/shell/keyboardMap").COMMANDS;

beforeAll(async () => {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", "windows");
  model = await import("../model");
  keyboard = await import("../keyboardModel");
  ({ COMMANDS: commands } = await import("~/shell/keyboardMap"));
});
afterAll(() => vi.unstubAllEnvs());

const modsKeyText = (m: import("../keyboardModel").Mods) =>
  ["mod", "ctrl", "alt", "shift"].filter((t) => m[t as keyof import("../keyboardModel").Mods]).join("+");

function expectPlacement(text: string, keyId: string, mods: string, layout = DE_ISO) {
  const kb = keyboard.buildKeyboard(layout);
  const p = keyboard.resolveKeyText(text, kb);
  expect(p, text).not.toBeNull();
  expect(p!.keyId, text).toBe(keyId);
  expect(modsKeyText(p!.mods), text).toBe(mods);
}

describe("keyboard picture placement on Windows and Linux", () => {
  it("draws ANSI and ISO with no overlapping keys and no row holes (PC)", () => {
    for (const layout of [US_ANSI, DE_ISO, FR_ISO]) {
      const kb = keyboard.buildKeyboard(layout);
      for (const metrics of [keyboard.KEY_METRICS_WIDE, keyboard.KEY_METRICS_NARROW]) {
        const boxes = keyboard.keyGeometry(kb, metrics);
        const segs: Array<{ id: string; row: number; left: number; top: number; width: number; height: number }> = [];
        for (const [id, box] of boxes) for (const s of box.segments) segs.push({ id, ...s });
        for (let i = 0; i < segs.length; i++) {
          for (let j = i + 1; j < segs.length; j++) {
            const a = segs[i]!;
            const b = segs[j]!;
            const w = Math.min(a.left + a.width, b.left + b.width) - Math.max(a.left, b.left);
            const h = Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top);
            expect(w > 0.01 && h > 0.01, `${layout.shape} ${a.id} overlaps ${b.id}`).toBe(false);
          }
        }
        for (const row of [0, 1, 2, 3, 4]) {
          const rs = segs.filter((s) => s.row === row).sort((a, b) => a.left - b.left);
          expect(rs[0]!.left).toBeCloseTo(0, 5);
          for (let i = 1; i < rs.length; i++) {
            const gap = rs[i]!.left - (rs[i - 1]!.left + rs[i - 1]!.width);
            expect(gap, `${layout.shape} row ${row} gap after ${rs[i - 1]!.id}`).toBeCloseTo(metrics.gap, 5);
          }
          const last = rs[rs.length - 1]!;
          expect(last.left + last.width, `${layout.shape} row ${row} end`).toBeCloseTo(metrics.width, 5);
        }
        expect(boxes.get("fixed:up")!.top + boxes.get("fixed:up")!.height).toBeLessThanOrEqual(
          boxes.get("fixed:down")!.top,
        );
      }
    }
  });

  for (const [name, layout] of [
    ["US PC", US_ANSI],
    ["German PC", DE_ISO],
    ["French PC", FR_ISO],
  ] as const) {
    it(`places every PC command key text on ${name} or gives a reason`, () => {
      const kb = keyboard.buildKeyboard(layout);
      for (const cmd of commands) {
        for (const text of cmd.defaults.windows ?? []) {
          const p = keyboard.resolveKeyText(text, kb);
          if (!p) {
            expect(keyboard.placementReason(text, kb), `${cmd.id} ${text}`).not.toBe("");
            continue;
          }
          expect(kb.byId.has(p.keyId), `${cmd.id} ${text}`).toBe(true);
        }
      }
    });
  }

  it("German PC: AltGr signs sit on Ctrl+Alt and shifted signs need Shift", () => {
    expectPlacement("mod+@", "code:KeyQ", "mod+alt");
    expectPlacement("mod+\\", "code:Minus", "mod+alt");
    expectPlacement("mod+[", "code:Digit8", "mod+alt");
    expectPlacement("mod+]", "code:Digit9", "mod+alt");
    expectPlacement("mod+{", "code:Digit7", "mod+alt");
    expectPlacement("mod+}", "code:Digit0", "mod+alt");
    expectPlacement("mod+~", "code:BracketRight", "mod+alt");
    expectPlacement("mod+|", "code:IntlBackslash", "mod+alt");
    expectPlacement("mod+;", "code:Comma", "mod+shift");
    expectPlacement("mod+/", "code:Digit7", "mod+shift");
    expectPlacement("mod++", "code:BracketRight", "mod");
    expectPlacement("mod+-", "code:Slash", "mod");
    expectPlacement("alt+left", "fixed:left", "alt");
    expectPlacement("f11", "fixed:F11", "");
  });

  it("French PC: brackets, @ and braces are on AltGr", () => {
    expectPlacement("mod+[", "code:Digit5", "mod+alt", FR_ISO);
    expectPlacement("mod+]", "code:Minus", "mod+alt", FR_ISO);
    expectPlacement("mod+@", "code:Digit0", "mod+alt", FR_ISO);
    expectPlacement("mod+{", "code:Digit4", "mod+alt", FR_ISO);
    expectPlacement("mod+}", "code:Equal", "mod+alt", FR_ISO);
    expectPlacement("mod+\\", "code:Digit8", "mod+alt", FR_ISO);
    expectPlacement("mod+~", "code:Digit2", "mod+alt", FR_ISO);
  });

  it("writes PC labels and the AltGr refusal", () => {
    const kb = keyboard.buildKeyboard(DE_ISO);
    const q = kb.byId.get("code:KeyQ")!;
    expect(keyboard.keyTextForLayerKey(q, keyboard.makeMods({ mod: true, alt: true }), kb)).toBeNull();
    expect(model.refusalText({ reason: "plain-letter", key: "b" })).toBe(
      "B alone must still type a “b”. Add Ctrl or Alt.",
    );
    expect(model.refusalText({ reason: "altgr", key: "mod+alt+q" })).toBe(
      "Ctrl+Alt is AltGr, which types @ { [ ] }. Try Ctrl+Shift.",
    );
    const altgr = model.freeKeyChoices(null, { mod: true, alt: true });
    expect(altgr.candidates).toEqual([]);
    expect(altgr.reason).toBe("Ctrl+Alt is AltGr, which types @ { [ ] }. Try Ctrl+Shift.");
  });
});
