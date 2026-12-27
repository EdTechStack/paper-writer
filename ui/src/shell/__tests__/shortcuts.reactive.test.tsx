import { render, screen } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { FormatBar } from "~/features/notes/FormatBar";
import { NavArrows } from "~/components/NavArrows";
import { appMenuEntries } from "../menuModel";
import { COMMANDS } from "../keyboardMap";
import {
  applyShortcuts,
  KEY_LABELS,
  resetShortcutsForTests,
  setShortcut,
  SHORTCUTS,
  shortcutGroups,
  withShortcut,
} from "../shortcuts";

beforeEach(() => {
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  resetShortcutsForTests({});
});
afterEach(() => clearMocks());

const allRemoved = () => Object.fromEntries(COMMANDS.filter((c) => !c.locked).map((c) => [c.id, [] as string[]]));

describe("shortcut labels in mounted components", () => {
  it("follows a change and a reset without a reload", async () => {
    render(() => (
      <div>
        <span data-testid="search">{withShortcut("Search", "search.palette")}</span>
        <span data-testid="bold">{KEY_LABELS.bold}</span>
        <span data-testid="export">{SHORTCUTS["export.pdf"] ?? "none"}</span>
        <FormatBar view={() => undefined} />
      </div>
    ));
    expect(screen.getByTestId("search")).toHaveTextContent("Search (⌘K)");
    expect(screen.getByTestId("bold")).toHaveTextContent("⌘B");
    expect(screen.getByRole("button", { name: "Bold (⌘B)" })).toBeInTheDocument();

    await setShortcut("search.palette", "mod+alt+f9");
    await setShortcut("editor.bold", "mod+alt+b");
    expect(screen.getByTestId("search")).toHaveTextContent("Search (⌥⌘F9)");
    expect(screen.getByTestId("bold")).toHaveTextContent("⌥⌘B");
    expect(screen.getByRole("button", { name: "Bold (⌥⌘B)" })).toBeInTheDocument();

    await setShortcut("search.palette", []);
    expect(screen.getByTestId("search")).toHaveTextContent(/^Search$/);
    expect(screen.getByTestId("search").textContent).not.toContain("undefined");
    expect(screen.getByTestId("search").textContent).not.toContain("()");
  });

  it("shows no undefined, (), or empty key cap when every shortcut is removed", () => {
    applyShortcuts(allRemoved());
    render(() => (
      <div>
        <span data-testid="search">{withShortcut("Search", "search.palette")}</span>
        <span data-testid="export">{SHORTCUTS["export.pdf"] ?? "none"}</span>
        <FormatBar view={() => undefined} />
        <NavArrows canBack canForward onBack={() => {}} onForward={() => {}} />
      </div>
    ));
    expect(screen.getByTestId("search").textContent).toBe("Search");
    expect(screen.getByTestId("export").textContent).toBe("none");
    expect(screen.getByRole("button", { name: "Bold" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Italic" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Forward" })).toBeInTheDocument();
    for (const text of document.body.textContent ? [document.body.textContent] : []) {
      expect(text).not.toContain("undefined");
      expect(text).not.toContain("()");
    }
    // No empty key or dash-only row in the old sheet either.
    for (const row of shortcutGroups().flatMap((g) => g.rows)) {
      expect(row.keys.every((k) => k === "–" || k.trim() !== ""), row.id).toBe(true);
      expect(row.keys, row.id).not.toEqual(["–"]);
    }
    // The PC menu (and any menu built from appMenuEntries) has no "undefined" text.
    for (const group of appMenuEntries()) {
      if (!("submenu" in group) || !group.submenu) continue;
      for (const item of group.submenu) {
        if ("id" in item) expect(item.shortcut ?? "").not.toBe("undefined");
      }
    }
  });
});
