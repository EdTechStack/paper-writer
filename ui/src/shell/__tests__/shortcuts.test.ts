import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { dispatch, registerAction } from "../actions";
import { COMMAND_BY_ID, COMMANDS, type Command } from "../keyboardMap";
import { keyTextOf, parseKeyText, setLayoutKeys } from "../keyText";
import {
  applyShortcuts,
  changedShortcuts,
  checkKeys,
  isDisplaced,
  KEY_LABELS,
  matchCommand,
  matchShortcut,
  pauseShortcuts,
  resetAllShortcuts,
  resetShortcut,
  resetShortcutsForTests,
  setShortcut,
  SHORTCUTS,
  shortcutsPaused,
  usedBy,
  usedByAll,
  withShortcut,
} from "../shortcuts";

type Calls = { set: Array<Record<string, string[] | null>>; menu: Array<Array<{ id: string; keys: string | null }>> };
let calls: Calls;

function install(changes: Partial<Record<string, () => unknown>> = {}) {
  mockCommands({
    shortcuts_set: (args) => {
      calls.set.push(args.changes as Record<string, string[] | null>);
      return {};
    },
    menu_set_shortcuts: (args) => {
      calls.menu.push(args.items as Array<{ id: string; keys: string | null }>);
      return null;
    },
    shortcuts_get: () => ({}),
    ...changes,
  });
}

/** A synthetic keydown for key text on a US keyboard (letters, signs, digits, F keys). */
function eventFor(text: string, extra: Partial<KeyboardEvent> = {}): KeyboardEvent {
  const combo = parseKeyText(text)!;
  const isMac = !("ctrlKey" in extra) || extra.metaKey !== undefined;
  const key =
    combo.key && /^[a-z]$/.test(combo.key) && combo.shift
      ? combo.key.toUpperCase()
      : combo.key ??
        (combo.code?.startsWith("Digit")
          ? combo.code.slice(5)
          : combo.code === "Space"
            ? " "
            : (combo.code ?? ""));
  const code =
    combo.code ??
    ({ "[": "BracketLeft", "]": "BracketRight", "+": "Equal", "=": "Equal", "-": "Minus", ",": "Comma", "/": "Slash", ".": "Period", ";": "Semicolon", "\\": "Backslash" } as Record<string, string>)[combo.key ?? ""] ??
    "";
  return {
    key,
    code,
    metaKey: isMac && !combo.bare,
    ctrlKey: isMac ? combo.ctrl === true : !combo.bare,
    altKey: !!combo.alt,
    shiftKey: !!combo.shift,
    ...extra,
  } as KeyboardEvent;
}

const tick = () => new Promise((r) => setTimeout(r, 0));
const changeable = COMMANDS.filter((c) => !c.locked);

beforeEach(() => {
  calls = { set: [], menu: [] };
  install();
  resetShortcutsForTests({});
  calls.set.length = 0;
  calls.menu.length = 0;
});
afterEach(() => clearMocks());

