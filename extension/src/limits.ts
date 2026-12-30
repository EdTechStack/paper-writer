/** Limits from the native helper's validation (`crates/browser/src/host.rs`). */
export const MAX_PASTED_BYTES = 512 * 1024;
export const MAX_TITLE_BYTES = 2 * 1024;
export const MAX_URL_BYTES = 4 * 1024;
export const MAX_AUTHORS = 500;
export const MAX_AUTHOR_BYTES = 512;
export const MAX_DOI_BYTES = 256;
export const MAX_ARXIV_BYTES = 128;
export const MAX_VENUE_BYTES = 512;
export const MAX_FILE_NAME_BYTES = 255;
export const MAX_SOURCE_URL_BYTES = 4 * 1024;

/** Cut a string to at most `maxBytes` UTF-8 bytes without splitting a character. */
export function clipUtf8(value: string, maxBytes: number): string {
  const encoder = new TextEncoder();
  const bytes = encoder.encode(value);
  if (bytes.length <= maxBytes) return value;
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let end = Math.max(0, maxBytes);
  while (end > 0) {
    try {
      return decoder.decode(bytes.subarray(0, end));
    } catch {
      end--;
    }
  }
  return "";
}
