import { dispatch, installKeyboard, matchShortcut, registerAction, setFallbackAction } from "../actions";
import { applyShortcuts, resetShortcutsForTests } from "../shortcuts";

const key = (code: string, extra: Partial<KeyboardEvent> = {}) =>
  ({ code, metaKey: true, ctrlKey: false, shiftKey: false, altKey: false, ...extra }) as KeyboardEvent;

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
    expect(matchShortcut(key("KeyK", { metaKey: false }))).toBeUndefined();
    expect(matchShortcut(key("KeyQ"))).toBeUndefined();
    expect(matchShortcut(key("KeyO", { shiftKey: true }))).toBeUndefined();
  });
  it("maps ⌘P / ⌥⌘P (Issue 2b) next to ⇧⌘P", () => {
    expect(matchShortcut(key("KeyP"))).toBe("go.quick-open");
    expect(matchShortcut(key("KeyP", { altKey: true }))).toBe("view.preview-window");
    expect(matchShortcut(key("KeyP", { shiftKey: true }))).toBe("go.all-projects");
  });
});

describe("file history keys", () => {
  const mac = (code: string, extra: Partial<KeyboardEvent> & { target?: EventTarget | null } = {}) =>
    ({ code, metaKey: true, ctrlKey: false, shiftKey: false, altKey: false, ...extra }) as KeyboardEvent;
  it("⌃⌘← / ⌃⌘→ work everywhere, also in the editor", () => {
    const editor = document.createElement("div");
    editor.className = "cm-editor";
    const content = document.createElement("div");
    editor.appendChild(content);
    expect(matchShortcut(mac("ArrowLeft", { ctrlKey: true }))).toBe("go.file-back");
    expect(matchShortcut(mac("ArrowRight", { ctrlKey: true, target: content }))).toBe("go.file-forward");
  });
  it("⌥⌘P is the preview window; ⌃⌥⌘P is not (dev Perf HUD)", () => {
    expect(matchShortcut(mac("KeyP", { key: "p", altKey: true }))).toBe("view.preview-window");
    expect(matchShortcut(mac("KeyP", { key: "p", altKey: true, ctrlKey: true }))).toBeUndefined();
  });
  it("an own ⌃⌘P preview-window shortcut works; only an extra ⌃ is refused", () => {
    applyShortcuts({ "view.preview-window": ["ctrl+mod+p"] });
    try {
      expect(matchShortcut(mac("KeyP", { key: "p", ctrlKey: true }))).toBe("view.preview-window");
      // Extra ⌃ is still refused on a shortcut that has no ⌃ (the Perf HUD).
      expect(matchShortcut({ code: "KeyK", key: "k", metaKey: true, ctrlKey: true, altKey: false, shiftKey: false })).toBeUndefined();
    } finally {
      resetShortcutsForTests({});
    }
  });

  it("⌘← / ⌘→ only outside text fields and the editor", () => {
    const pane = document.createElement("div");
    const input = document.createElement("input");
    const editor = document.createElement("div");
    editor.className = "cm-editor";
    const line = document.createElement("div");
    editor.appendChild(line);
    expect(matchShortcut(mac("ArrowLeft", { target: pane }))).toBe("go.file-back");
    expect(matchShortcut(mac("ArrowRight", { target: pane }))).toBe("go.file-forward");
    expect(matchShortcut(mac("ArrowLeft", { target: input }))).toBeUndefined();
    expect(matchShortcut(mac("ArrowRight", { target: line }))).toBeUndefined();
    // ⌘[ / ⌘] stay the view navigation.
    expect(matchShortcut(mac("BracketLeft", { key: "[" }))).toBe("nav.back");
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


describe("installKeyboard", () => {
  afterEach(() => resetShortcutsForTests({}));

  it("ignores handled events and gives one key one effect, following changes and resets", () => {
    const h = vi.fn();
    const off = registerAction("search.palette", h);
    let swallow = false;
    const capture = (e: KeyboardEvent) => {
      if (swallow) e.preventDefault();
    };
    window.addEventListener("keydown", capture, true);
    const cleanup = installKeyboard();
    try {
      // Default ⌘K runs once and is marked handled.
      const first = new KeyboardEvent("keydown", { code: "KeyK", key: "k", metaKey: true, bubbles: true, cancelable: true });
      window.dispatchEvent(first);
      expect(h).toHaveBeenCalledTimes(1);
      expect(first.defaultPrevented).toBe(true);

      // Already handled (the editor used the key): the app does nothing.
      swallow = true;
      window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyK", key: "k", metaKey: true, bubbles: true, cancelable: true }));
      expect(h).toHaveBeenCalledTimes(1);
      swallow = false;

      // New key runs once; the old key does nothing.
      applyShortcuts({ "search.palette": ["mod+e"] });
      window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyK", key: "k", metaKey: true, bubbles: true, cancelable: true }));
      expect(h).toHaveBeenCalledTimes(1);
      window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyE", key: "e", metaKey: true, bubbles: true, cancelable: true }));
      expect(h).toHaveBeenCalledTimes(2);

      // Reset brings the old key back.
      applyShortcuts({});
      window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyK", key: "k", metaKey: true, bubbles: true, cancelable: true }));
      expect(h).toHaveBeenCalledTimes(3);
    } finally {
      cleanup();
      off();
      window.removeEventListener("keydown", capture, true);
    }
  });
});
