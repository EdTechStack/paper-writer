import { describe, expect, it } from "vitest";
import { COMMANDS } from "~/shell/keyboardMap";
import { parseKeyText } from "~/shell/keyText";
import {
  buildKeyboard,
  keyTextForLayerKey,
  layerCombo,
  makeMods,
  placementReason,
  resolveKeyText,
  type KeyboardModel,
  type Mods,
} from "../keyboardModel";
import {
  commandMatchesQuery,
  filterCommands,
  freeKeyChoices,
  refusalText,
  groupCommands,
  sortForPicker,
} from "../model";
import { DE_ISO, FR_ISO, US_ANSI } from "./testLayouts";

const modsKeyText = (m: Mods) => ["mod", "ctrl", "alt", "shift"].filter((t) => m[t as keyof Mods]).join("+");

function expectPlacement(kb: KeyboardModel, text: string, keyId: string, mods: string) {
  const p = resolveKeyText(text, kb);
  expect(p, text).not.toBeNull();
  expect(p!.keyId, text).toBe(keyId);
  expect(modsKeyText(p!.mods), text).toBe(mods);
}

describe("keyboard picture placement", () => {
  const layoutSets = [
    ["US Mac", US_ANSI],
    ["German Mac", DE_ISO],
    ["French Mac", FR_ISO],
  ] as const;

  for (const [name, layout] of layoutSets) {
    it(`places every Mac command key text on ${name} or gives a reason`, () => {
      const kb = buildKeyboard(layout);
      let placed = 0;
      let unplaced = 0;
      for (const cmd of COMMANDS) {
        for (const text of cmd.defaults.mac ?? []) {
          const p = resolveKeyText(text, kb);
          if (!p) {
            unplaced++;
            expect(placementReason(text, kb), `${cmd.id} ${text}`).not.toBe("");
            continue;
          }
          placed++;
          expect(kb.byId.has(p.keyId), `${cmd.id} ${text} → ${p.keyId}`).toBe(true);
        }
      }
      expect(placed).toBeGreaterThan(50);
      expect(unplaced).toBeLessThan(40);
    });
  }

  it("US: mod++ is the key that prints + with Shift and = prints =", () => {
    const kb = buildKeyboard(US_ANSI);
    expectPlacement(kb, "mod++", "code:Equal", "mod+shift");
    expectPlacement(kb, "mod+=", "code:Equal", "mod");
    expectPlacement(kb, "mod+-", "code:Minus", "mod");
    expectPlacement(kb, "mod+;", "code:Semicolon", "mod");
    expectPlacement(kb, "mod+[", "code:BracketLeft", "mod");
    expectPlacement(kb, "mod+\\", "code:Backslash", "mod");
    expectPlacement(kb, "f12", "fixed:F12", "");
    expectPlacement(kb, "mod+enter", "fixed:return", "mod");
    expectPlacement(kb, "mod+space", "code:Space", "mod");
    expectPlacement(kb, "alt+left", "fixed:left", "alt");
  });

  it("German Mac: signs show on their keys with the modifiers this layout needs", () => {
    const kb = buildKeyboard(DE_ISO);
    expectPlacement(kb, "mod++", "code:BracketRight", "mod");
    expectPlacement(kb, "mod+[", "code:Digit5", "mod+alt");
    expectPlacement(kb, "mod+]", "code:Digit6", "mod+alt");
    expectPlacement(kb, "mod+;", "code:Comma", "mod+shift");
    expectPlacement(kb, "mod+/", "code:Digit7", "mod+shift");
    expectPlacement(kb, "mod+\\", "code:Digit7", "mod+alt+shift");
    expectPlacement(kb, "mod+@", "code:KeyL", "mod+alt");
    expectPlacement(kb, "mod+-", "code:Slash", "mod");
    expectPlacement(kb, "mod+_", "code:Slash", "mod+shift");
    expectPlacement(kb, "mod+=", "code:Digit0", "mod+shift");
    expectPlacement(kb, "mod+shift+1", "code:Digit1", "mod+shift");
    expect(kb.byId.get("code:KeyZ")?.label).toBe("Y");
    expect(kb.byId.get("code:KeyY")?.label).toBe("Z");
    expect(kb.byId.get("code:Minus")?.label).toBe("ß");
  });

  it("French Mac: brackets and @ are on the Alt layer", () => {
    const kb = buildKeyboard(FR_ISO);
    expectPlacement(kb, "mod+[", "code:Digit5", "mod+alt");
    expectPlacement(kb, "mod+]", "code:Minus", "mod+alt");
    expectPlacement(kb, "mod+@", "code:Digit0", "mod+alt");
    expectPlacement(kb, "mod+{", "code:Digit4", "mod+alt");
    expectPlacement(kb, "mod+}", "code:Equal", "mod+alt");
    expectPlacement(kb, "mod+\\", "code:Digit8", "mod+alt");
    expectPlacement(kb, "mod++", "code:Equal", "mod+shift");
    expectPlacement(kb, "mod+;", "code:Comma", "mod");
    expectPlacement(kb, "mod+/", "code:Period", "mod+shift");
    expect(kb.byId.get("code:KeyQ")?.label).toBe("A");
    expect(kb.byId.get("code:KeyA")?.label).toBe("Q");
  });

  it("says why a key is only in the list", () => {
    const kb = buildKeyboard(US_ANSI);
    expect(resolveKeyText("mod+numpadadd", kb)).toBeNull();
    expect(placementReason("mod+numpadadd", kb)).toMatch(/number block/);
    expect(resolveKeyText("mod+home", kb)).toBeNull();
    expect(placementReason("mod+home", kb)).toMatch(/Home/);
    expect(resolveKeyText("mod+ü", kb)).toBeNull();
    expect(placementReason("mod+ü", kb)).toMatch(/print/);
  });

  it("builds the layer key text and the printed sign back from the layout", () => {
    const de = buildKeyboard(DE_ISO);
    const slashKey = de.byId.get("code:Digit7")!;
    expect(keyTextForLayerKey(slashKey, makeMods({ mod: true, shift: true }), de)).toBe("mod+/");
    expect(layerCombo(slashKey, makeMods({ mod: true, shift: true }), de).label).toBe("⌘/");
    const bracket = de.byId.get("code:BracketRight")!;
    expect(keyTextForLayerKey(bracket, makeMods({ mod: true }), de)).toBe("mod++");
    expect(keyTextForLayerKey(bracket, makeMods({}), de)).toBe("+");
    const us = buildKeyboard(US_ANSI);
    const equal = us.byId.get("code:Equal")!;
    expect(keyTextForLayerKey(equal, makeMods({ mod: true, shift: true }), us)).toBe("mod++");
    expect(keyTextForLayerKey(equal, makeMods({ mod: true }), us)).toBe("mod+=");
    const accent = de.byId.get("code:KeyL")!;
    expect(keyTextForLayerKey(accent, makeMods({ mod: true, alt: true }), de)).toBe("mod+@");
  });
});