describe("shortcuts store", () => {
  it("starts with every standard label, and no label for commands without a key", () => {
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(SHORTCUTS["backup.now"]).toBeUndefined();
    expect(SHORTCUTS["view.zoom-in"]).toBe("⌘+");
    expect(SHORTCUTS["go.file-back"]).toBe("⌃⌘← / ⌘←");
    expect(KEY_LABELS.bold).toBe("⌘B");
    expect(KEY_LABELS.nextPaper).toBe("⌃⇥");
    expect(withShortcut("Search", "search.palette")).toBe("Search (⌘K)");
    expect(withShortcut("Back up now", "backup.now")).toBe("Back up now");
  });

  it("changes optimistically, sends shortcuts_set, follows the Mac menu and resets", async () => {
    const p = setShortcut("export.pdf", "mod+e");
    // Optimistic: visible before the backend answers.
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(changedShortcuts()).toEqual({ "export.pdf": ["mod+e"] });
    expect(matchCommand(eventFor("mod+e"), "everywhere")).toBe("export.pdf");
    expect(matchCommand(eventFor("shift+mod+e"), "everywhere")).toBeUndefined();
    await p;
    expect(calls.set).toEqual([{ "export.pdf": ["mod+e"] }]);
    const menu = calls.menu.at(-1)!;
    expect(menu.find((x) => x.id === "export.pdf")).toEqual({ id: "export.pdf", keys: "mod+e" });

    await resetShortcut("export.pdf");
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(changedShortcuts()).toEqual({});
    expect(matchCommand(eventFor("mod+e"), "everywhere")).toBeUndefined();
    expect(matchCommand(eventFor("shift+mod+e"), "everywhere")).toBe("export.pdf");
    expect(calls.set.at(-1)).toEqual({ "export.pdf": null });
    expect(calls.menu.at(-1)!.find((x) => x.id === "export.pdf")).toEqual({ id: "export.pdf", keys: "mod+shift+e" });
  });

  it("reset all sends null for every changed command and restores all", async () => {
    await setShortcut("export.pdf", ["mod+e"]);
    await setShortcut("version.save", ["mod+alt+s"]);
    await setShortcut("reader.note", []);
    expect(SHORTCUTS["reader.note"]).toBeUndefined();
    expect(changedShortcuts()).toEqual({ "export.pdf": ["mod+e"], "version.save": ["mod+alt+s"], "reader.note": [] });
    await resetAllShortcuts();
    expect(changedShortcuts()).toEqual({});
    expect(calls.set.at(-1)).toEqual({ "export.pdf": null, "version.save": null, "reader.note": null });
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(SHORTCUTS["reader.note"]).toBe("N");
  });

  it("rolls back an optimistic change when shortcuts_set fails", async () => {
    install({
      shortcuts_set: () => {
        throw { kind: "Internal", message: "no disk", detail: null };
      },
    });
    const r = await setShortcut("export.pdf", "mod+e");
    expect(r.ok).toBe(false);
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(changedShortcuts()).toEqual({});
    expect(matchCommand(eventFor("shift+mod+e"), "everywhere")).toBe("export.pdf");
  });

  it("rolls back only the ids of the failed call, keeping a change made in between", async () => {
    let rejectFirst: ((e: unknown) => void) | undefined;
    let n = 0;
    install({
      shortcuts_set: () => {
        n++;
        if (n === 1) return new Promise((_, reject) => { rejectFirst = reject; });
        return {};
      },
    });
    const p1 = setShortcut("export.pdf", "mod+e");
    const p2 = setShortcut("version.save", "mod+alt+s");
    await p2;
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘S");
    rejectFirst!({ kind: "Internal", message: "no disk", detail: null });
    expect((await p1).ok).toBe(false);
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘S");
    expect(changedShortcuts()).toEqual({ "version.save": ["mod+alt+s"] });
  });

  it("reset all failure puts back only the ids of that call", async () => {
    await setShortcut("version.save", "mod+alt+s");
    let rejectCall: ((e: unknown) => void) | undefined;
    let n = 0;
    install({
      shortcuts_set: () => {
        n++;
        if (n === 1) return new Promise((_, reject) => { rejectCall = reject; });
        return {};
      },
    });
    const p1 = resetAllShortcuts();
    const p2 = setShortcut("export.pdf", "mod+e");
    await p2;
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    rejectCall!({ kind: "Internal", message: "no disk", detail: null });
    expect((await p1).ok).toBe(false);
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘S");
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(changedShortcuts()).toEqual({ "version.save": ["mod+alt+s"], "export.pdf": ["mod+e"] });
  });

  it("wins for the user's choice and marks a displaced standard key", async () => {
    // Assign ⌘B (editor.bold) to editor.italic: the user's choice wins.
    await setShortcut("editor.italic", "mod+b");
    expect(SHORTCUTS["editor.italic"]).toBe("⌘B");
    expect(SHORTCUTS["editor.bold"]).toBeUndefined();
    expect(isDisplaced("editor.bold")).toBe(true);
    expect(matchCommand(eventFor("mod+b"), "editor")).toBe("editor.italic");
    await resetShortcut("editor.italic");
    expect(SHORTCUTS["editor.bold"]).toBe("⌘B");
    expect(isDisplaced("editor.bold")).toBe(false);
    expect(matchCommand(eventFor("mod+b"), "editor")).toBe("editor.bold");
  });

  it("takes the user's changes from settings://shortcuts in every window", async () => {
    const { installShortcutEvents } = await import("../shortcuts");
    installShortcutEvents();
    await tick();
    await emit("settings://shortcuts", { shortcuts: { "export.pdf": ["mod+e"] } });
    await tick();
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(matchCommand(eventFor("mod+e"), "everywhere")).toBe("export.pdf");
    applyShortcuts({});
    expect(SHORTCUTS["export.pdf"]).toBe("⇧⌘E");
  });

  it("labels every changeable command, runs it with a free key, old key does nothing, reset restores", async () => {
    const free = "mod+alt+f9";
    for (const cmd of changeable) {
      const oldKeys = [...(cmd.defaults.mac ?? [])];
      const oldLabel = SHORTCUTS[cmd.id];
      const oldEvents = oldKeys.map((k) => eventFor(k));
      expect(oldEvents.every((e) => matchCommand(e, cmd.place) !== cmd.id || oldKeys.length > 0)).toBe(true);

      const check = checkKeys(cmd.id, free);
      expect(check.ok, `${cmd.id}: ${JSON.stringify(check)}`).toBe(true);
      expect(usedBy(free, cmd.place, cmd.id), cmd.id).toBeUndefined();

      await setShortcut(cmd.id, free);
      expect(SHORTCUTS[cmd.id], cmd.id).toBe("⌥⌘F9");
      expect(matchCommand(eventFor(free), cmd.place), cmd.id).toBe(cmd.id);
      for (const e of oldEvents) expect(matchCommand(e, cmd.place), `${cmd.id} old key`).not.toBe(cmd.id);

      await resetShortcut(cmd.id);
      expect(SHORTCUTS[cmd.id], cmd.id).toBe(oldLabel);
      if (oldKeys.length) expect(matchCommand(eventFor(oldKeys[0]!), cmd.place), cmd.id).toBe(cmd.id);
      else expect(SHORTCUTS[cmd.id], cmd.id).toBeUndefined();
    }
  });

  it("keeps every other setting and good entry of a broken [shortcuts] table", () => {
    applyShortcuts({
      "export.pdf": ["mod+e"],
      "version.save": "not a list" as unknown as string[],
      "go.reading": ["not+a+key"],
      "future.command": ["mod+j"],
      "note.new": 7 as unknown as string[],
      "search.palette": [],
    });
    expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
    expect(SHORTCUTS["search.palette"]).toBeUndefined();
    expect(SHORTCUTS["version.save"]).toBe("⌘S");
    expect(SHORTCUTS["go.reading"]).toBe("⌘2");
    expect(SHORTCUTS["note.new"]).toBe("⌥⌘N");
    expect(matchCommand(eventFor("mod+e"), "everywhere")).toBe("export.pdf");
    expect(matchCommand(eventFor("mod+j"), "everywhere")).toBeUndefined();
  });
});

