import type { Platform } from "~/lib/platform";

describe("own standard keys are accepted", () => {
  afterEach(() => vi.unstubAllEnvs());

  for (const platform of ["mac", "windows", "linux"] as const) {
    it(`${platform}: checkKeys is ok and usedBy ignores the command itself`, async () => {
      vi.resetModules();
      vi.stubEnv("VITE_TW_PLATFORM", platform);
      const { COMMANDS } = await import("../keyboardMap");
      const { checkKeys, usedBy, resetShortcutsForTests } = await import("../shortcuts");
      resetShortcutsForTests({});
      for (const cmd of COMMANDS) {
        if (cmd.locked) continue;
        const defaults = cmd.defaults[platform as Platform] ?? [];
        const check = checkKeys(cmd.id, defaults);
        expect(check, `${platform} ${cmd.id} ${JSON.stringify(defaults)}`).toMatchObject({ ok: true });
        expect(usedBy(defaults, cmd.place, cmd.id), `${platform} ${cmd.id} usedBy`).toBeUndefined();
      }
    });
  }
});
