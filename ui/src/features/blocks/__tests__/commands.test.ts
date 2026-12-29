import { describe, expect, it } from "vitest";
import { actionLabel, KEYMAP, SHORTCUTS } from "~/shell/keyboardMap";
import { APP_MENU } from "~/shell/menuModel";

describe("block commands in the Edit menu, app menu and keyboard map", () => {
  it("lists Insert Block… and Save as Block… in the Edit menu once each", () => {
    expect(APP_MENU.edit.filter((x) => x === "block.insert")).toHaveLength(1);
    expect(APP_MENU.edit.filter((x) => x === "block.save")).toHaveLength(1);
    expect(APP_MENU.edit.join("|")).toContain("search.contextual|—|block.insert|block.save");
  });

  it("keeps both commands in the keyboard map with no default shortcut", () => {
    expect(SHORTCUTS["block.insert"]).toBeUndefined();
    expect(SHORTCUTS["block.save"]).toBeUndefined();
    expect(KEYMAP.some(([, id]) => id === "block.insert" || id === "block.save")).toBe(false);
    expect(actionLabel("block.insert")).toBe("Insert Block…");
    expect(actionLabel("block.save")).toBe("Save as Block…");
  });
});
