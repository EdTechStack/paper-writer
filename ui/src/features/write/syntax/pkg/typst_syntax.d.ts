/* tslint:disable */
/* eslint-disable */

/**
 * Handle to an incrementally parsed document (`parse(text)`).
 */
export class SyntaxTree {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    byteToUtf16(byte: number): number;
    /**
     * Replace `from..to` with `insert`; returns `[reparsedStart, reparsedEnd]`.
     */
    edit(from: number, to: number, insert: string): Uint32Array;
    /**
     * `[from, to]*` foldable ranges (heading sections and multi-line blocks).
     */
    foldRanges(): Uint32Array;
    /**
     * `[start, end, tag]*` for the nodes intersecting `from..to`.
     */
    highlight(from: number, to: number): Uint32Array;
    /**
     * Headings as JSON (see `Tree::outline_json`).
     */
    outline(): string;
    /**
     * True when the byte offset sits in prose (not code, raw, math, comment, heading, ref or a named-arg block).
     */
    proseAt(byte: number): boolean;
    /**
     * Replace the whole text (cheap when most of it is unchanged).
     */
    replace(text: string): void;
    text(): string;
    utf16ToByte(utf16: number): number;
    readonly len: number;
}

/**
 * One-shot outline of `text` (no tree kept).
 */
export function outline(text: string): string;

/**
 * Parse `text` into a new tree.
 */
export function parse(text: string): SyntaxTree;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_syntaxtree_free: (a: number, b: number) => void;
    readonly outline: (a: number, b: number) => [number, number];
    readonly parse: (a: number, b: number) => number;
    readonly syntaxtree_byteToUtf16: (a: number, b: number) => number;
    readonly syntaxtree_edit: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly syntaxtree_foldRanges: (a: number) => [number, number];
    readonly syntaxtree_highlight: (a: number, b: number, c: number) => [number, number];
    readonly syntaxtree_len: (a: number) => number;
    readonly syntaxtree_outline: (a: number) => [number, number];
    readonly syntaxtree_proseAt: (a: number, b: number) => number;
    readonly syntaxtree_replace: (a: number, b: number, c: number) => void;
    readonly syntaxtree_text: (a: number) => [number, number];
    readonly syntaxtree_utf16ToByte: (a: number, b: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