describe("shortcut list model", () => {
  it("filters by name, short name and key words in any order", () => {
    for (const q of ["⌘P", "cmd p", "ctrl+p", "strg p", "command P", "mod+p"]) {
      const ids = filterCommands(q, "all").map((c) => c.id);
      expect(ids, q).toContain("go.quick-open");
    }
    expect(filterCommands("⌘P", "all").map((c) => c.id)).not.toContain("project.new");
    expect(filterCommands("Search", "all").map((c) => c.id)).toContain("search.palette");
    expect(filterCommands("⌘K", "all").map((c) => c.id)).toContain("search.palette");
    expect(commandMatchesQuery(COMMANDS.find((c) => c.id === "help.shortcuts")!, "⌥⌘K")).toBe(true);
    expect(commandMatchesQuery(COMMANDS.find((c) => c.id === "editor.definition")!, "go to definition")).toBe(true);
    expect(filterCommands("zettel", "all")).toEqual([]);
  });

  it("filters by place and groups one section per group", () => {
    const writing = filterCommands("", "writing").map((c) => c.id);
    expect(writing).toContain("editor.bold");
    expect(writing).toContain("editor.heading-1");
    expect(writing).not.toContain("export.pdf");
    const reading = filterCommands("", "reading").map((c) => c.id);
    expect(reading).toContain("reader.note");
    expect(reading).not.toContain("editor.bold");
    const history = filterCommands("", "history").map((c) => c.id);
    expect(history).toEqual(["history.next-change", "history.previous-change"]);
    const everywhere = filterCommands("", "everywhere").map((c) => c.id);
    expect(everywhere).toContain("export.pdf");
    expect(everywhere).not.toContain("reader.note");
    const groups = groupCommands(filterCommands("", "all"));
    expect(groups.map((g) => g.group)).toEqual(["general", "navigation", "writing", "research", "history"]);
    for (const g of groups) {
      expect(g.title).not.toBe("");
      expect(g.commands.every((c) => c.group === g.group)).toBe(true);
    }
  });

  it("sorts the command picker with commands without a shortcut first", () => {
    const sorted = sortForPicker(
      COMMANDS.filter((c) => ["backup.now", "export.pdf", "app.about"].includes(c.id)),
    );
    expect(sorted.findIndex((c) => c.id === "export.pdf")).toBe(sorted.length - 1);
    expect(sorted[sorted.length - 1]!.id).toBe("export.pdf");
  });

  it("free keys offer only commands that may take them, or a reason", () => {
    const single = freeKeyChoices("e", {});
    expect(single.reason).toBeNull();
    expect(single.candidates.length).toBeGreaterThan(0);
    for (const cmd of single.candidates) expect(["reader", "history"]).toContain(cmd.place);
    expect(single.candidates.some((c) => c.id === "reader.note")).toBe(true);
    expect(single.candidates.some((c) => c.id === "search.palette")).toBe(false);
    const fkey = freeKeyChoices("f7", {});
    expect(fkey.reason).toBeNull();
    expect(fkey.candidates.some((c) => c.id === "export.pdf")).toBe(true);
    const none = freeKeyChoices(null, { mod: true, alt: true });
    expect(none.candidates).toEqual([]);
    expect(none.reason).toBeTruthy();
  });

  it("writes a reason for every refusal", () => {
    const byId = (id: string) => COMMANDS.find((c) => c.id === id)!;
    expect(refusalText({ reason: "system-key", key: "mod+q", by: byId("app.quit") })).toBe(
      "macOS uses ⌘Q to quit. Try other keys.",
    );
    expect(refusalText({ reason: "system-key", key: "mod+c", by: byId("edit.copy") })).toBe(
      "⌘C is Copy and stays as it is. Try other keys.",
    );
    expect(refusalText({ reason: "locked-key", key: "enter", by: byId("key.enter") })).toMatch(/New line/);
    expect(refusalText({ reason: "plain-letter", key: "b" })).toBe(
      "B alone must still type a “b”. Add ⌘ or ⌃.",
    );
    expect(refusalText({ reason: "alt-editor", key: "alt+l" }, DE_ISO)).toBe(
      "⌥L types “@” while you write. Add ⌘.",
    );
    expect(refusalText({ reason: "altgr" })).toMatch(/AltGr/);
    expect(refusalText({ reason: "invalid", key: "mod+ü" })).toMatch(/can’t be used/);
    expect(parseKeyText("mod+q")).not.toBeNull();
  });
});
