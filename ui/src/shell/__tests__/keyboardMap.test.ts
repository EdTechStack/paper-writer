import {
  actionLabel,
  comboLabel,
  filterShortcutGroups,
  KEYMAP,
  matchShortcut,
  SHORTCUTS,
  shortcutGroups,
  type ActionId,
  type Combo,
} from "../keyboardMap";

function key(code: string, extra: Partial<KeyboardEvent> = {}) {
  // jsdom is not macOS, so the modifier is ⌃ here (⌘ on macOS).
  return { code, key: "", metaKey: false, ctrlKey: true, shiftKey: false, altKey: false, ...extra } as KeyboardEvent;
}

type Layout = "us" | "qwertz";

/** Physical key + produced character of one shortcut character on US and ABC-QWERTZ. */
const CHAR_KEYS: Record<Layout, Record<string, { code: string; key: string; shift?: boolean; alt?: boolean }>> = {
  us: {
    "+": { code: "Equal", key: "+", shift: true },
    "=": { code: "Equal", key: "=" },
    "-": { code: "Minus", key: "-" },
    _: { code: "Minus", key: "_", shift: true },
    "[": { code: "BracketLeft", key: "[" },
    "]": { code: "BracketRight", key: "]" },
    ",": { code: "Comma", key: "," },
  },
  // ABC-QWERTZ: + at "]", − at Slash, [ = ⌥5, ] = ⌥6, = = ⇧0, _ = ⇧−.
  qwertz: {
    "+": { code: "BracketRight", key: "+" },
    "=": { code: "Digit0", key: "=", shift: true },
    "-": { code: "Slash", key: "-" },
    _: { code: "Slash", key: "_", shift: true },
    "[": { code: "Digit5", key: "[", alt: true },
    "]": { code: "Digit6", key: "]", alt: true },
    ",": { code: "Comma", key: "," },
  },
};

/** A synthetic keydown for a binding on a layout (key + code pairs, like the real webview). */
function eventFor(c: Combo, layout: Layout): KeyboardEvent {
  const shift = !!c.shift;
  const alt = !!c.alt;
  if (c.key) {
    if (/^[a-z]$/.test(c.key)) {
      let code = `Key${c.key.toUpperCase()}`;
      // QWERTZ swaps the physical Y and Z keys (no binding uses them today).
      if (layout === "qwertz" && c.key === "y") code = "KeyZ";
      if (layout === "qwertz" && c.key === "z") code = "KeyY";
      return key(code, { key: shift ? c.key.toUpperCase() : c.key, shiftKey: shift, altKey: alt });
    }
    const phys = CHAR_KEYS[layout][c.key];
    if (!phys) throw new Error(`no ${layout} key for ${c.key}`);
    return key(phys.code, {
      key: phys.key,
      shiftKey: shift || !!phys.shift,
      altKey: alt || !!phys.alt,
    });
  }
  const code = c.code!;
  const produced =
    code.startsWith("Digit") ? code.slice(5) : code === "NumpadAdd" ? "+" : code === "NumpadSubtract" ? "-" : code;
  return key(code, { key: produced, shiftKey: shift, altKey: alt });
}