describe("every command through matchCommand and dispatch", () => {
  it("runs every changeable command once through matchCommand and dispatch, old key does nothing, reset restores", async () => {
    const free = "mod+alt+f9";
    for (const cmd of changeable) {
      const oldKey = (cmd.defaults.mac ?? [])[0];
      const oldEvent = oldKey ? eventFor(oldKey) : undefined;
      const oldLabel = SHORTCUTS[cmd.id];
      await setShortcut(cmd.id, free);
      const newEvent = eventFor(free);
      expect(matchCommand(newEvent, cmd.place), cmd.id).toBe(cmd.id);
      if (oldEvent) expect(matchCommand(oldEvent, cmd.place), `${cmd.id} old key`).not.toBe(cmd.id);
      let calls = 0;
      const off = registerAction(cmd.id as never, () => {
        calls++;
      });
      const id = matchCommand(newEvent, cmd.place);
      expect(id, cmd.id).toBe(cmd.id);
      dispatch(id!);
      expect(calls, `${cmd.id} dispatched once`).toBe(1);
      if (oldEvent) {
        const oldId = matchCommand(oldEvent, cmd.place);
        if (oldId) dispatch(oldId);
        expect(calls, `${cmd.id} old key dispatched nothing`).toBe(1);
      }
      await resetShortcut(cmd.id);
      expect(SHORTCUTS[cmd.id], `${cmd.id} reset label`).toBe(oldLabel);
      if (oldEvent) {
        expect(matchCommand(oldEvent, cmd.place), `${cmd.id} old key after reset`).toBe(cmd.id);
        const idAfter = matchCommand(oldEvent, cmd.place);
        if (idAfter) dispatch(idAfter);
        expect(calls, `${cmd.id} old key ran after reset`).toBe(2);
      }
      off();
    }
  });
});

