import { dispatch, matchShortcut, registerAction, setFallbackAction } from "../actions";

// jsdom is not macOS, so the modifier is Ctrl here (⌘ on macOS).
const key = (code: string, extra: Partial<KeyboardEvent> = {}) =>
  ({ code, metaKey: false, ctrlKey: true, shiftKey: false, altKey: false, ...extra }) as KeyboardEvent;

describe("keyboard map", () => {
  it("maps the Issue 1 shortcuts to menu.rs action ids", () => {
    expect(matchShortcut(key("KeyK", { key: "k" }))).toBe("search.palette");
    expect(matchShortcut(key("Comma", { key: "," }))).toBe("settings.open");
    expect(matchShortcut(key("Digit1", { key: "1" }))).toBe("go.library");
    expect(matchShortcut(key("Digit8", { key: "8" }))).toBe("go.export");
    expect(matchShortcut(key("KeyP", { key: "P", shiftKey: true }))).toBe("go.all-projects");
    expect(matchShortcut(key("KeyP", { key: "p", altKey: true }))).toBe("view.preview-window");
    expect(matchShortcut(key("KeyN", { key: "N", shiftKey: true }))).toBe("project.new");
    expect(matchShortcut(key("KeyS", { key: "s" }))).toBe("version.save");
    expect(matchShortcut(key("KeyE", { key: "E", shiftKey: true }))).toBe("export.pdf");
    expect(matchShortcut(key("BracketLeft", { key: "[" }))).toBe("nav.back");
    expect(matchShortcut(key("BracketRight", { key: "]" }))).toBe("nav.forward");
    expect(matchShortcut(key("KeyS", { key: "s", altKey: true }))).toBe("view.toggle-sidebar");
    expect(matchShortcut(key("KeyK", { key: "k", altKey: true }))).toBe("help.shortcuts");
  });
  it("ignores keys without the modifier and unknown combos", () => {
    expect(matchShortcut(key("KeyK", { ctrlKey: false }))).toBeUndefined();
    expect(matchShortcut(key("KeyQ"))).toBeUndefined();
    expect(matchShortcut(key("KeyO", { shiftKey: true }))).toBeUndefined();
  });
  it("maps ⌘P / ⌥⌘P (Issue 2b) next to ⇧⌘P", () => {
    expect(matchShortcut(key("KeyP"))).toBe("go.quick-open");
    expect(matchShortcut(key("KeyP", { altKey: true }))).toBe("view.preview-window");
    expect(matchShortcut(key("KeyP", { shiftKey: true }))).toBe("go.all-projects");
  });
});

describe("file history keys (macOS)", () => {
  const mac = (code: string, extra: Partial<KeyboardEvent> & { target?: EventTarget | null } = {}) =>
    ({ code, metaKey: true, ctrlKey: false, shiftKey: false, altKey: false, ...extra }) as KeyboardEvent;
  let macMatch: typeof matchShortcut;
  beforeAll(async () => {
    vi.resetModules();
    vi.stubGlobal("navigator", { ...navigator, platform: "MacIntel" });
    macMatch = (await import("../actions")).matchShortcut;
    vi.unstubAllGlobals();
  });

  it("⌃⌘← / ⌃⌘→ work everywhere, also in the editor", () => {
    const editor = document.createElement("div");
    editor.className = "cm-editor";
    const content = document.createElement("div");
    editor.appendChild(content);
    expect(macMatch(mac("ArrowLeft", { ctrlKey: true }))).toBe("go.file-back");
    expect(macMatch(mac("ArrowRight", { ctrlKey: true, target: content }))).toBe("go.file-forward");
  });
  it("⌥⌘P is the preview window; ⌃⌥⌘P is not (dev Perf HUD)", () => {
    expect(macMatch(mac("KeyP", { key: "p", altKey: true }))).toBe("view.preview-window");
    expect(macMatch(mac("KeyP", { key: "p", altKey: true, ctrlKey: true }))).toBeUndefined();
  });

  it("⌘← / ⌘→ only outside text fields and the editor", () => {
    const pane = document.createElement("div");
    const input = document.createElement("input");
    const editor = document.createElement("div");
    editor.className = "cm-editor";
    const line = document.createElement("div");
    editor.appendChild(line);
    expect(macMatch(mac("ArrowLeft", { target: pane }))).toBe("go.file-back");
    expect(macMatch(mac("ArrowRight", { target: pane }))).toBe("go.file-forward");
    expect(macMatch(mac("ArrowLeft", { target: input }))).toBeUndefined();
    expect(macMatch(mac("ArrowRight", { target: line }))).toBeUndefined();
    // ⌘[ / ⌘] stay the view navigation.
    expect(macMatch(mac("BracketLeft", { key: "[" }))).toBe("nav.back");
  });
});

describe("dispatch", () => {
  it("runs the latest handler, falls back when none, and unregisters", () => {
    const a = vi.fn();
    const b = vi.fn();
    const fallback = vi.fn();
    setFallbackAction(fallback);
    const offA = registerAction("help.open", a);
    const offB = registerAction("help.open", b);
    dispatch("help.open");
    expect(b).toHaveBeenCalledTimes(1);
    expect(a).not.toHaveBeenCalled();
    offB();
    dispatch("help.open");
    expect(a).toHaveBeenCalledTimes(1);
    offA();
    dispatch("help.open");
    expect(fallback).toHaveBeenCalledWith("help.open");
  });

  it("collapses a keydown and the matching native menu event into one action", () => {
    const h = vi.fn();
    const off = registerAction("project.open", h);
    expect(dispatch("project.open", "key")).toBe(true);
    expect(dispatch("project.open", "menu")).toBe(false);
    expect(h).toHaveBeenCalledTimes(1);
    off();
  });
});
