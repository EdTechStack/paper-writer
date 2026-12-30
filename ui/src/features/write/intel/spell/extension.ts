/**
 * Spell check UI (Issue 2 §5): asks `spell_check` for the visible lines that
 * were never checked or changed since (debounced 300 ms), underlines the
 * misspellings (dotted `--c-danger`, 1.5 px) and offers a glass menu on
 * right-click / ⌘; with ≤ 5 suggestions, "Add to Project Dictionary" and
 * "Ignore". Off when the active languages are empty (project override when set,
 * else `Settings.editor.spell_languages`).
 */
import { MapMode, StateEffect, StateField, type ChangeSet, type Extension } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  ViewPlugin,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { call, commands, events, inTauri, type Misspelling, type TextRange } from "~/ipc/client";
import { editorKeys } from "~/shell/shortcuts";
import { settingsDoc } from "~/features/settings/store";
import { bootstrap } from "~/shell/stores";
import type { EditorContext } from "../../seams";
import { Coverage, lineAligned, type Interval } from "./coverage";

export const SPELL_DEBOUNCE_MS = 300;

/** General dictionaries from Settings › Editor (`en_US`, …); Rust's default is `["en_US"]`. */
export function generalSpellLanguages(): string[] {
  return settingsDoc().editor?.spell_languages ?? bootstrap()?.settings.editor?.spell_languages ?? ["en_US"];
}

/** Active dictionaries (`en_US`, …); empty = spell check off. A project override wins. */
export function spellLanguages(projectOverride?: string[] | null): string[] {
  return projectOverride ?? generalSpellLanguages();
}

type SpellSpec = { word: string };

/** Replace the marks inside `ranges` with `words` (positions in the current doc). */
export const setSpellEffect = StateEffect.define<{ ranges: Interval[]; words: Misspelling[] }>();
/** Drop every mark of `word` (added to the dictionary / ignored), or all marks (`null`). */
export const clearSpellEffect = StateEffect.define<string | null>();

export const spellField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    if (tr.docChanged) {
      deco = deco.map(tr.changes);
      // Marks touching an edit are stale now; the rest of the line keeps its
      // marks until the re-check of that line answers (no flicker).
      tr.changes.iterChangedRanges((_fa, _ta, fromB, toB) => {
        deco = deco.update({ filterFrom: fromB, filterTo: toB, filter: (a, b) => b < fromB || a > toB });
      });
    }
    for (const e of tr.effects) {
      if (e.is(setSpellEffect)) {
        for (const [from, to] of e.value.ranges)
          deco = deco.update({ filterFrom: from, filterTo: to, filter: (a, b) => a < from || b > to });
        const add = e.value.words
          .filter((w) => w.to > w.from && w.to <= tr.state.doc.length)
          .sort((a, b) => a.from - b.from)
          .map((w) => Decoration.mark({ class: "tw-spell", word: w.word }).range(w.from, w.to));
        deco = deco.update({ add, sort: true });
      } else if (e.is(clearSpellEffect)) {
        const word = e.value;
        deco =
          word === null
            ? Decoration.none
            : deco.update({ filter: (_a, _b, d) => (d.spec as SpellSpec).word !== word });
      }
    }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

export type SpellHit = { from: number; to: number; word: string };

/** The misspelling covering `pos` (inclusive ends). */
export function spellAt(view: EditorView, pos: number): SpellHit | null {
  let hit: SpellHit | null = null;
  view.state.field(spellField).between(pos, pos, (from, to, d) => {
    hit = { from, to, word: (d.spec as SpellSpec).word };
    return false;
  });
  return hit;
}

/** Next misspelling after `pos`, wrapping around. */
export function nextSpell(view: EditorView, pos: number): SpellHit | null {
  const deco = view.state.field(spellField);
  let first: SpellHit | null = null;
  let next: SpellHit | null = null;
  const it = deco.iter();
  for (; it.value; it.next()) {
    const h = { from: it.from, to: it.to, word: (it.value.spec as SpellSpec).word };
    first ??= h;
    if (it.from > pos) {
      next = h;
      break;
    }
  }
  return next ?? first;
}

// ── Checking ────────────────────────────────────────────────────────────────

