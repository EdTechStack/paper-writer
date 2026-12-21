/** `@key` detection for the editor hover (pure) + which keys are library papers. */

/** `@key` around `pos` in the line (`null` inside `name@host` or for Typst labels like `@ch:intro`). */
export function citeKeyAt(
  lineText: string,
  lineFrom: number,
  pos: number,
): { key: string; from: number; to: number } | null {
  for (const m of lineText.matchAll(/(^|[^\w@])@([\w.:-]*\w)/gu)) {
    const from = lineFrom + m.index! + m[1]!.length;
    const to = from + 1 + m[2]!.length;
    if (pos >= from && pos <= to) return m[2]!.includes(":") ? null : { key: m[2]!, from, to };
  }
  return null;
}

let check: ((projectId: string, key: string) => boolean) | null = null;

/** Installed by the library integration (`library.tsx`). */
export function setLibraryKeyCheck(fn: ((projectId: string, key: string) => boolean) | null) {
  check = fn;
}

/** True when `key` is a paper of the project's library (its hover shows the paper popover). */
export function isLibraryKey(projectId: string, key: string): boolean {
  return check?.(projectId, key) ?? false;
}
