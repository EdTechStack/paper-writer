/**
 * UTF-8 byte ⇄ UTF-16 offset mapping. The wasm syntax tree speaks bytes;
 * CodeMirror speaks UTF-16 code units. Conversion happens only in this package.
 */

/** UTF-8 byte length of the UTF-16 code unit at `i` (and whether it consumed a surrogate pair). */
function step(text: string, i: number): [bytes: number, units: number] {
  const c = text.charCodeAt(i);
  if (c < 0x80) return [1, 1];
  if (c < 0x800) return [2, 1];
  if (c >= 0xd800 && c <= 0xdbff && i + 1 < text.length) {
    const d = text.charCodeAt(i + 1);
    if (d >= 0xdc00 && d <= 0xdfff) return [4, 2];
  }
  return [3, 1];
}

/** UTF-8 length of `text.slice(from, to)`. */
export function utf8Length(text: string, from = 0, to = text.length): number {
  let bytes = 0;
  for (let i = from; i < to;) {
    const [b, u] = step(text, i);
    bytes += b;
    i += u;
  }
  return bytes;
}

/**
 * Map ascending byte offsets to UTF-16 offsets by scanning `text` from a
 * known anchor (`anchor16` in `text` corresponds to byte `anchorByte`).
 * `text` is the document text starting at `textStart16` (a slice is fine).
 * Offsets inside a multi-byte character map to the position after it;
 * offsets before the anchor map to the anchor.
 */
export function bytesToUtf16(
  text: string,
  sortedBytes: readonly number[],
  anchor16 = 0,
  anchorByte = 0,
  textStart16 = 0,
): Map<number, number> {
  const out = new Map<number, number>();
  let i = anchor16 - textStart16;
  let b = anchorByte;
  for (const target of sortedBytes) {
    while (b < target && i < text.length) {
      const [db, du] = step(text, i);
      b += db;
      i += du;
    }
    out.set(target, i + textStart16);
  }
  return out;
}

/** Map one UTF-16 offset to bytes (scan; for tests and small texts). */
export function utf16ToByte(text: string, offset16: number): number {
  return utf8Length(text, 0, Math.min(offset16, text.length));
}
