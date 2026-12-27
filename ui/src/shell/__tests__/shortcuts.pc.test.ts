import { clearMocks, mockCommands } from "~/ipc/mock";

type Shortcuts = typeof import("../shortcuts");

async function load(platform: "windows" | "linux"): Promise<Shortcuts> {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", platform);
  mockCommands({ shortcuts_set: () => ({}), menu_set_shortcuts: () => null });
  const m = await import("../shortcuts");
  m.resetShortcutsForTests({});
  return m;
}

const ALTGR_CHARS: Array<[string, string]> = [
  ["KeyQ", "@"], ["KeyE", "€"], ["Digit7", "{"], ["Digit8", "["], ["Digit9", "]"], ["Digit0", "}"],
  ["Minus", "\\"], ["BracketRight", "~"], ["IntlBackslash", "|"],
];

describe("shortcuts on Windows and Linux", () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    clearMocks();
  });

  for (const platform of ["windows", "linux"] as const) {
    it(`never matches an AltGr character and refuses it in checkKeys (${platform})`, async () => {
      const m = await load(platform);
      for (const [code, char] of ALTGR_CHARS) {
        for (const mods of ["CA", "G", "CAG"]) {
          const event = {
            code,
            key: char,
            metaKey: false,
            ctrlKey: mods.includes("C"),
            altKey: mods.includes("A"),
            shiftKey: false,
            getModifierState: (key: string) => key === "AltGraph" && mods.includes("G"),
          } as unknown as KeyboardEvent;
          expect(m.matchCommand(event, "reader"), `${char} ${mods}`).toBeUndefined();
          expect(m.matchCommand(event, "history"), `${char} ${mods}`).toBeUndefined();
          expect(m.matchCommand(event, "editor"), `${char} ${mods}`).toBeUndefined();
          expect(m.matchShortcut(event), `${char} ${mods}`).toBeUndefined();
        }
        // Typing the character alone (no modifiers) is refused as AltGr too.
        expect(m.checkKeys("reader.quote", char), char).toMatchObject({ ok: false, reason: "altgr" });
        expect(m.checkKeys("export.pdf", char), char).toMatchObject({ ok: false, reason: "altgr" });
      }
      // Ctrl+Alt is AltGr: never a shortcut.
      expect(m.checkKeys("export.pdf", "mod+alt+q")).toMatchObject({ ok: false, reason: "altgr" });
      expect(m.checkKeys("editor.bold", "mod+alt+e")).toMatchObject({ ok: false, reason: "altgr" });
      // A plain key works outside text, F keys work everywhere.
      expect(m.checkKeys("reader.note", "n")).toMatchObject({ ok: true });
      expect(m.checkKeys("history.next-change", "j")).toMatchObject({ ok: true });
      expect(m.checkKeys("export.pdf", "f7")).toMatchObject({ ok: true });
      expect(m.checkKeys("export.pdf", "e")).toMatchObject({ ok: false, reason: "plain-letter" });
    });
  }

  it("uses Ctrl for mod and writes PC labels", async () => {
    const m = await load("windows");
    expect(m.SHORTCUTS["project.new"]).toBe("Ctrl+Shift+N");
    expect(m.SHORTCUTS["go.file-back"]).toBe("Alt+Shift+←");
    expect(m.SHORTCUTS["view.zoom-in"]).toBe("Ctrl++");
    expect(m.KEY_LABELS.prevPaper).toBe("Ctrl+Shift+Tab");
    expect(m.KEY_LABELS.redo).toBe("Ctrl+Y");
    const all = [...Object.values(m.SHORTCUTS).filter((x): x is string => !!x), ...Object.values(m.KEY_LABELS)].join(" ");
    expect(all).not.toMatch(/[⌘⌥⇧⌃⌫⎋↩⇥−]|Ctrl\+Alt/);
    expect(m.matchCommand({ code: "KeyN", key: "N", ctrlKey: true, shiftKey: true, altKey: false, metaKey: false } as KeyboardEvent, "everywhere")).toBe("project.new");
  });
});
