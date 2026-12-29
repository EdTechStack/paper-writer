/**
 * i18n contract (Issue 5, docs/plan/05-agent-brief.md "Shared rules").
 *
 * Every UI string goes through `t(key, vars?)`; plurals through `tn(key, count)`.
 * Catalogs are per area (`en/{common,shell,write,research,history}.ts`) and are
 * merged here — a new area adds its file, never a new lookup path. English is the
 * only shipped locale in v1; a German UI is a catalog swap, not a code change.
 *
 * Platform wording uses `{ mac, windows, linux? }` variants (`linux` falls back
 * to `windows`, like `byPlatform`). Shortcuts are never baked into a message:
 * they arrive as `{name}` variables from `SHORTCUTS` or `KEY_LABELS` in
 * `~/shell/keyboardMap` (e.g. `t("common.back", { back: SHORTCUTS["nav.back"] })`).
 *
 *   t("shell.nav.library")                     → "Library"
 *   t("shell.toast.openProjectForView", { view: "History" })
 *   tn("library.count", 3, { count: 3 })        → catalog `{ one, other }`
 *
 * Keys are typed: a typo is a compile error, and a plural key cannot be passed
 * to `t()` (and vice versa). Missing keys fail closed to the key itself and warn
 * in dev builds.
 */
import { byPlatform } from "~/lib/platform";
import { about } from "./en/about";
import { blocks } from "./en/blocks";
import { common } from "./en/common";
import { history } from "./en/history";
import { menu } from "./en/menu";
import { newProject } from "./en/newProject";
import { research } from "./en/research";
import { shell } from "./en/shell";
import { write } from "./en/write";

export type Plural = { readonly one: string; readonly other: string };
export type PlatformText = { readonly mac: string; readonly windows: string; readonly linux?: string };
export type PlatformPlural = { readonly mac: Plural; readonly windows: Plural; readonly linux?: Plural };
export type Entry = string | Plural | PlatformText | PlatformPlural;
export type Catalog = Record<string, Entry>;

/** Merged English catalog: the app's only locale in v1. */
export const en = { ...common, ...shell, ...write, ...research, ...history, ...about, ...menu, ...blocks, ...newProject };

type Wording<T> = T extends { readonly mac: infer M } ? M : T;
type KeysWhere<T, V> = { [K in keyof T]-?: Wording<T[K]> extends V ? K : never }[keyof T];

/** Keys whose value is a plain string (usable with `t()`). */
export type MessageKey = KeysWhere<typeof en, string>;
/** Keys whose value is `{ one, other }` (usable with `tn()`). */
export type PluralKey = KeysWhere<typeof en, Plural>;
export type Vars = Record<string, string | number>;

const LOCALIZED = /[A-Za-z]/;

/** The entry's wording on this platform. */
function entryOf(raw: Entry): string | Plural {
  return typeof raw === "object" && "mac" in raw ? byPlatform<string | Plural>(raw) : raw;
}

function interpolate(template: string, vars: Vars | undefined): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name: string) => {
    if (!(name in vars)) {
      if (import.meta.env.DEV) console.warn(`[i18n] missing variable {${name}} for “${template}”`);
      return whole;
    }
    return String(vars[name]);
  });
}

function lookup(key: string): string | Plural | undefined {
  const raw = (en as Catalog)[key];
  return raw === undefined ? undefined : entryOf(raw);
}

/**
 * Translate a key. `vars` fill `{name}` placeholders. A key the catalog does not
 * have (an area catalog not yet merged) returns the key and warns in dev.
 */
export function t(key: MessageKey, vars?: Vars): string {
  const raw = lookup(key);
  if (typeof raw !== "string") {
    if (import.meta.env.DEV) console.warn(`[i18n] missing message “${key}”`);
    return key;
  }
  return interpolate(raw, vars);
}

/**
 * Plural form of `key` for `count` (English: exactly 1 = `one`, else `other`).
 * `count` is also provided to the template as `{count}` unless `vars` overrides it.
 */
export function tn(key: PluralKey, count: number, vars?: Vars): string {
  const raw = lookup(key);
  if (typeof raw !== "object" || raw === null) {
    if (import.meta.env.DEV) console.warn(`[i18n] missing plural “${key}”`);
    return key;
  }
  return interpolate(count === 1 ? raw.one : raw.other, { count, ...vars });
}

/** True when the key exists (used by the catalogs test and future locale fallback). */
export function hasMessage(key: string): boolean {
  const raw = lookup(key);
  return typeof raw === "string" ? LOCALIZED.test(raw) || raw.length > 0 : raw !== undefined;
}