export type SpellCheckFetch = (
  projectId: string,
  path: string,
  ranges: TextRange[],
) => Promise<Misspelling[] | null>;

const fetchSpell: SpellCheckFetch = async (p, path, ranges) => {
  const r = await call(commands.spellCheck(p, path, ranges));
  return r.ok ? r.data : null;
};

type Inflight = { ranges: Interval[]; changes: ChangeSet | null };

export class SpellChecker {
  readonly coverage = new Coverage();
  private timer: ReturnType<typeof setTimeout> | null = null;
  private inflight = new Set<Inflight>();
  private dispose: () => void;
  private enabled = false;
  private destroyed = false;
  private reloadProject: () => Promise<void> = async () => {};

  constructor(
    readonly view: EditorView,
    readonly ctx: EditorContext,
    readonly fetch: SpellCheckFetch = fetchSpell,
  ) {
    this.dispose = createRoot((dispose) => {
      const [projectLangs, setProjectLangs] = createSignal<string[] | null | undefined>(undefined);
      let alive = true;
      let unlisten: (() => void) | undefined;
      const loadProject = async () => {
        try {
          const r = await call(commands.projectSettingsGet(ctx.projectId));
          if (alive && r.ok) setProjectLangs(r.data.spell_languages);
        } catch {
          // Not in the app (or the project is gone): fall back to the general setting.
        }
      };
      this.reloadProject = loadProject;
      void loadProject();
      if (inTauri) {
        void events.projectsChanged
          .listen(() => void loadProject())
          .then((un) => {
            if (alive) unlisten = un;
            else un();
          });
      }
      createEffect(
        on(
          () => spellLanguages(projectLangs()).join(","),
          (langs) => {
            this.enabled = langs.length > 0;
            this.reset();
          },
        ),
      );
      return () => {
        alive = false;
        unlisten?.();
        dispose();
      };
    });
  }

  update(u: ViewUpdate) {
    if (u.docChanged) {
      this.coverage.map(u.changes, u.state.doc);
      for (const f of this.inflight) f.changes = f.changes ? f.changes.compose(u.changes) : u.changes;
    }
    if (u.docChanged || u.viewportChanged) this.schedule();
  }

  /** Ask the backend for this project's override again (e.g. after Settings › Writing). */
  async reloadProjectSettings(): Promise<void> {
    await this.reloadProject();
  }

  /** Forget everything (languages changed, dictionary changed) and re-check. */
  reset() {
    this.coverage.clear();
    this.inflight.clear();
    queueMicrotask(() => {
      if (!this.destroyed && this.view.state.field(spellField).size)
        this.view.dispatch({ effects: clearSpellEffect.of(null) });
    });
    this.schedule();
  }

  schedule(delay = SPELL_DEBOUNCE_MS) {
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.run();
    }, delay);
  }

  /** Visible line ranges that still need a check. */
  pendingRanges(): Interval[] {
    const doc = this.view.state.doc;
    const out: Interval[] = [];
    for (const r of this.view.visibleRanges) {
      const [from, to] = lineAligned(doc, r.from, r.to);
      out.push(...this.coverage.missing(from, to));
    }
    return out.filter(([a, b]) => b > a);
  }

  async run(): Promise<void> {
    if (!this.enabled || this.destroyed) return;
    const ranges = this.pendingRanges();
    if (!ranges.length) return;
    for (const [a, b] of ranges) this.coverage.add(a, b);
    const req: Inflight = { ranges, changes: null };
    this.inflight.add(req);
    const words = await this.fetch(
      this.ctx.projectId,
      this.ctx.path(),
      ranges.map(([from, to]) => ({ from, to })),
    );
    if (!this.inflight.delete(req) || this.destroyed) return;
    if (!words) {
      for (const [a, b] of ranges) this.coverage.remove(a, b);
      return;
    }
    const doc = this.view.state.doc;
    const ch = req.changes;
    const map = (pos: number, assoc: -1 | 1) => (ch ? ch.mapPos(pos, assoc, MapMode.TrackDel) : pos);
    const mapped: Misspelling[] = [];
    for (const w of words) {
      const from = map(w.from, 1);
      const to = map(w.to, -1);
      // Never mark text that no longer is the reported word.
      if (from === null || to === null || to <= from || doc.sliceString(from, to) !== w.word) continue;
      mapped.push({ ...w, from, to });
    }
    const target = ranges
      .map(([a, b]): Interval | null => {
        const x = map(a, 1);
        const y = map(b, -1);
        return x === null || y === null ? null : [x, Math.max(x, y)];
      })
      .filter((r): r is Interval => r !== null);
    this.view.dispatch({ effects: setSpellEffect.of({ ranges: target, words: mapped }) });
  }

  destroy() {
    this.destroyed = true;
    if (this.timer) clearTimeout(this.timer);
    this.dispose();
  }
}

