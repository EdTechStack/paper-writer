/**
 * Inserting a block (Issue 12 §1 Insert, §3):
 * `blocks_render` → parts → ONE CodeMirror transaction (one undo step), the
 * fields of the block become a Tab session. The text is built from the parts
 * Rust sent (already escaped for the engine); nothing replaces markers here.
 */
import { isolateHistory } from "@codemirror/commands";
import { EditorSelection } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { call, commands, type BlockPart, type BlockPlacement } from "~/ipc/client";
import { setSessionEffect, type FieldGroup, type FieldSession } from "./insertFields";

export type BuiltInsertion = {
  /** Literal text before the block (own-lines gap). */
  prefix: string;
  /** Literal text after the block. */
  suffix: string;
  /** Everything the transaction inserts: `prefix + block text + suffix`. */
  insert: string;
  /** Field ranges relative to the start of `insert`, linked by field name. */
  groups: FieldGroup[];
};

/** Blank lines around a block that wants its own lines. */
export function ownLinesPadding(before: string, after: string): { prefix: string; suffix: string } {
  let prefix = "";
  if (before.length > 0 && !/\n[ \t]*\n$/.test(before)) prefix = before.endsWith("\n") ? "\n" : "\n\n";
  let suffix = "";
  if (after.length > 0 && !/^\n[ \t]*\n/.test(after)) suffix = after.startsWith("\n") ? "\n" : "\n\n";
  return { prefix, suffix };
}

/**
 * Turn Rust's ready parts into one insertion. Field names link equal fields;
 * field text is used exactly as sent, so `$`, `{`, `}`, `\`, `${x}$` and names
 * starting with a digit survive (no snippet-template parser in between).
 */
export function buildInsertion(
  before: string,
  after: string,
  placement: BlockPlacement,
  parts: readonly BlockPart[],
): BuiltInsertion {
  const { prefix, suffix } = placement === "own-lines" ? ownLinesPadding(before, after) : { prefix: "", suffix: "" };
  let offset = prefix.length;
  let body = "";
  const groups: FieldGroup[] = [];
  const byName = new Map<string, FieldGroup>();
  for (const part of parts) {
    if (part.kind === "text") {
      body += part.text;
      offset += part.text.length;
    } else {
      let group = byName.get(part.name);
      if (!group) {
        group = { name: part.name, marker: part.default == null ? part.text : null, ranges: [] };
        byName.set(part.name, group);
        groups.push(group);
      }
      group.ranges.push({ from: offset, to: offset + part.text.length });
      body += part.text;
      offset += part.text.length;
    }
  }
  return { prefix, suffix, insert: `${prefix}${body}${suffix}`, groups };
}

export type InsertResult = { ok: true } | { ok: false; message: string };

/** Insert ready parts at the selection (or `from..to`), one undo step. */
export function insertParts(
  view: EditorView,
  parts: readonly BlockPart[],
  placement: BlockPlacement,
  range?: { from: number; to: number },
): void {
  const sel = view.state.selection.main;
  const from = Math.max(0, Math.min(range?.from ?? sel.from, view.state.doc.length));
  const to = Math.max(from, Math.min(range?.to ?? sel.to, view.state.doc.length));
  const before = view.state.sliceDoc(0, from);
  const after = view.state.sliceDoc(to);
  const built = buildInsertion(before, after, placement, parts);
  const groups: FieldGroup[] = built.groups.map((g) => ({
    name: g.name,
    marker: g.marker,
    ranges: g.ranges.map((r) => ({ from: r.from + from, to: r.to + from })),
  }));
  const session: FieldSession | null = groups.length ? { groups, active: 0 } : null;
  const first = session?.groups[0];
  const selection = first
    ? EditorSelection.create(
        first.ranges.map((r) => EditorSelection.range(r.from, r.to)),
        0,
      )
    : EditorSelection.single(from + built.insert.length);
  view.dispatch({
    changes: { from, to, insert: built.insert },
    selection,
    scrollIntoView: true,
    effects: setSessionEffect.of(session),
    annotations: isolateHistory.of("before"),
    userEvent: "input.block",
  });
}

/** `blocks_render` for the open document at the cursor, then insert. */
export async function insertBlockIntoView(
  view: EditorView,
  projectId: string,
  file: string,
  blockId: string,
): Promise<InsertResult> {
  const sel = view.state.selection.main;
  const r = await call(
    commands.blocksRender({ block_id: blockId, project_id: projectId, file, cursor: sel.from }),
  );
  if (!r.ok) return { ok: false, message: r.error.message };
  if (!view.dom.isConnected) return { ok: false, message: "The editor is closed." };
  // The user may have moved the cursor while Rust was rendering.
  const cur = view.state.selection.main;
  insertParts(view, r.data.parts, r.data.placement, { from: cur.from, to: cur.to });
  return { ok: true };
}
