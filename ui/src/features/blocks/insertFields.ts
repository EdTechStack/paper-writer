/**
 * Field session + amber fields inside the editor (Issue 12 §3, 19C).
 *
 * - A block insert creates one `FieldSession` in CodeMirror state: every field
 *   of the block, linked when the same field name appears twice. Tab / ⇧Tab /
 *   Esc walk through it; all text was inserted in one transaction.
 * - A click on a field that is still empty selects it and starts the same walk
 *   again: over its block while the editor remembers it, else (file reopened)
 *   over every empty field of the document.
 * - Empty `⟦Name⟧` markers are coloured after `blocks_text_markers` (the Rust
 *   `placeholders` rule) — no marker regex lives in the UI.
 * - The session draws selected / filled / still-empty fields and feeds the
 *   status bar ("2 fields to fill", Tab hint while filling).
 */
import { completionStatus } from "@codemirror/autocomplete";
import {
  EditorSelection,
  EditorState,
  Prec,
  StateEffect,
  StateField,
  type ChangeDesc,
  type Extension,
  type SelectionRange,
  type Transaction,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  keymap,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { call, commands, type BlockMarker } from "~/ipc/client";
import { createSignal } from "solid-js";
import type { EditorContext } from "../write/seams";
import "./blocks.module.css";

export type FieldRange = { from: number; to: number };
/** `marker` is the empty field as it stands in the text (`⟦employee\_id⟧`), `null` with starting text. */
export type FieldGroup = { name: string; marker: string | null; ranges: FieldRange[] };
export type FieldSession = { groups: FieldGroup[]; active: number };

/** Set (or clear) the active field session. */
export const setSessionEffect = StateEffect.define<FieldSession | null>();
/** Replace the Rust-computed field markers (`blocks_text_markers`). */
export const setMarkersEffect = StateEffect.define<BlockMarker[]>();

const inside = (outer: FieldRange, r: FieldRange) => r.from >= outer.from && r.to <= outer.to;

/** The field every cursor of `selection` is in, or -1. */
function groupAt(session: FieldSession, selection: EditorSelection): number {
  const holds = (g?: FieldGroup) => !!g && selection.ranges.every((sel) => g.ranges.some((r) => inside(r, sel)));
  return holds(session.groups[session.active]) ? session.active : session.groups.findIndex(holds);
}

const isGone = (groups: readonly FieldGroup[]) => groups.every((g) => g.ranges.every((r) => r.to === r.from));

/**
 * Fields after an edit. The active field grows with typing at its edges, its
 * neighbours don't; a field replaced as a whole (undo, redo) keeps its new text.
 */
function mapGroups(groups: readonly FieldGroup[], changes: ChangeDesc, active: number): FieldGroup[] {
  const replaced = new Set<string>();
  changes.iterChangedRanges((from, to) => replaced.add(`${from}-${to}`));
  return groups.map((g, i) => ({
    ...g,
    ranges: g.ranges.map((r) => {
      const grow = i === active || (r.to > r.from && replaced.has(`${r.from}-${r.to}`));
      const from = changes.mapPos(r.from, grow ? -1 : 1);
      return { from, to: Math.max(from, changes.mapPos(r.to, grow ? 1 : -1)) };
    }),
  }));
}

export const fieldSessionField = StateField.define<FieldSession | null>({
  create: () => null,
  update(value, tr) {
    for (const e of tr.effects) {
      if (e.is(setSessionEffect)) return e.value;
    }
    if (!value) return null;
    if (tr.docChanged) {
      // An emptied field stays in the walk: Backspace, then typing, still fills it.
      const groups = mapGroups(value.groups, tr.changes, value.active);
      // Undo took the whole block away again.
      if (tr.isUserEvent("undo") && isGone(groups)) return null;
      value = { groups, active: value.active };
    }
    if (tr.selection) {
      const at = groupAt(value, tr.state.selection);
      // A click on another field of the walk moves on to it; leaving the fields any other way ends it.
      if (at < 0 || (at !== value.active && !tr.isUserEvent("select.pointer"))) return null;
      if (at !== value.active) value = { ...value, active: at };
    }
    return value;
  },
});

/** Blocks whose walk was left: a click on one of their empty fields picks it up again. */
const restingField = StateField.define<readonly FieldGroup[][]>({
  create: () => [],
  update(value, tr) {
    const before = tr.startState.field(fieldSessionField);
    const now = tr.state.field(fieldSessionField);
    if (!tr.docChanged && before === now) return value;
    const resting = value.map((groups) => mapGroups(groups, tr.changes, -1));
    if (before) resting.push(mapGroups(before.groups, tr.changes, before.active));
    const taken = now ? now.groups.flatMap((g) => g.ranges) : [];
    return resting
      .map((groups) =>
        groups.map((g) => ({ ...g, ranges: g.ranges.filter((r) => r.to > r.from) })).filter((g) => g.ranges.length),
      )
      .filter((groups) => groups.length && !groups.some((g) => g.ranges.some((r) => overlaps(taken, r.from, r.to))));
  },
});

export const markersField = StateField.define<BlockMarker[]>({
  create: () => [],
  update(value, tr) {
    let next = value;
    if (tr.docChanged) {
      next = next
        .map((m) => ({ ...m, from: tr.changes.mapPos(m.from, -1), to: tr.changes.mapPos(m.to, 1) }))
        .filter((m) => m.to > m.from);
    }
    for (const e of tr.effects) {
      if (e.is(setMarkersEffect)) next = e.value;
    }
    return next;
  },
});

/** Bumps on selection changes so decorations recompute (selected ↔ filled). */
const selectionStamp = StateField.define<number>({
  create: () => 0,
  update(value, tr) {
    return tr.selection ? value + 1 : value;
  },
});

const markEmpty = Decoration.mark({ class: "tw-block-field tw-block-field-empty" });
const markFilled = Decoration.mark({ class: "tw-block-field tw-block-field-filled" });
const markActive = Decoration.mark({ class: "tw-block-field tw-block-field-active" });
const markSelected = Decoration.mark({ class: "tw-block-field tw-block-field-selected" });

function overlaps(ranges: readonly FieldRange[], from: number, to: number): boolean {
  return ranges.some((r) => from < r.to && to > r.from);
}

function isEmptyField(text: string, group: FieldGroup): boolean {
  return text === "" || text === group.marker;
}

function buildDecorations(state: EditorState): DecorationSet {
  const session = state.field(fieldSessionField, false);
  const markers = state.field(markersField, false) ?? [];
  const sessionRanges: FieldRange[] = [];
  if (session) for (const g of session.groups) for (const r of g.ranges) sessionRanges.push(r);

  const decos: { from: number; to: number; deco: Decoration }[] = [];
  if (!session) {
    for (const m of markers) {
      if (m.to > m.from && m.from >= 0 && m.to <= state.doc.length) {
        decos.push({ from: m.from, to: m.to, deco: markEmpty });
      }
    }
  } else {
    session.groups.forEach((group, gi) => {
      for (const r of group.ranges) {
        if (r.from < 0 || r.to > state.doc.length || r.to <= r.from) continue;
        const text = state.sliceDoc(r.from, r.to);
        const empty = isEmptyField(text, group);
        let deco: Decoration;
        if (gi === session.active) {
          const covered = state.selection.ranges.some((sel) => !sel.empty && sel.from <= r.from && sel.to >= r.to);
          deco = covered ? markSelected : empty ? markEmpty : markActive;
        } else {
          deco = empty ? markEmpty : markFilled;
        }
        decos.push({ from: r.from, to: r.to, deco });
      }
    });
    // Markers outside the active session (e.g. fields inserted earlier) stay amber.
    for (const m of markers) {
      if (m.to <= m.from || overlaps(sessionRanges, m.from, m.to)) continue;
      if (m.to <= state.doc.length) decos.push({ from: m.from, to: m.to, deco: markEmpty });
    }
  }
  decos.sort((a, b) => a.from - b.from);
  return Decoration.set(
    decos.map((d) => d.deco.range(d.from, d.to)),
    true,
  );
}

const decorationField = StateField.define<DecorationSet>({
  create: (state) => buildDecorations(state),
  update(_, tr) {
    return buildDecorations(tr.state);
  },
  provide: (f) => EditorView.decorations.from(f),
});

// ── Status bar data ──────────────────────────────────────────────────────────

export type FieldStatus = { empty: number; filling: boolean };
const [fieldStatus, setFieldStatus] = createSignal<FieldStatus>({ empty: 0, filling: false });
export { fieldStatus };

function statusOf(state: EditorState): FieldStatus {
  const session = state.field(fieldSessionField, false);
  const markers = state.field(markersField, false) ?? [];
  if (!session) return { empty: markers.length, filling: false };
  const ranges: FieldRange[] = [];
  let empty = 0;
  for (const g of session.groups) {
    for (const r of g.ranges) ranges.push(r);
    if (g.ranges.every((r) => isEmptyField(state.sliceDoc(r.from, r.to), g))) empty += 1;
  }
  for (const m of markers) {
    if (!overlaps(ranges, m.from, m.to)) empty += 1;
  }
  return { empty, filling: true };
}

function syncStatus(state: EditorState) {
  const next = statusOf(state);
  setFieldStatus((prev) => (prev.empty === next.empty && prev.filling === next.filling ? prev : next));
}

// ── Field navigation ─────────────────────────────────────────────────────────

const groupSelection = (group: FieldGroup) =>
  EditorSelection.create(
    group.ranges.map((r) => EditorSelection.range(r.from, r.to)),
    0,
  );

/** The walk that starts at the empty field `at`: its remembered block, else all empty fields in the document. */
function sessionAt(state: EditorState, markers: readonly BlockMarker[], at: FieldRange): FieldSession {
  const has = (g: FieldGroup) => g.ranges.some((r) => r.from === at.from && r.to === at.to);
  const known = [...(state.field(fieldSessionField) ? [state.field(fieldSessionField)!.groups] : []), ...state.field(restingField)];
  const block = known.find((groups) => groups.some(has));
  const taken = known.flatMap((groups) => groups.flatMap((g) => g.ranges));
  // Without the block nobody knows whether two equal names belong together, so each field is on its own.
  const groups =
    block ??
    markers
      .filter((m) => !overlaps(taken, m.from, m.to))
      .map((m) => ({ name: m.name, marker: state.sliceDoc(m.from, m.to), ranges: [{ from: m.from, to: m.to }] }));
  return { groups, active: groups.findIndex(has) };
}

/**
 * Selecting an empty field starts its walk. A click (also a double click or a
 * drag) inside the marker takes the whole field; "Select Field" and "Go to
 * First Field" select it exactly, sometimes before its markers arrived.
 */
function enterField(tr: Transaction): Transaction | readonly [Transaction, object] {
  if (tr.docChanged || tr.startState.readOnly || tr.effects.some((e) => e.is(setSessionEffect))) return tr;
  const loaded = tr.effects.find((e) => e.is(setMarkersEffect))?.value as BlockMarker[] | undefined;
  const selection = tr.selection ?? (loaded && !tr.startState.field(fieldSessionField) ? tr.startState.selection : null);
  if (!selection || selection.ranges.length !== 1) return tr;
  const sel: SelectionRange = selection.main;
  const click = tr.isUserEvent("select.pointer");
  const state = tr.startState;
  const markers = (loaded ?? state.field(markersField)).filter((m) => {
    const text = state.sliceDoc(m.from, m.to);
    return text.startsWith("⟦") && text.endsWith("⟧");
  });
  const hit = markers.find((m) =>
    sel.empty ? click && sel.head > m.from && sel.head < m.to : click ? inside(m, sel) : sel.from === m.from && sel.to === m.to,
  );
  if (!hit) return tr;
  const session = sessionAt(state, markers, hit);
  const group = session.groups[session.active];
  if (!group) return tr;
  return [tr, { selection: groupSelection(group), effects: setSessionEffect.of(session) }];
}

function selectGroup(view: EditorView, session: FieldSession, index: number): boolean {
  const group = session.groups[index];
  if (!group || !group.ranges.length) return false;
  view.dispatch({
    selection: groupSelection(group),
    effects: setSessionEffect.of({ ...session, active: index }),
    scrollIntoView: true,
  });
  return true;
}

/** Tab (1) / ⇧Tab (−1). Returns false when no field session is active. */
export function stepField(view: EditorView, dir: 1 | -1): boolean {
  const session = view.state.field(fieldSessionField, false);
  if (!session || completionStatus(view.state) === "active") return false;
  const next = session.active + dir;
  if (next < 0) return true;
  if (next >= session.groups.length) {
    const last = session.groups[session.groups.length - 1]!;
    const end = Math.max(...last.ranges.map((r) => r.to));
    view.dispatch({ selection: EditorSelection.single(end), effects: setSessionEffect.of(null) });
    return true;
  }
  return selectGroup(view, session, next);
}

/** Esc: leave the fields; the cursor rests at the end of the current field. */
export function endFieldSession(view: EditorView): boolean {
  const session = view.state.field(fieldSessionField, false);
  if (!session || completionStatus(view.state) === "active") return false;
  const group = session.groups[session.active] ?? session.groups[session.groups.length - 1];
  const end = group ? Math.max(...group.ranges.map((r) => r.to)) : view.state.selection.main.to;
  view.dispatch({ selection: EditorSelection.single(end), effects: setSessionEffect.of(null) });
  return true;
}

// ── Rust markers (placeholders rule) ─────────────────────────────────────────

function markersPlugin(ctx: EditorContext): Extension {
  return ViewPlugin.fromClass(
    class {
      private timer: ReturnType<typeof setTimeout> | undefined;
      private seq = 0;

      constructor(readonly view: EditorView) {
        syncStatus(view.state);
        this.schedule(0);
      }

      update(u: ViewUpdate) {
        syncStatus(u.state);
        if (u.docChanged) this.schedule(150);
        else if (u.startState.field(fieldSessionField, false) && !u.state.field(fieldSessionField, false)) this.schedule(0);
      }

      destroy() {
        clearTimeout(this.timer);
        this.seq += 1;
        setFieldStatus((prev) => (prev.empty === 0 && !prev.filling ? prev : { empty: 0, filling: false }));
      }

      private schedule(delay: number) {
        clearTimeout(this.timer);
        const seq = ++this.seq;
        const run = () => {
          const path = ctx.path();
          const syntax = path.endsWith(".typ") ? "typst" : path.endsWith(".tex") ? "latex" : null;
          if (!syntax) return;
          const view = this.view;
          const text = view.state.doc.toString();
          void call(commands.blocksTextMarkers(syntax, text)).then((r) => {
            if (seq !== this.seq) return;
            view.dispatch({ effects: setMarkersEffect.of(r.ok ? r.data : []) });
          });
        };
        if (delay > 0) this.timer = setTimeout(run, delay);
        else run();
      }
    },
  );
}

/** CodeMirror extension: field session, amber markers, status signal. */
export function blockFieldsExtension(ctx: EditorContext): Extension {
  return [
    EditorState.allowMultipleSelections.of(true),
    fieldSessionField,
    restingField,
    markersField,
    EditorState.transactionFilter.of(enterField),
    selectionStamp,
    decorationField,
    Prec.highest(
      keymap.of([
        { key: "Tab", run: (v) => stepField(v, 1) },
        { key: "Shift-Tab", run: (v) => stepField(v, -1) },
        { key: "Escape", run: (v) => endFieldSession(v) },
      ]),
    ),
    markersPlugin(ctx),
    EditorView.updateListener.of((u) => syncStatus(u.state)),
  ];
}