describe("menu calls", () => {
  it("main window sends the whole menu once per different list", () => {
    const count = COMMANDS.filter((c) => !c.locked).length;
    calls.menu.length = 0;
    applyShortcuts({ "export.pdf": ["mod+e"] });
    expect(calls.menu).toHaveLength(1);
    expect(calls.menu[0]).toHaveLength(count);
    expect(calls.menu[0]!.find((x) => x.id === "export.pdf")).toEqual({ id: "export.pdf", keys: "mod+e" });
    expect(calls.menu[0]!.find((x) => x.id === "backup.now")).toEqual({ id: "backup.now", keys: null });
    // Same list again: nothing sent.
    applyShortcuts({ "export.pdf": ["mod+e"] });
    expect(calls.menu).toHaveLength(1);
    // Changed list: sent.
    applyShortcuts({ "export.pdf": ["mod+alt+e"] });
    expect(calls.menu).toHaveLength(2);
    expect(calls.menu[1]!.find((x) => x.id === "export.pdf")).toEqual({ id: "export.pdf", keys: "mod+alt+e" });
  });

  it("Preview and Notes windows follow changes but never send menu keys", () => {
    const oldUrl = location.pathname + location.search + location.hash;
    try {
      calls.menu.length = 0;
      history.replaceState(null, "", "/#notes-window=PROJECT");
      applyShortcuts({ "export.pdf": ["mod+e"] });
      expect(SHORTCUTS["export.pdf"]).toBe("⌘E");
      expect(calls.menu).toHaveLength(0);
      history.replaceState(null, "", "/#preview-window=PROJECT");
      applyShortcuts({ "export.pdf": ["mod+shift+e"] });
      expect(calls.menu).toHaveLength(0);
    } finally {
      history.replaceState(null, "", oldUrl);
    }
    applyShortcuts({ "export.pdf": ["mod+alt+e"] });
    expect(calls.menu).toHaveLength(1);
  });
});

describe("one key, one command", () => {
  it("takes a key the user gave another command in the same shortcuts_set call", async () => {
    await setShortcut("version.save", "mod+alt+v");
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘V");
    calls.set.length = 0;
    await setShortcut("export.pdf", "mod+alt+v");
    expect(calls.set).toHaveLength(1);
    expect(calls.set[0]).toEqual({ "export.pdf": ["mod+alt+v"], "version.save": [] });
    expect(SHORTCUTS["export.pdf"]).toBe("⌥⌘V");
    expect(SHORTCUTS["version.save"]).toBeUndefined();
    expect(matchCommand(eventFor("mod+alt+v"), "everywhere")).toBe("export.pdf");
  });

  it("keeps the other keys of a user-given command and stores only the remaining ones", async () => {
    applyShortcuts({ "version.save": ["mod+alt+v", "mod+alt+w"] });
    calls.set.length = 0;
    await setShortcut("export.pdf", "mod+alt+v");
    expect(calls.set[0]).toEqual({ "export.pdf": ["mod+alt+v"], "version.save": ["mod+alt+w"] });
    expect(SHORTCUTS["version.save"]).toBe("⌥⌘W");
    expect(matchCommand(eventFor("mod+alt+w"), "everywhere")).toBe("version.save");
    expect(matchCommand(eventFor("mod+alt+v"), "everywhere")).toBe("export.pdf");
  });

  it("the saved file with two commands on one key keeps the first in COMMANDS order", () => {
    // export.pdf comes before version.save in COMMANDS; the file order does not matter.
    applyShortcuts({ "version.save": ["mod+alt+v"], "export.pdf": ["mod+alt+v"] });
    expect(SHORTCUTS["export.pdf"]).toBe("⌥⌘V");
    expect(SHORTCUTS["version.save"]).toBeUndefined();
    expect(matchCommand(eventFor("mod+alt+v"), "everywhere")).toBe("export.pdf");
    expect(usedBy("mod+alt+v", "everywhere")?.id).toBe("export.pdf");
  });

  it("a standard key taken by setShortcut stays displaced and comes back on reset", async () => {
    calls.set.length = 0;
    await setShortcut("export.pdf", "mod+k");
    expect(calls.set[0]).toEqual({ "export.pdf": ["mod+k"] });
    expect(SHORTCUTS["search.palette"]).toBeUndefined();
    expect(isDisplaced("search.palette")).toBe(true);
    expect(matchCommand(eventFor("mod+k"), "everywhere")).toBe("export.pdf");
    await resetShortcut("export.pdf");
    expect(SHORTCUTS["search.palette"]).toBe("⌘K");
    expect(isDisplaced("search.palette")).toBe(false);
  });
});

