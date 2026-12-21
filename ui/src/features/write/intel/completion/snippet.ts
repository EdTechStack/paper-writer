/**
 * typst-ide snippet syntax → CodeMirror snippet templates.
 *
 * typst-ide marks placeholders as `${}` (empty) or `${name}`; everything else is
 * literal Typst. CodeMirror uses the same `${…}` field syntax but also treats
 * `#{…}` as a field and needs literal braces escaped (`\{`, `\}`). Typst code
 * is full of literal braces (`#{ … }`, `{ … }`), so every brace that is not part
 * of a placeholder is escaped. Unnamed fields stay independent; equal names are
 * linked (same in both systems).
 */

const PLACEHOLDER = /\$\{([^{}]*)\}/g;

/** Convert a typst-ide `apply` string into a CM6 `snippet()` template. */
export function toCmSnippet(apply: string): string {
  let out = "";
  let last = 0;
  for (const m of apply.matchAll(PLACEHOLDER)) {
    out += escapeLiteral(apply.slice(last, m.index));
    out += "${" + m[1]!.replace(/[{}]/g, "") + "}";
    last = m.index! + m[0].length;
  }
  return out + escapeLiteral(apply.slice(last));
}

function escapeLiteral(text: string): string {
  return text.replace(/[{}]/g, (c) => "\\" + c);
}

/** True when the string contains typst-ide placeholders. */
export function hasPlaceholders(apply: string): boolean {
  return /\$\{[^{}]*\}/.test(apply);
}

/** The text a snippet inserts with every placeholder replaced by its name (preview / tests). */
export function snippetPreview(apply: string): string {
  return apply.replace(PLACEHOLDER, (_m, name: string) => name);
}
