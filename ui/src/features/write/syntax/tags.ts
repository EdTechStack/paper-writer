/**
 * Highlight tags of `typst_syntax::Tag`, in `Tag::LIST` order (the wasm
 * returns the index). Keep in sync with `crates/typst-syntax-wasm`.
 */
export const TAGS = [
  "comment",
  "punctuation",
  "escape",
  "strong",
  "emph",
  "link",
  "raw",
  "label",
  "ref",
  "heading",
  "listMarker",
  "listTerm",
  "mathDelimiter",
  "mathOperator",
  "mathGroupingParens",
  "keyword",
  "operator",
  "number",
  "string",
  "function",
  "interpolated",
  "error",
] as const;

export type SyntaxTag = (typeof TAGS)[number];

export function tagName(id: number): SyntaxTag | undefined {
  return TAGS[id];
}
