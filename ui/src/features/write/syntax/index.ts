/**
 * Typst syntax for the editor (Issue 2 §2.1): wasm-backed incremental parse,
 * visible-range highlighting, folding and an outline helper. All offsets in
 * this API are UTF-16 (CodeMirror); bytes stay inside the package.
 */
import { TypstTree, type OutlineHeading } from "./tree";
import { loadSyntax } from "./wasm";

export { typstSyntax, foldOnLine } from "./extension";
export { TypstTree, type HighlightSpan, type FoldRange, type OutlineHeading, type TextSource } from "./tree";
export { TAGS, type SyntaxTag } from "./tags";
export { loadSyntax, loadSyntaxSync, syntaxLoaded } from "./wasm";

/** Headings of a Typst text (loads the wasm module on first use). */
export async function outline(text: string): Promise<OutlineHeading[]> {
  await loadSyntax();
  const tree = new TypstTree(text);
  try {
    return tree.outline();
  } finally {
    tree.free();
  }
}
