/**
 * Contract between the code that opens the Save as Block sheet (00B/19B) and
 * the sheet itself (slice `save-sheet`, `features/blocks/BlockSheet`).
 *
 * Two callers:
 * - Save Selection as Block… opens a new block from a `blocks_check` result
 *   (`mode: "new"`).
 * - Edit… in a block row opens an existing block (`mode: "edit"`).
 *
 * The sheet registers its host once at startup with `registerBlockSheet`; a
 * request opened before the host is there waits and is delivered on register.
 */
import { createSignal } from "solid-js";
import type { Block, BlockCheck } from "~/ipc/client";

export type BlockSheetRequest =
  | {
      mode: "new";
      /** Result of `blocks_check` for the open selection. */
      check: BlockCheck;
      projectId: string;
      /** Project-relative path of the open document. */
      file: string;
      /** The project's writing language (`en`, `de`, `en+de`, …). */
      language: string;
      /**
       * What the writer had selected in the editor before `blocks_check`
       * extended it to a complete range (optional: older callers omit it and
       * the sheet reads the editor selection, then falls back to `check.text`).
       */
      selectedText?: string;
    }
  | {
      mode: "edit";
      block: Block;
      /** File name of the block in `<data>/blocks/` (from `blocks_list`). */
      file: string;
    };

export type BlockSheetHost = (request: BlockSheetRequest) => void;

const [pending, setPending] = createSignal<BlockSheetRequest | null>(null);
/** Waiting request (reactive; `null` once delivered by the host). */
export { pending as pendingBlockSheet };

let host: BlockSheetHost | null = null;

/** Called by the sheet when it mounts. Returns an unregister function. */
export function registerBlockSheet(next: BlockSheetHost | null): () => void {
  host = next;
  const queued = pending();
  if (next && queued) {
    setPending(null);
    next(queued);
  }
  return () => {
    if (host === next) host = null;
  };
}

/** Open the Save as Block sheet; the host receives the request (or waits). */
export function openBlockSheet(request: BlockSheetRequest): void {
  if (host) host(request);
  else setPending(request);
}

/** Called by the host if it reads the waiting request itself. */
export function takeBlockSheetRequest(): BlockSheetRequest | null {
  const request = pending();
  setPending(null);
  return request;
}
