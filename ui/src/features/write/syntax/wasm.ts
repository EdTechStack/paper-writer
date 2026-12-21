/**
 * Lazy loader for the typst-syntax wasm module (`pkg/`, built by
 * `scripts/build-syntax-wasm.sh`). The ~250 KB module is fetched on first use.
 */
import init, { initSync } from "./pkg/typst_syntax.js";
import wasmUrl from "./pkg/typst_syntax_bg.wasm?url";

let ready: Promise<void> | null = null;
let loaded = false;

/** Load the wasm module once (idempotent). */
export function loadSyntax(): Promise<void> {
  ready ??= init({ module_or_path: wasmUrl }).then(() => {
    loaded = true;
  });
  return ready;
}

/** Synchronous init from bytes (tests: `readFileSync(".../typst_syntax_bg.wasm")`). */
export function loadSyntaxSync(bytes: BufferSource | WebAssembly.Module): void {
  if (loaded) return;
  initSync({ module: bytes });
  loaded = true;
  ready = Promise.resolve();
}

export function syntaxLoaded(): boolean {
  return loaded;
}
