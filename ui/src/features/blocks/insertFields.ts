/**
 * Field session + amber fields inside the editor (Issue 12 §3, 19C).
 *
 * - A block insert creates one `FieldSession` in CodeMirror state: every field
 *   of the block, linked when the same field name appears twice. Tab / ⇧Tab /
 *   Esc walk through it; all text was inserted in one transaction.
 * - Empty `⟦Name⟧` markers are coloured after `blocks_text_markers` (the Rust
 *   `placeholders` rule) — no marker regex lives in the UI.
 * - The session draws selected / filled / still-empty fields and feeds the
 *   status bar ("2 fields to fill", Tab hint while filling).
 */
import { completionStatus } from "@codemirror/autocomplete";
import { EditorSelection, EditorState, Prec, StateEffect, StateField, type Extension } from "@codemirror/state";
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

function selectionInside(session: FieldSession, selection: EditorSelection): boolean {
  const group = session.groups[session.active];
  if (!group) return false;
  return (
    selection.ranges.length > 0 &&
    selection.ranges.every((sel) => group.ranges.some((r) => sel.from >= r.from && sel.to <= r.to))
  );
}

export const fieldSessionField = StateField.define<FieldSession | null>({
  create: () => null,
  update(value, tr) {
    for (const e of tr.effects) {
      if (e.is(setSessionEffect)) return e.value;
    }
    if (!value) return null;
    if (tr.docChanged) {
      const { active } = value;
      // The active field grows with typing at its edges, its neighbours don't.
      // An emptied field stays in the walk: Backspace, then typing, still fills it.
      const groups = value.groups.map((g, i) => ({
        name: g.name,
        marker: g.marker,
        ranges: g.ranges.map((r) => {
          const from = tr.changes.mapPos(r.from, i === active ? -1 : 1);
          return { from, to: Math.max(from, tr.changes.mapPos(r.to, i === active ? 1 : -1)) };
        }),
      }));
      // Undo took the whole block away again.
      if (tr.isUserEvent("undo") && groups.every((g) => g.ranges.every((r) => r.to === r.from))) return null;
      value = { groups, active };
    }
    if (tr.selection && !selectionInside(value, tr.state.selection)) return null;
    return value;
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

function selectGroup(view: EditorView, session: FieldSession, index: number): boolean {
  const group = session.groups[index];
  if (!group || !group.ranges.length) return false;
  view.dispatch({
    selection: EditorSelection.create(
      group.ranges.map((r) => EditorSelection.range(r.from, r.to)),
      0,
    ),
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
    markersField,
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
