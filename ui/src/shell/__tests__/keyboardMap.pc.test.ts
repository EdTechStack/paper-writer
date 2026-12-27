/** The keyboard map as Windows and Linux see it (every other test runs as the Mac). */
let store: typeof import("../shortcuts");
let editorKeys: typeof import("~/lib/editorKeys").editorKeys;

beforeAll(async () => {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", "windows");
  store = await import("../shortcuts");
  ({ editorKeys } = await import("~/lib/editorKeys"));
});
afterAll(() => vi.unstubAllEnvs());

const press = (code: string, key: string, mods = "") =>
  store.matchShortcut({
    code,
    key,
    ctrlKey: mods.includes("C"),
    altKey: mods.includes("A"),
    shiftKey: mods.includes("S"),
    metaKey: mods.includes("W"),
    getModifierState: (m: string) => m === "AltGraph" && mods.includes("G"),
  });

describe("keyboard map on a PC", () => {
  it("uses Ctrl for ⌘ and Alt for ⌥⌘", () => {
    expect(press("KeyK", "k", "C")).toBe("search.palette");
    expect(press("KeyN", "N", "CS")).toBe("project.new");
    expect(press("KeyN", "n", "A")).toBe("note.new");
    expect(press("KeyS", "s", "A")).toBe("view.toggle-sidebar");
    expect(press("KeyI", "i", "A")).toBe("view.toggle-inspector");
    expect(press("KeyP", "p", "A")).toBe("view.preview-window");
    expect(press("KeyK", "k", "A")).toBe("help.shortcuts");
    expect(press("ArrowLeft", "ArrowLeft", "A")).toBe("nav.back");
    expect(press("ArrowRight", "ArrowRight", "AS")).toBe("go.file-forward");
    expect(press("F11", "F11")).toBe("view.fullscreen");
  });

  it("leaves plain keys, Ctrl+Alt and the Windows key alone", () => {
    expect(press("KeyK", "k")).toBeUndefined();
    expect(press("KeyK", "k", "CA")).toBeUndefined();
    expect(press("KeyK", "k", "W")).toBeUndefined();
    expect(press("ArrowLeft", "ArrowLeft", "C")).toBeUndefined();
  });

  it("types every AltGr character of a German keyboard", () => {
    const keys: Array<[code: string, char: string]> = [
      ["KeyQ", "@"], ["KeyE", "€"], ["Digit7", "{"], ["Digit8", "["], ["Digit9", "]"], ["Digit0", "}"],
      ["Minus", "\\"], ["BracketRight", "~"], ["IntlBackslash", "|"], ["Digit2", "²"], ["KeyM", "µ"],
    ];
    // Chromium reports AltGr alone or as Ctrl+Alt, depending on the layout.
    for (const [code, char] of keys) for (const mods of ["G", "CA", "CAG"]) expect(press(code, char, mods), `${char} ${mods}`).toBeUndefined();
  });

  it("zooms on US and German keyboards", () => {
    expect(press("Equal", "=", "C")).toBe("view.zoom-in");
    expect(press("Equal", "+", "CS")).toBe("view.zoom-in");
    expect(press("BracketRight", "+", "C")).toBe("view.zoom-in");
    expect(press("Minus", "-", "C")).toBe("view.zoom-out");
    expect(press("Slash", "-", "C")).toBe("view.zoom-out");
    expect(press("Digit0", "0", "C")).toBe("view.zoom-reset");
    expect(press("Minus", "ß", "C")).toBeUndefined();
  });

  it("writes words in the order Ctrl, Alt, Shift", () => {
    expect(store.SHORTCUTS["project.new"]).toBe("Ctrl+Shift+N");
    expect(store.SHORTCUTS["go.file-back"]).toBe("Alt+Shift+←");
    expect(store.SHORTCUTS["view.zoom-in"]).toBe("Ctrl++");
    expect(store.SHORTCUTS["view.zoom-out"]).toBe("Ctrl+-");
    expect(store.KEY_LABELS.prevPaper).toBe("Ctrl+Shift+Tab");
    expect(store.KEY_LABELS.redo).toBe("Ctrl+Y");
    const all = [...Object.values(store.SHORTCUTS), ...Object.values(store.KEY_LABELS)].join(" ");
    expect(all).not.toMatch(/[⌘⌥⇧⌃⌫⎋↩⇥−]|Ctrl\+Alt/);
  });

  it("lists full screen and undo, not Quick Look (16D)", () => {
    const rows = store.shortcutGroups().flatMap((g) => g.rows);
    const keys = (id: string) => rows.find((r) => r.id === id)?.keys;
    expect(keys("view.fullscreen")).toEqual(["F11"]);
    expect(keys("editor.undo-redo")).toEqual(["Ctrl+Z", "Ctrl+Y"]);
    expect(keys("editor.heading")).toEqual(["Alt+1", "–", "Alt+4"]);
    expect(rows.find((r) => r.id === "reader.quick-look")).toMatchObject({ label: "Open paper", keys: ["Enter"] });
  });

  it("clears CodeMirror's keys that would swallow AltGr or Back/Forward", () => {
    const run = () => true;
    const stock = ["Ctrl-Alt-[", "Mod-Alt-g", "Alt-ArrowLeft", "Alt-ArrowUp", "Mod-y"].map((key) => ({ key, run }));
    expect(editorKeys(stock).map((b) => b.key)).toEqual(["Alt-ArrowUp", "Mod-y", "Ctrl-Shift-z"]);
    expect(editorKeys(stock, true)).toEqual(stock);
  });
});
