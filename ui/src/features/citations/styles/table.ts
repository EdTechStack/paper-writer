/** Cached `citations_styles()` table: the one list of styles from Rust. */
import { createSignal } from "solid-js";
import { call, commands, type CitationStyle } from "~/ipc/client";

const [styleTable, setStyleTable] = createSignal<CitationStyle[]>([]);
export { styleTable };

let pending: Promise<void> | null = null;

export function loadStyleTable(force = false): Promise<void> {
  if (!pending || force) {
    pending = call(commands.citationsStyles()).then((r) => {
      if (r.ok) setStyleTable(r.data);
    });
  }
  return pending;
}

export function resetStyleTableForTests() {
  setStyleTable([]);
  pending = null;
}