describe("keyboard map", () => {
  it("binds Help › Keyboard Shortcuts (⌥⌘K), never ⌘K or ⇧⌘/, and the zoom keys (⌘+ / ⌘− / ⌘0)", () => {
    expect(matchShortcut(key("KeyK", { key: "k", altKey: true }))).toBe("help.shortcuts");
    // ⌘K stays Search Everything; ⌘/ stays "comment line" in the editor.
    expect(matchShortcut(key("KeyK", { key: "k" }))).toBe("search.palette");
    expect(matchShortcut(key("Slash", { key: "/", shiftKey: true }))).toBeUndefined();
    expect(matchShortcut(key("Equal", { key: "+", shiftKey: true }))).toBe("view.zoom-in");
    expect(matchShortcut(key("Equal", { key: "=" }))).toBe("view.zoom-in");
    expect(matchShortcut(key("Minus", { key: "-" }))).toBe("view.zoom-out");
    expect(matchShortcut(key("Digit0", { key: "0" }))).toBe("view.zoom-reset");
  });

  it("fires every binding on both a US and an ABC-QWERTZ keyboard (key + code pairs)", () => {
    for (const [combo, action] of KEYMAP) {
      // ⌃⌘ combos are macOS-only; actions.test covers them with a Mac navigator.
      if (combo.ctrl === true) continue;
      for (const layout of ["us", "qwertz"] as const) {
        expect(matchShortcut(eventFor(combo, layout)), `${layout} ${comboLabel(combo)}`).toBe(action);
      }
    }
  });

  it("⌘[ / ⌘] follow the produced character, so QWERTZ ⌥⌘5 / ⌥⌘6 navigate", () => {
    // US: ⌘[ and ⌘].
    expect(matchShortcut(key("BracketLeft", { key: "[" }))).toBe("nav.back");
    expect(matchShortcut(key("BracketRight", { key: "]" }))).toBe("nav.forward");
    // QWERTZ: "[" is Option+5, "]" is Option+6.
    expect(matchShortcut(key("Digit5", { key: "[", altKey: true }))).toBe("nav.back");
    expect(matchShortcut(key("Digit6", { key: "]", altKey: true }))).toBe("nav.forward");
  });

  it("still matches Option-heavy letters when the layout changes event.key", () => {
    // macOS may report the Option character (˚, ß) while `code` stays physical.
    expect(matchShortcut(key("KeyK", { key: "˚", altKey: true }))).toBe("help.shortcuts");
    expect(matchShortcut(key("KeyS", { key: "ß", altKey: true }))).toBe("view.toggle-sidebar");
    expect(matchShortcut(key("KeyP", { key: "π", altKey: true }))).toBe("view.preview-window");
  });

  it("ignores shortcuts without ⌘/⌃", () => {
    expect(matchShortcut(key("KeyK", { key: "k", ctrlKey: false }))).toBeUndefined();
    expect(matchShortcut(key("KeyQ", { key: "q" }))).toBeUndefined();
  });

  it("formats combos in macOS notation", () => {
    expect(comboLabel({ key: "k", code: "KeyK" })).toBe("⌘K");
    expect(comboLabel({ key: "n", code: "KeyN", shift: true })).toBe("⇧⌘N");
    expect(comboLabel({ key: "n", code: "KeyN", alt: true })).toBe("⌥⌘N");
    expect(comboLabel({ code: "ArrowLeft", ctrl: true })).toBe("⌃⌘←");
    expect(comboLabel({ key: "+" })).toBe("⌘+");
    expect(comboLabel({ key: "k", code: "KeyK", alt: true })).toBe("⌥⌘K");
  });

  it("derives the keys of every bound row from the bindings (one source, no drift)", () => {
    const rows = shortcutGroups().flatMap((g) => g.rows);
    const covered = new Set(rows.flatMap((r) => r.actions));
    for (const id of Object.keys(SHORTCUTS) as ActionId[]) expect([...covered], id).toContain(id);
    for (const row of rows) {
      expect(row.keys.length, row.id).toBeGreaterThan(0);
      expect(row.label).not.toBe("");
    }
    // Editor-owned rows keep their literal keys; bound rows borrow the map's.
    expect(rows.find((r) => r.id === "search.palette")?.keys).toEqual(["⌘K"]);
    expect(rows.find((r) => r.id === "help.shortcuts")?.keys).toEqual(["⌥⌘K"]);
    expect(rows.find((r) => r.id === "view.zoom")?.keys).toEqual(["⌘+", "⌘−", "⌘0"]);
    expect(rows.find((r) => r.id === "editor.cite")?.keys).toEqual(["@"]);
    expect(actionLabel("search.palette")).toBe("Search Everything…");
  });

  it("groups every row exactly once", () => {
    const ids = shortcutGroups().flatMap((g) => g.rows.map((r) => r.id));
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("shows a range as first and last key", () => {
    const area = shortcutGroups().flatMap((g) => g.rows).find((r) => r.id === "go.areas");
    expect(area?.keys).toEqual(["⌘1", "–", "⌘8"]);
  });

  it("shows both file-history bindings on one row", () => {
    const row = shortcutGroups().flatMap((g) => g.rows).find((r) => r.id === "go.file-step");
    expect(row?.keys).toEqual(["⌃⌘←", "⌃⌘→"]);
  });

  it("filters by label and by key sequence", () => {
    expect(filterShortcutGroups("zoom").map((r) => r.id)).toEqual(["view.zoom"]);
    expect(filterShortcutGroups("⌘0").map((r) => r.id)).toEqual(["view.zoom"]);
    expect(filterShortcutGroups("⌥⌘K").map((r) => r.id)).toEqual(["help.shortcuts"]);
    expect(filterShortcutGroups("go to definition").map((r) => r.id)).toEqual(["editor.definition"]);
    expect(filterShortcutGroups("nothing matches this")).toEqual([]);
    expect(filterShortcutGroups("  ").length).toBe(shortcutGroups().flatMap((g) => g.rows).length);
  });
});
