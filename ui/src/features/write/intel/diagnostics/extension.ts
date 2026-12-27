/**
 * Compile diagnostics in the editor (03E): wavy underlines, error line
 * background + red line number, the inline card under the line when the
 * cursor enters a diagnostic (or its underline is clicked), ⌘. = first fix,
 * Esc dismisses. Diagnostics come from `writeSession(projectId).compile()`
 * (`engine://compiled`), filtered to this editor's path and mapped through
 * local edits the compile hasn't seen (`model.ts`).
 */
import {
  Facet,
  Prec,
  RangeSet,
  StateEffect,
  StateField,
  type EditorState,
  type Extension,
  type Range,
} from "@codemirror/state";
import {
  Decoration,
  EditorView,
  gutterLineClass,
  GutterMarker,
  keymap,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { completionStatus } from "@codemirror/autocomplete";
import { createEffect, createRoot, untrack } from "solid-js";
import { call, commands, type CompileEvent, type DiagnosticDto } from "~/ipc/client";
import type { EditorContext } from "../../seams";
import { writeSession } from "../../session";
import { DiagnosticCard, type CardActions } from "./card";
import { presentLatexDiagnostic, withDocPositions } from "./latex";
import { applyFix } from "./fixes";
import {
  ChangeLog,
  entriesForPath,
  entryAt,
  mapEntries,
  SEND_SLACK_MS,
  underlineRange,
  type DiagEntry,
} from "./model";
import { diagnosticsTheme } from "./theme";
import { isFieldWarning } from "./summary";

/** The editor this extension instance lives in (projectId, path). */
export const intelContext = Facet.define<EditorContext, EditorContext | null>({
  combine: (v) => v[0] ?? null,
});

type CardState = { id: string; details: boolean } | null;
type DiagState = {
  entries: DiagEntry[];
  card: CardState;
  /** Esc'd while the cursor is inside; cleared when it leaves (or on underline click). */
  dismissed: string | null;
  /**
   * The user is typing: half-typed tokens are errors for a moment, so the card
   * doesn't pop up under the line mid-word. Moving the cursor (keys, click) or
   * clicking the underline ends it.
   */
  typing: boolean;
};

export const setDiagnosticsEffect = StateEffect.define<DiagEntry[]>();
export const dismissCardEffect = StateEffect.define<null>();
export const showCardEffect = StateEffect.define<{ id: string } | null>();
export const toggleDetailsEffect = StateEffect.define<string>();

function nextCard(state: EditorState, s: DiagState): DiagState {
  if (s.typing || completionStatus(state) !== null) return s.card ? { ...s, card: null } : s;
  const sel = state.selection.main;
  // Empty fields have only the amber marker: no underline and no inline card.
  const marked = s.entries.filter((e) => !isFieldWarning(e.dto));
  const at = sel.empty || state.selection.ranges.length === 1 ? entryAt(marked, sel.head) : null;
  let dismissed = s.dismissed;
  if (dismissed && at?.dto.id !== dismissed) dismissed = null;
  if (!at || at.dto.id === dismissed)
    return !s.card && dismissed === s.dismissed ? s : { ...s, card: null, dismissed };
  // Same card → same state object, so decorations aren't rebuilt on every keystroke.
  if (s.card?.id === at.dto.id && dismissed === s.dismissed) return s;
  return { ...s, card: { id: at.dto.id, details: false }, dismissed };
}

export const diagnosticsField = StateField.define<DiagState>({
  create: () => ({ entries: [], card: null, dismissed: null, typing: false }),
  update(s, tr) {
    let next = s;
    if (tr.docChanged) {
      const entries = mapEntries(next.entries, tr.changes);
      if (entries !== next.entries) next = { ...next, entries };
      if (tr.isUserEvent("input") || tr.isUserEvent("delete")) next = { ...next, typing: true };
    } else if (tr.selection && next.typing) next = { ...next, typing: false };
    // Completion opening/closing is an effect-only transaction: always re-evaluate.
    let recompute = true;
    for (const e of tr.effects) {
      if (e.is(setDiagnosticsEffect)) {
        next = { ...next, entries: e.value };
        recompute = true;
      } else if (e.is(dismissCardEffect)) {
        next = { ...next, dismissed: next.card?.id ?? null, card: null };
      } else if (e.is(showCardEffect)) {
        next = { ...next, dismissed: null, typing: false };
        recompute = true;
      } else if (e.is(toggleDetailsEffect) && next.card?.id === e.value) {
        next = { ...next, card: { ...next.card, details: !next.card.details } };
      }
    }
    if (recompute && !tr.effects.some((e) => e.is(dismissCardEffect))) next = nextCard(tr.state, next);
    return next;
  },
  provide: (f) => [
    EditorView.decorations.compute([f], (state) => buildDecorations(state, state.field(f))),
    gutterLineClass.compute([f], (state) => errorGutter(state, state.field(f).entries)),
  ],
});

const errorLineDeco = Decoration.line({ class: "tw-diag-line-error" });
const markDeco = {
  error: Decoration.mark({ class: "tw-diag-mark tw-diag-error" }),
  warning: Decoration.mark({ class: "tw-diag-mark tw-diag-warning" }),
};

const cardActions: CardActions = {
  fix: (view, entry, index) => void runFix(view, entry, index),
  toggleDetails: (view, id) => view.dispatch({ effects: toggleDetailsEffect.of(id) }),
  showLog: (view) => {
    const ctx = ctxOf(view);
    if (ctx) void call(commands.latexRevealLog(ctx.projectId));
  },
  retry: (view) => {
    const ctx = ctxOf(view);
    if (!ctx) return;
    const session = writeSession(ctx.projectId);
    void session.reload().then(() => call(commands.engineCompile(ctx.projectId)));
  },
};

function buildDecorations(state: EditorState, s: DiagState): DecorationSet {
  const ranges: Range<Decoration>[] = [];
  const doc = state.doc;
  const errorLines = new Set<number>();
  for (const e of s.entries) {
    if (isFieldWarning(e.dto)) continue;
    const u = underlineRange(doc, e.from, e.to);
    if (u) ranges.push(markDeco[e.dto.severity].range(u[0], u[1]));
    if (e.dto.severity === "error") {
      const first = doc.lineAt(e.from).number;
      const last = doc.lineAt(e.to).number;
      for (let n = first; n <= last; n++) errorLines.add(n);
    }
  }
  for (const n of errorLines) ranges.push(errorLineDeco.range(doc.line(n).from));
  const card =
    s.card && s.entries.find((e) => e.dto.id === s.card!.id && !isFieldWarning(e.dto));
  if (card) {
    const line = doc.lineAt(card.to);
    const u = underlineRange(doc, card.from, card.to);
    const token = u ? doc.sliceString(u[0], u[1]) : "";
    const latex = !!state.facet(intelContext)?.path().endsWith(".tex");
    ranges.push(
      Decoration.widget({
        widget: new DiagnosticCard(card, token, s.card!.details, cardActions, latex),
        block: true,
        side: 1,
      }).range(line.to),
    );
  }
  return Decoration.set(ranges, true);
}

const errorGutterMarker = new (class extends GutterMarker {
  elementClass = "tw-diag-gutter-error";
})();

function errorGutter(state: EditorState, entries: readonly DiagEntry[]): RangeSet<GutterMarker> {
  const lines = new Set<number>();
  for (const e of entries) {
    if (e.dto.severity !== "error") continue;
    const a = state.doc.lineAt(e.from).number;
    const b = state.doc.lineAt(e.to).number;
    for (let n = a; n <= b; n++) lines.add(state.doc.line(n).from);
  }
  return RangeSet.of(
    [...lines].sort((x, y) => x - y).map((pos) => errorGutterMarker.range(pos)),
    true,
  );
}

// ── Commands ─────────────────────────────────────────────────────────────────

function ctxOf(view: EditorView): EditorContext | null {
  return view.state.facet(intelContext);
}

async function runFix(view: EditorView, entry: DiagEntry, index: number) {
  const ctx = ctxOf(view);
  const fix = entry.fixes[index];
  if (!ctx || !fix) return;
  await applyFix(
    {
      projectId: ctx.projectId,
      path: ctx.path(),
      view,
      range: { from: entry.from, to: entry.to },
      anchor: () => {
        const c = view.coordsAtPos(entry.from);
        return c ? new DOMRect(c.left, c.top, Math.max(1, c.right - c.left), c.bottom - c.top) : null;
      },
    },
    fix,
  );
}

/** The entry ⌘. acts on: the open card, else the diagnostic at the cursor. */
function targetEntry(state: EditorState): DiagEntry | null {
  const s = state.field(diagnosticsField, false);
  if (!s) return null;
  if (s.card) return s.entries.find((e) => e.dto.id === s.card!.id) ?? null;
  return entryAt(s.entries, state.selection.main.head);
}

/** ⌘. — apply the first fix of the diagnostic under the cursor. */
export function applyFirstFix(view: EditorView): boolean {
  const e = targetEntry(view.state);
  if (!e || !e.fixes.length) return false;
  void runFix(view, e, 0);
  return true;
}

export function dismissCard(view: EditorView): boolean {
  const s = view.state.field(diagnosticsField, false);
  if (!s?.card) return false;
  view.dispatch({ effects: dismissCardEffect.of(null) });
  return true;
}

// ── Feeding diagnostics from the session ─────────────────────────────────────

const now = () => performance.now();

class DiagnosticsFeed {
  private log = new ChangeLog();
  private dispose: () => void;
  private destroyed = false;

  constructor(
    readonly view: EditorView,
    readonly ctx: EditorContext,
  ) {
    this.dispose = createRoot((dispose) => {
      createEffect(() => {
        const c = writeSession(ctx.projectId).compile();
        untrack(() => this.ingest(c));
      });
      return dispose;
    });
  }

  update(u: ViewUpdate) {
    if (u.docChanged) this.log.add(now(), u.changes);
  }

  /** Public for tests: ingest a compile result that arrived at `arrival`. */
  ingest(c: CompileEvent | null, arrival = now()) {
    const latex = this.ctx.path().endsWith(".tex");
    const root = latex ? writeSession(this.ctx.projectId).info()?.root : null;
    const dtos: DiagnosticDto[] = (c?.diagnostics ?? []).map((d) => {
      if (!latex) return d;
      const native = d.path?.replaceAll("\\", "/") ?? null;
      const base = root?.replaceAll("\\", "/");
      const path = native && base && native.startsWith(`${base}/`) ? native.slice(base.length + 1) : native;
      const shown = presentLatexDiagnostic({ ...d, path });
      return shown.path === this.ctx.path() ? withDocPositions(shown, this.view.state.doc) : shown;
    });
    const pending = c ? this.log.since(arrival - c.duration_ms - SEND_SLACK_MS) : null;
    const entries = entriesForPath(dtos, this.ctx.path(), this.view.state.doc.length, pending);
    const prev = this.view.state.field(diagnosticsField, false)?.entries ?? [];
    if (!prev.length && !entries.length) return;
    // Dispatching from inside another update isn't allowed; compile events are async anyway.
    queueMicrotask(() => {
      if (!this.destroyed) this.view.dispatch({ effects: setDiagnosticsEffect.of(entries) });
    });
  }

  destroy() {
    this.destroyed = true;
    this.dispose();
  }
}

export const diagnosticsFeed = ViewPlugin.define((view) => {
  const ctx = view.state.facet(intelContext);
  return ctx ? new DiagnosticsFeed(view, ctx) : { update() {}, destroy() {} };
});

/** Underline click re-shows a dismissed card. */
const clickHandler = EditorView.domEventHandlers({
  mousedown(e, view) {
    const t = e.target as HTMLElement | null;
    if (e.button === 0 && t?.closest?.(".tw-diag-mark") && view.state.field(diagnosticsField).dismissed)
      view.dispatch({ effects: showCardEffect.of(null) });
    return false;
  },
});

export function diagnosticsExtension(): Extension {
  return [
    diagnosticsField,
    diagnosticsFeed,
    clickHandler,
    Prec.high(
      keymap.of([
        { key: "Mod-.", run: applyFirstFix },
        { key: "Escape", run: dismissCard },
      ]),
    ),
    diagnosticsTheme,
  ];
}
