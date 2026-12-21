import { about } from "../en/about";
import { common } from "../en/common";
import { history } from "../en/history";
import { research } from "../en/research";
import { shell } from "../en/shell";
import { write } from "../en/write";
import { en, t, tn } from "../index";

describe("i18n catalog", () => {
  it("merges the area catalogs without duplicate keys", () => {
    const seen = new Map<string, string>();
    for (const [area, catalog] of Object.entries({ common, shell, write, research, history, about })) {
      for (const key of Object.keys(catalog)) {
        expect(seen.get(key), `duplicate key ${key} in ${area}`).toBeUndefined();
        seen.set(key, area);
      }
    }
    expect(Object.keys(en)).toHaveLength(seen.size);
  });

  it("keeps every message non-empty and free of trailing whitespace", () => {
    for (const [key, value] of Object.entries(en)) {
      const text = typeof value === "string" ? value : `${value.one}${value.other}`;
      expect(text.trim(), key).not.toBe("");
      expect(text, key).toBe(text.trimEnd());
    }
  });

  it("uses only simple {name} placeholders", () => {
    for (const [key, value] of Object.entries(en)) {
      const text = typeof value === "string" ? value : `${value.one}${value.other}`;
      for (const match of text.matchAll(/\{(\w+)\}/g)) expect(match[1], key).toMatch(/^[a-zA-Z]+$/);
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
    expect(tn("shell.shortcuts.results", 1)).toBe("1 shortcut");
    expect(tn("shell.shortcuts.results", 0)).toBe("0 shortcuts");
    expect(tn("shell.shortcuts.results", 12)).toBe("12 shortcuts");
    expect(tn("shell.shortcuts.results", 3, { count: "3" })).toBe("3 shortcuts");
  });

  it("rejects a plain (non-plural) key", () => {
    // @ts-expect-error — plurals and messages are separate key types.
    expect(tn("shell.nav.library", 2)).toBe("shell.nav.library");
  });
});