// ── Menu (right-click, ⌘;) ──────────────────────────────────────────────────

export type SpellMenuRequest = {
  view: EditorView;
  ctx: EditorContext;
  hit: SpellHit;
  /** Viewport rect to anchor the menu at. */
  anchor: { x: number; y: number; width: number; height: number };
};

let openMenu: ((r: SpellMenuRequest) => void) | null = null;
/** Installed by the overlay host. */
export function setSpellMenuOpener(fn: ((r: SpellMenuRequest) => void) | null) {
  openMenu = fn;
}

function wordRect(view: EditorView, hit: SpellHit) {
  const a = view.coordsAtPos(hit.from);
  const b = view.coordsAtPos(hit.to, -1);
  if (!a) return null;
  return {
    x: a.left,
    y: a.top,
    width: Math.max(1, (b?.right ?? a.right) - a.left),
    height: a.bottom - a.top,
  };
}

/** ⌘; — open the menu for the misspelling at the cursor, else jump to the next one. */
export function spellMenuAtCursor(view: EditorView, ctx: EditorContext): boolean {
  const head = view.state.selection.main.head;
  const hit = spellAt(view, head) ?? nextSpell(view, head);
  if (!hit) return false;
  view.dispatch({ selection: { anchor: hit.from, head: hit.to }, scrollIntoView: true });
  requestAnimationFrame(() => {
    const anchor = wordRect(view, hit);
    if (anchor) openMenu?.({ view, ctx, hit, anchor });
  });
  return true;
}

/** Replace the misspelled word (if it is still there) as one undoable edit. */
export function replaceWord(view: EditorView, hit: SpellHit, replacement: string): boolean {
  const current = spellAt(view, hit.from) ?? hit;
  if (view.state.sliceDoc(current.from, current.to) !== hit.word) return false;
  view.dispatch({
    changes: { from: current.from, to: current.to, insert: replacement },
    selection: { anchor: current.from + replacement.length },
    userEvent: "input.spell",
  });
  return true;
}

/** "Add to Project Dictionary" / "Ignore": persist, then drop the word's marks everywhere in this editor. */
export async function acceptWord(view: EditorView, ctx: EditorContext, word: string, how: "add" | "ignore") {
  const r = await call(
    how === "add"
      ? commands.spellAddWord(ctx.projectId, word)
      : commands.spellIgnoreWord(ctx.projectId, word),
  );
  if (r.ok) view.dispatch({ effects: clearSpellEffect.of(word) });
  return r.ok;
}

export function spellExtension(ctx: EditorContext, fetch?: SpellCheckFetch): Extension {
  return [
    spellField,
    ViewPlugin.define((view) => new SpellChecker(view, ctx, fetch)),
    EditorView.domEventHandlers({
      contextmenu(e, view) {
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        const hit = pos === null ? null : spellAt(view, pos);
        if (!hit || !openMenu) return false;
        e.preventDefault();
        openMenu({ view, ctx, hit, anchor: { x: e.clientX, y: e.clientY, width: 0, height: 0 } });
        return true;
      },
    }),
    editorKeys("editor", { "editor.spelling": (v) => spellMenuAtCursor(v, ctx) }),
    spellTheme,
  ];
}

const spellTheme = EditorView.theme({
  ".tw-spell": {
    textDecorationLine: "underline",
    textDecorationStyle: "dotted",
    textDecorationColor: "var(--c-danger)",
    textDecorationThickness: "1.5px",
    textUnderlineOffset: "3px",
    textDecorationSkipInk: "none",
  },
});
