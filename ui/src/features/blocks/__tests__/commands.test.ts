import { describe, expect, it } from "vitest";
import { actionLabel, COMMANDS } from "~/shell/keyboardMap";
import { SHORTCUTS } from "~/shell/shortcuts";
import { APP_MENU } from "~/shell/menuModel";

describe("block commands in the Edit menu, app menu and keyboard map", () => {
  it("lists Insert Block… and Save as Block… in the Edit menu once each", () => {
    expect(APP_MENU.edit.filter((x) => x === "block.insert")).toHaveLength(1);
    expect(APP_MENU.edit.filter((x) => x === "block.save")).toHaveLength(1);
    expect(APP_MENU.edit.join("|")).toContain("search.contextual|—|block.insert|block.save");
  });

  it("lists both on the shortcuts page, changeable and with no standard shortcut", () => {
    expect(SHORTCUTS["block.insert"]).toBeUndefined();
    expect(SHORTCUTS["block.save"]).toBeUndefined();
    for (const id of ["block.insert", "block.save"]) {
      const command = COMMANDS.find((c) => c.id === id);
      expect(command, id).toMatchObject({ place: "everywhere", defaults: { mac: [], windows: [], linux: [] } });
      expect(command?.locked, id).toBeFalsy();
    }
    expect(actionLabel("block.insert")).toBe("Insert Block…");
    expect(actionLabel("block.save")).toBe("Save as Block…");
  });
});