describe("matchCommand", () => {
  it("matches by place: everywhere meets all, editor and notes stay apart", () => {
    // ⌘B is Bold in the editor; no notes command uses it, and nothing global.
    expect(matchCommand(eventFor("mod+b"), "editor")).toBe("editor.bold");
    expect(matchCommand(eventFor("mod+b"), "notes")).toBeUndefined();
    expect(matchCommand(eventFor("mod+b"), "everywhere")).toBeUndefined();
    // ⌘K is everywhere, so it works in every place.
    for (const place of ["everywhere", "editor", "notes", "reader", "history"] as const) {
      expect(matchCommand(eventFor("mod+k"), place), place).toBe("search.palette");
    }
    // Bare reader keys only work in the reader.
    expect(matchCommand(eventFor("g"), "reader")).toBe("reader.go-to-page");
    expect(matchCommand(eventFor("g"), "history")).toBeUndefined();
    expect(matchCommand(eventFor("g"), "everywhere")).toBeUndefined();
    // The editor's bare F12 stays in the editor.
    expect(matchCommand(eventFor("f12"), "editor")).toBe("editor.definition");
    expect(matchCommand(eventFor("f12"), "reader")).toBeUndefined();
  });

  it("ignores an event already handled (defaultPrevented)", () => {
    expect(matchCommand(eventFor("mod+k", { defaultPrevented: true } as Partial<KeyboardEvent>), "everywhere")).toBeUndefined();
  });
});


describe("⌘ with Shift: the Mac reports the sign without Shift", () => {
  const ev = (code: string, key: string, extra: Partial<KeyboardEvent> = {}) =>
    ({ code, key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: true, ...extra }) as KeyboardEvent;
  const GERMAN = [
    { code: "Digit7", label: "7", shifted: "/" },
    { code: "Comma", label: ",", shifted: ";" },
    { code: "KeyE", label: "e", shifted: "E" },
  ];
  afterEach(() => setLayoutKeys([]));

  it("German: ⌘/ and ⌘; run their command, and the recorder reads the same sign", () => {
    setLayoutKeys(GERMAN);
    expect(matchCommand(ev("Digit7", "7"), "editor")).toBe("editor.comment");
    expect(keyTextOf(ev("Digit7", "7"))).toBe("mod+/");
    // ⌘; is ⇧⌘, here: it must not open Settings (⌘,).
    expect(matchCommand(ev("Comma", ","), "editor")).toBe("editor.spelling");
    expect(matchCommand(ev("Comma", ",", { shiftKey: false }), "editor")).toBe("settings.open");
    expect(matchCommand(ev("Digit7", "7", { shiftKey: false }), "everywhere")).toBe("go.history");
    expect(keyTextOf(ev("KeyE", "e"))).toBe("mod+shift+e");
  });

  it("keeps the event's sign when the layout is unknown, old, or Shift is already in it", () => {
    expect(keyTextOf(ev("Digit7", "/"))).toBe("mod+/");
    setLayoutKeys(GERMAN);
    expect(keyTextOf(ev("Digit7", "/"))).toBe("mod+/");
    expect(keyTextOf(ev("Comma", "<"))).toBe("mod+<");
  });
});

