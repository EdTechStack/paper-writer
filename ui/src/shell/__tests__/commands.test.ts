import { COMMANDS, COMMAND_BY_ID, type Command } from "../keyboardMap";

const PLACES = ["everywhere", "editor", "notes", "reader", "history"] as const;

const meets = (a: Command["place"], b: Command["place"]) => a === b || a === "everywhere" || b === "everywhere";

describe("COMMANDS", () => {
  it("has unique ids, labels, shorts and valid places", () => {
    const ids = COMMANDS.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const c of COMMANDS) {
      expect(c.label.trim(), c.id).not.toBe("");
      expect(c.short.trim(), c.id).not.toBe("");
      expect(c.short.length, c.id).toBeLessThanOrEqual(12);
      expect(PLACES, c.id).toContain(c.place);
      expect(COMMAND_BY_ID.get(c.id), c.id).toBe(c);
    }
  });

  it("includes every command without a shortcut and the feature keys", () => {
    const byId = (id: string) => COMMAND_BY_ID.get(id);
    for (const id of ["backup.now", "history.compare-last", "history.restore", "app.check-updates", "help.open", "help.typst-basics", "help.latex-basics", "help.report-bug", "help.discussions", "project.import-overleaf", "project.settings", "library.import-zotero"]) {
      expect(byId(id), id).toBeDefined();
      expect(byId(id)?.locked, id).toBeUndefined();
    }
    for (const id of [
      "editor.bold", "editor.italic", "editor.heading-1", "editor.heading-2", "editor.heading-3", "editor.heading-4",
      "editor.figure", "editor.comment", "editor.quick-fix", "editor.spelling", "editor.definition",
      "reader.go-to-page", "reader.note", "reader.quote", "reader.highlight-1", "reader.highlight-2", "reader.highlight-3", "reader.highlight-4",
      "reader.next-paper", "reader.previous-paper", "reading.move-up", "reading.move-down",
      "history.next-change", "history.previous-change",
    ]) {
      expect(byId(id), id).toBeDefined();
      expect(byId(id)?.locked, id).toBeUndefined();
    }
    const all = (c: Command) => Object.values(c.defaults).flat();
    expect(all(byId("backup.now")!)).toEqual([]);
    expect(all(byId("history.compare-last")!)).toEqual([]);
    expect(all(byId("history.restore")!)).toEqual([]);
    expect(all(byId("app.check-updates")!)).toEqual([]);
    expect(all(byId("project.settings")!)).toEqual([]);
  });

  it("uses clear short names on the keyboard picture", () => {
    const short = (id: string) => COMMAND_BY_ID.get(id)?.short;
    expect(short("reader.highlight-1")).toBe("Color 1");
    expect(short("reader.highlight-2")).toBe("Color 2");
    expect(short("reader.highlight-3")).toBe("Color 3");
    expect(short("reader.highlight-4")).toBe("Color 4");
    expect(short("reader.next-paper")).toBe("Next paper");
    expect(short("reader.previous-paper")).toBe("Prev paper");
    expect(short("history.next-change")).toBe("Next change");
    expect(short("history.previous-change")).toBe("Prev change");
    expect(short("editor.definition")).toBe("Definition");
  });

  it("lists the fixed keys as locked, with the names of the boards", () => {
    const locked = COMMANDS.filter((c) => c.locked);
    const labels = locked.map((c) => c.label);
    for (const label of ["Next match", "Undo select", "Find next", "Delete line", "Delete to start", "All matches"]) {
      expect(labels, label).toContain(label);
    }
    expect(COMMAND_BY_ID.get("edit.copy")).toMatchObject({ locked: true, short: "Copy" });
    expect(COMMAND_BY_ID.get("app.quit")).toMatchObject({ locked: true });
    expect(COMMAND_BY_ID.get("cm.next-match")).toMatchObject({ locked: true, place: "editor" });
    expect(COMMANDS.some((c) => c.locked && c.id.startsWith("key."))).toBe(true);
  });

  it("keeps editor and notes apart, while everywhere meets both", async () => {
    const { placesMeet } = await import("../shortcuts");
    expect(placesMeet("editor", "notes")).toBe(false);
    expect(placesMeet("editor", "everywhere")).toBe(true);
    expect(placesMeet("notes", "everywhere")).toBe(true);
    expect(placesMeet("editor", "editor")).toBe(true);
    expect(placesMeet("reader", "history")).toBe(false);
  });

  it("gives every changeable command valid key text and no two meeting defaults", async () => {
    for (const platform of ["mac", "windows", "linux"] as const) {
      vi.resetModules();
      vi.stubEnv("VITE_TW_PLATFORM", platform);
      try {
        const commands = (await import("../keyboardMap")).COMMANDS as readonly Command[];
        const { parseKeyText, writeKeyText } = await import("../keyText");
        const changeable = commands.filter((c) => !c.locked);
        const claimed: Array<{ id: string; place: Command["place"]; key: string }> = [];
        for (const c of changeable) {
          const keys = c.defaults[platform] ?? [];
          for (const text of keys) {
            const combo = parseKeyText(text);
            expect(combo, `${platform} ${c.id} ${text}`).not.toBeNull();
            expect(writeKeyText(combo!), `${platform} ${c.id} ${text}`).toBe(text);
            const clash = claimed.find((x) => x.key === text && x.id !== c.id && meets(x.place, c.place));
            expect(clash, `${platform} ${c.id} ${text} clashes with ${clash?.id}`).toBeUndefined();
            claimed.push({ id: c.id, place: c.place, key: text });
          }
          for (const text of c.outsideText?.[platform] ?? []) {
            expect(parseKeyText(text), `${platform} ${c.id} outside ${text}`).not.toBeNull();
          }
        }
        for (const c of commands) {
          for (const text of [...(c.defaults[platform] ?? []), ...(c.outsideText?.[platform] ?? [])]) {
            expect(parseKeyText(text), `${platform} ${c.id} ${text}`).not.toBeNull();
          }
        }
      } finally {
        vi.unstubAllEnvs();
      }
    }
  });
});
