/** matchCommand must not parse key texts on every key press (point 13). */
describe("matchCommand parse cache", () => {
  it("parses at a store change, not at each key press", async () => {
    vi.resetModules();
    vi.doMock("../keyText", async (original) => {
      const real = await original<typeof import("../keyText")>();
      return { ...real, parseKeyText: vi.fn(real.parseKeyText) };
    });
    try {
      const kt = await import("../keyText");
      const shortcuts = await import("../shortcuts");
      const spy = vi.mocked(kt.parseKeyText);
      shortcuts.resetShortcutsForTests({});
      const afterReset = spy.mock.calls.length;
      const ev = (code: string, key: string, extra: Partial<KeyboardEvent> = {}) =>
        ({ code, key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, ...extra }) as KeyboardEvent;
      for (let i = 0; i < 20; i++) {
        expect(shortcuts.matchCommand(ev("KeyK", "k"), "everywhere")).toBe("search.palette");
        expect(shortcuts.matchCommand(ev("KeyQ", "q", { altKey: true }), "reader")).toBeUndefined();
      }
      expect(spy.mock.calls.length).toBe(afterReset);
      shortcuts.applyShortcuts({ "version.save": ["mod+alt+s"] });
      const afterChange = spy.mock.calls.length;
      expect(afterChange).toBeGreaterThan(afterReset);
      for (let i = 0; i < 20; i++) {
        expect(shortcuts.matchCommand(ev("KeyS", "s", { altKey: true }), "everywhere")).toBe("version.save");
      }
      expect(spy.mock.calls.length).toBe(afterChange);
    } finally {
      vi.doUnmock("../keyText");
    }
  });
});