describe("letters follow the printed sign, physical code only when no Latin letter", () => {
  const ev = (code: string, key: string, extra: Partial<KeyboardEvent> = {}) =>
    ({ code, key, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, ...extra }) as KeyboardEvent;

  it("QWERTZ: ⌘Z prints z on KeyY, so a user mod+y does not catch it", () => {
    applyShortcuts({ "version.save": ["mod+y"] });
    expect(matchCommand(ev("KeyY", "z"), "everywhere")).toBeUndefined();
    expect(matchCommand(ev("KeyZ", "y"), "everywhere")).toBe("version.save");
  });

  it("AZERTY: ⌘Z prints z on KeyW, so Close window (⌘W) does not run", () => {
    expect(matchCommand(ev("KeyW", "z"), "everywhere")).toBeUndefined();
    // The printed w on AZERTY (physical KeyZ) still closes the window.
    expect(matchCommand(ev("KeyZ", "w"), "everywhere")).toBe("window.close");
  });

  it("Dvorak: the printed letter decides, not the physical letter key", () => {
    applyShortcuts({ "backup.now": ["mod+u"] });
    // Dvorak KeyU prints g.
    expect(matchCommand(ev("KeyU", "g"), "everywhere")).toBeUndefined();
    // Dvorak KeyF prints u.
    expect(matchCommand(ev("KeyF", "u"), "everywhere")).toBe("backup.now");
    // Dvorak KeyY prints f: Find still matches by the printed f.
    expect(matchCommand(ev("KeyY", "f"), "everywhere")).toBe("search.contextual");
  });

  it("Cyrillic layout falls back to the physical letter key", () => {
    expect(matchCommand(ev("KeyK", "л"), "everywhere")).toBe("search.palette");
    expect(matchCommand(ev("KeyE", "У", { shiftKey: true }), "everywhere")).toBe("export.pdf");
  });
});

describe("usedBy", () => {
  it("finds the command in a meeting place only", () => {
    expect(usedBy("mod+k", "everywhere")?.id).toBe("search.palette");
    expect(usedBy("mod+k", "reader")?.id).toBe("search.palette");
    expect(usedBy("mod+b", "editor")?.id).toBe("editor.bold");
    expect(usedBy("mod+b", "notes")).toBeUndefined();
    expect(usedBy("g", "reader")?.id).toBe("reader.go-to-page");
    expect(usedBy("g", "history")).toBeUndefined();
    expect(usedBy("mod+e", "everywhere")).toBeUndefined();
  });
});

describe("usedByAll", () => {
  it("lists every command that uses the key in a meeting place, in COMMANDS order", () => {
    applyShortcuts({ "editor.bold": ["mod+alt+p"], "reader.note": ["mod+alt+p"] });
    expect(usedByAll("mod+alt+p", "everywhere").map((c) => c.id)).toEqual(["editor.bold", "reader.note"]);
    expect(usedByAll("mod+alt+p", "editor").map((c) => c.id)).toEqual(["editor.bold"]);
    expect(usedByAll("mod+alt+p", "history")).toEqual([]);
    expect(usedBy("mod+alt+p", "everywhere")?.id).toBe("editor.bold");
  });
});

