import { about } from "../en/about";
import { blocks } from "../en/blocks";
import { common } from "../en/common";
import { history } from "../en/history";
import { menu } from "../en/menu";
import { newProject } from "../en/newProject";
import { research } from "../en/research";
import { shell } from "../en/shell";
import { write } from "../en/write";
import { en, t, tn, type Entry } from "../index";

/** Every wording of an entry: plural forms, and each platform's. */
const texts = (entry: Entry): string[] => (typeof entry === "string" ? [entry] : Object.values(entry).flatMap((v) => texts(v as Entry)));

describe("i18n catalog", () => {
  it("merges the area catalogs without duplicate keys", () => {
    const seen = new Map<string, string>();
    for (const [area, catalog] of Object.entries({ common, shell, menu, write, research, history, about, blocks, newProject })) {
      for (const key of Object.keys(catalog)) {
        expect(seen.get(key), `duplicate key ${key} in ${area}`).toBeUndefined();
        seen.set(key, area);
      }
    }
    expect(Object.keys(en)).toHaveLength(seen.size);
  });

  it("keeps every message non-empty and free of trailing whitespace", () => {
    for (const [key, value] of Object.entries(en)) {
      for (const text of texts(value)) {
        expect(text.trim(), key).not.toBe("");
        expect(text, key).toBe(text.trimEnd());
      }
    }
  });

  it("uses only simple {name} placeholders", () => {
    for (const [key, value] of Object.entries(en)) {
      for (const text of texts(value)) for (const match of text.matchAll(/\{(\w+)\}/g)) expect(match[1], key).toMatch(/^[a-zA-Z]+$/);
    }
  });

  it("writes no shortcut into a message (they come from the keyboard map)", () => {
    for (const [key, value] of Object.entries(en)) {
      for (const text of texts(value)) expect(text, key).not.toMatch(/[⌘⌥⇧⌃⌫⎋↩⇥]|Ctrl|\bAlt\+/);
    }
  });

  it("never names the Mac or its parts off the Mac", () => {
    for (const [key, value] of Object.entries(en)) {
      const elsewhere = typeof value === "object" && "mac" in value ? { ...value, mac: "" } : value;
      const words = key.startsWith("about.") ? /\bFinder\b|Keychain/ : /\bMac\b|macOS|\bFinder\b|Keychain|\bTrash\b|menu bar/;
      for (const text of texts({ ...(typeof elsewhere === "object" ? { ...elsewhere, linux: "" } : { one: elsewhere, other: "" }) } as Entry)) expect(text, key).not.toMatch(words);
    }
  });
});

describe("t()", () => {
  it("returns the catalog copy and fills {name} variables", () => {
    expect(t("shell.nav.library")).toBe("Library");
    expect(t("shell.toast.openProjectForView", { view: "History" })).toBe("Open a project to see History");
  });

  it("fails closed to the key when the message is missing", () => {
    // @ts-expect-error — a key the catalog does not have (typed keys reject it).
    expect(t("shell.does.not.exist")).toBe("shell.does.not.exist");
  });

  it("leaves unknown placeholders in place instead of printing undefined", () => {
    expect(t("shell.toast.openProjectForView", {})).toBe("Open a project to see {view}");
  });
});

describe("tn()", () => {
  it("picks one/other and injects {count}", () => {
    expect(tn("shortcuts.confirm.button", 1)).toBe("Reset 1 shortcut");
    expect(tn("shortcuts.confirm.button", 0)).toBe("Reset 0 shortcuts");
    expect(tn("shortcuts.confirm.button", 12)).toBe("Reset 12 shortcuts");
    expect(tn("shortcuts.confirm.button", 3, { count: "3" })).toBe("Reset 3 shortcuts");
  });

  it("rejects a plain (non-plural) key", () => {
    // @ts-expect-error — plurals and messages are separate key types.
    expect(tn("shell.nav.library", 2)).toBe("shell.nav.library");
  });
});
