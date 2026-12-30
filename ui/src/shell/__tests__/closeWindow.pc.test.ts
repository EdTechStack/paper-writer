import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

const close = vi.fn();
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => Promise.resolve({ close }),
}));

let caption: typeof import("../CaptionButtons");
let shortcuts: typeof import("~/shell/shortcuts");
let mockCommands: typeof import("~/ipc/mock").mockCommands;
let clearMocks: typeof import("~/ipc/mock").clearMocks;

beforeAll(async () => {
  vi.resetModules();
  vi.stubEnv("VITE_TW_PLATFORM", "windows");
  ({ mockCommands, clearMocks } = await import("~/ipc/mock"));
  mockCommands({
    shortcuts_get: () => ({}),
    shortcuts_set: () => ({}),
    menu_set_shortcuts: () => null,
  });
  caption = await import("../CaptionButtons");
  shortcuts = await import("~/shell/shortcuts");
});

afterAll(() => {
  clearMocks();
  vi.unstubAllEnvs();
});

function press(init: KeyboardEventInit): KeyboardEvent {
  const e = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  window.dispatchEvent(e);
  return e;
}

describe("small windows on Windows and Linux", () => {
  it("Close Window follows the command map: Ctrl+W is standard, an own key replaces it, no key closes nothing", async () => {
    await caption.closeWindowOnCtrlW();

    const standard = press({ key: "w", code: "KeyW", ctrlKey: true });
    expect(standard.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(close).toHaveBeenCalledTimes(1));

    close.mockClear();
    shortcuts.applyShortcuts({ "window.close": ["alt+w"] });
    const oldKey = press({ key: "w", code: "KeyW", ctrlKey: true });
    expect(oldKey.defaultPrevented).toBe(false);
    expect(close).not.toHaveBeenCalled();
    const ownKey = press({ key: "w", code: "KeyW", altKey: true });
    expect(ownKey.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(close).toHaveBeenCalledTimes(1));

    close.mockClear();
    shortcuts.applyShortcuts({ "window.close": [] });
    expect(press({ key: "w", code: "KeyW", altKey: true }).defaultPrevented).toBe(false);
    expect(press({ key: "w", code: "KeyW", ctrlKey: true }).defaultPrevented).toBe(false);
    expect(press({ key: "w", code: "KeyW", ctrlKey: true, shiftKey: true }).defaultPrevented).toBe(false);
    expect(close).not.toHaveBeenCalled();
    shortcuts.resetShortcutsForTests({});
  });
});