describe("checkKeys", () => {
  it("refuses system and locked keys with their reason", () => {
    expect(checkKeys("export.pdf", "mod+c")).toMatchObject({ ok: false, reason: "system-key" });
    expect(checkKeys("export.pdf", "mod+q")).toMatchObject({ ok: false, reason: "system-key" });
    expect(checkKeys("editor.bold", "mod+d")).toMatchObject({ ok: false, reason: "locked-key" });
    expect(checkKeys("editor.bold", "enter")).toMatchObject({ ok: false, reason: "locked-key" });
    expect(checkKeys("edit.copy", "mod+c")).toMatchObject({ ok: false, reason: "locked-key" });
  });

  it("refuses a plain letter for a text command, but allows it outside text and allows F1–F12", () => {
    expect(checkKeys("export.pdf", "e")).toMatchObject({ ok: false, reason: "plain-letter" });
    expect(checkKeys("editor.bold", "b")).toMatchObject({ ok: false, reason: "plain-letter" });
    expect(checkKeys("notes.italic", "shift+i")).toMatchObject({ ok: false, reason: "unknown-command" });
    expect(checkKeys("reader.note", "n")).toMatchObject({ ok: true });
    expect(checkKeys("history.next-change", "j")).toMatchObject({ ok: true });
    for (let i = 1; i <= 12; i++) {
      if (i === 3) expect(checkKeys("export.pdf", "f3")).toMatchObject({ ok: false, reason: "locked-key" });
      else expect(checkKeys("export.pdf", `f${i}`), `f${i}`).toMatchObject({ ok: true });
    }
  });

  it("refuses Alt+typing key on the Mac in the editor and everywhere", () => {
    expect(checkKeys("editor.bold", "alt+e")).toMatchObject({ ok: false, reason: "alt-editor" });
    expect(checkKeys("export.pdf", "alt+l")).toMatchObject({ ok: false, reason: "alt-editor" });
    expect(checkKeys("version.save", "alt+5")).toMatchObject({ ok: false, reason: "alt-editor" });
    expect(checkKeys("export.pdf", "alt+space")).toMatchObject({ ok: false, reason: "alt-editor" });
    expect(checkKeys("reader.note", "alt+e")).toMatchObject({ ok: true });
    expect(checkKeys("editor.bold", "mod+alt+e")).toMatchObject({ ok: true });
    // Named keys that type nothing are only refused by locked keys.
    expect(checkKeys("export.pdf", "alt+f5")).toMatchObject({ ok: true });
    expect(checkKeys("export.pdf", "alt+home")).toMatchObject({ ok: true });
    expect(checkKeys("export.pdf", "alt+left")).toMatchObject({ ok: false, reason: "locked-key" });
  });

  it("accepts a free key and reads [] as remove", () => {
    expect(checkKeys("export.pdf", "mod+alt+e")).toEqual({ ok: true, keys: ["mod+alt+e"] });
    expect(checkKeys("export.pdf", [])).toEqual({ ok: true, keys: [] });
    expect(checkKeys("export.pdf", "not-a-key")).toMatchObject({ ok: false, reason: "invalid" });
    expect(checkKeys("no.such", "mod+e")).toMatchObject({ ok: false, reason: "unknown-command" });
    const back = checkKeys("export.pdf", "e") as { ok: false; by?: Command };
    expect(back.by).toBeUndefined();
  });
});

describe("pauseShortcuts", () => {
  it("stops every command and clears the menu, nesting safely", () => {
    calls.menu.length = 0;
    const resume1 = pauseShortcuts();
    expect(shortcutsPaused()).toBe(true);
    expect(matchCommand(eventFor("mod+k"), "everywhere")).toBeUndefined();
    expect(matchShortcut(eventFor("mod+k"))).toBeUndefined();
    expect(calls.menu.at(-1)!.every((x) => x.keys === null)).toBe(true);
    const resume2 = pauseShortcuts();
    const menuCount = calls.menu.length;
    resume1();
    expect(shortcutsPaused()).toBe(true);
    expect(matchCommand(eventFor("mod+k"), "everywhere")).toBeUndefined();
    expect(calls.menu.length).toBe(menuCount);
    resume1(); // second call of the same resume is a no-op
    expect(shortcutsPaused()).toBe(true);
    resume2();
    expect(shortcutsPaused()).toBe(false);
    expect(matchCommand(eventFor("mod+k"), "everywhere")).toBe("search.palette");
    const menu = calls.menu.at(-1)!;
    expect(menu.find((x) => x.id === "search.palette")).toEqual({ id: "search.palette", keys: "mod+k" });
  });
});

describe("defaults", () => {
  it("has a command for every old menu id", () => {
    for (const id of ["settings.open", "project.settings", "app.check-updates", "project.new", "project.open", "project.import-overleaf", "version.save", "history.compare-last", "history.restore", "backup.now", "export.pdf", "search.palette", "search.contextual", "view.toggle-sidebar", "view.toggle-inspector", "view.zoom-in", "view.zoom-out", "view.zoom-reset", "view.fullscreen", "nav.back", "nav.forward", "go.all-projects", "go.file-back", "go.file-forward", "go.quick-open", "view.preview-window", "app.about", "help.open", "help.shortcuts", "help.typst-basics", "help.latex-basics", "help.report-bug", "help.discussions", "window.close", "window.minimize", "window.maximize", "app.quit", "note.new", "library.add-paper", "library.import-zotero"]) {
      expect(COMMAND_BY_ID.get(id), id).toBeDefined();
    }
  });
});
