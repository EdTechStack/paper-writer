import { readFileSync } from "node:fs";
import { describe, expect, it, vi } from "vitest";
import type { MenuItem } from "~/components/Menu";
import { menu } from "~/i18n/en/menu";
import { registerAction } from "../actions";
import { APP_MENU, appMenuEntries } from "../menuModel";

vi.mock("~/lib/platform", async (original) => ({ ...(await original<object>()), isMac: false, isWindows: true }));

const nativeMenu = readFileSync("../crates/app/src/menu.rs", "utf8");
const drawn = Object.values(APP_MENU).flat().filter((line) => line !== "—");

describe("app menu off the Mac", () => {
  it("has every command of the Mac menu, with the same words", () => {
    const native = [...nativeMenu.matchAll(/&item\("([^"]+)", (?:"([^"]+)"|&format!\("([^"]+)")/g)];
    expect(native.length).toBeGreaterThan(30);
    for (const [, id, label, format] of native) {
      expect(drawn, id).toContain(id);
      expect((menu as Record<string, unknown>)[`menu.${id}`], id).toBe(label ?? format!.replace("{}", "Paper Writer"));
    }
  });

  it("greys out what nobody handles and shows PC keys", () => {
    const off = registerAction("project.new", () => {});
    const file = appMenuEntries().find((e): e is MenuItem => "id" in e && e.id === "file")!;
    const item = (id: string) => file.submenu!.find((e) => "id" in e && e.id === id);
    expect(item("project.new")).toMatchObject({ disabled: false, shortcut: "Ctrl+Shift+N" });
    expect(item("project.open")).toMatchObject({ disabled: true });
    expect(item("app.quit")).toMatchObject({ shortcut: "Alt+F4" });
    off();
  });
});
