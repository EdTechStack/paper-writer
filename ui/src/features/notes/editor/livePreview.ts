import { t } from "~/i18n";
/**
 * Obsidian-like live preview for note markdown (07A, Issue 3 §6): the text
 * stays markdown, decorations render it.
 *
 * - Headings at size (`# ` hidden off the cursor line), H4+ as an eyebrow (03D
 *   "OPEN QUESTION FOR PROF. WEBER").
 * - **bold**, *italic*, ~~strike~~, `code`, [links](url): marks hidden off the
 *   cursor line.
 * - Bullets as a muted • glyph, tasks as checkboxes (click toggles; done = struck
 *   through), markers atomic (Backspace removes the whole marker).
 * - Blockquotes: serif with a 3 px bar; the first quote gets the highlight
 *   attribution ("Highlight · Abernathy et al. 2020, p. 4" + key) or the 03D
 *   verification line, colored like the highlight.
 * - `@cite` accent chips, `[[Note title]]` accent links (brackets hidden off the
 *   cursor line).
 *
 * "Cursor line" = lines touched by a selection while the editor has focus; an
 * unfocused or read-only editor shows everything rendered.
 */
import { ensureSyntaxTree } from "@codemirror/language";
import {
  EditorState,
  RangeSet,
  StateEffect,
  StateField,
  type Extension,
  type Range,
} from "@codemirror/state";
import { Decoration, EditorView, WidgetType, type DecorationSet } from "@codemirror/view";

// ── Context: focus + highlight attribution ─────────────────────────────────

export type QuoteAttribution = {
  /**
   * `attribution`: 07A two lines · `verify`: 03D "✓ Highlight on p. 4 · matches
   * the PDF" · `bar`: only the highlight color (03B card).
   */
  mode: "attribution" | "verify" | "bar";
  /** "Abernathy et al. 2020, p. 4" (attribution mode). */
  source: string;
  citekey: string;
  /** "p. 4". */
  page: string;
  matches: boolean;
  /** CSS color of the bar (`var(--c-success)` …). */
  color: string;
};

export const setFocused = StateEffect.define<boolean>();
export const setAttribution = StateEffect.define<QuoteAttribution | null>();

export const focusField = StateField.define<boolean>({
  create: () => false,
  update: (v, tr) => {
    for (const e of tr.effects) if (e.is(setFocused)) v = e.value;
    return v;
  },
});

export const attributionField = StateField.define<QuoteAttribution | null>({
  create: () => null,
  update: (v, tr) => {
    for (const e of tr.effects) if (e.is(setAttribution)) v = e.value;
    return v;
  },
});

// ── Widgets ─────────────────────────────────────────────────────────────────

class BulletWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-md-bullet";
    s.textContent = "•";
    s.setAttribute("aria-hidden", "true");
    return s;
  }
  ignoreEvent() {
    return false;
  }
}

class CheckboxWidget extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly at: number,
  ) {
    super();
  }
  eq(o: CheckboxWidget) {
    return o.checked === this.checked && o.at === this.at;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("span");
    box.className = this.checked ? "cm-md-check cm-md-check-on" : "cm-md-check";
    box.setAttribute("role", "checkbox");
    box.setAttribute("aria-checked", String(this.checked));
    // The task text names the checkbox for VoiceOver (07A/02A).
    const label = view.state.doc.lineAt(this.at).text.replace(/^\s*-\s*\[[ xX]\]\s*/, "").trim();
    box.setAttribute("aria-label", label || t("research.task"));
    if (this.checked) {
      box.innerHTML =
        '<svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2.2 5.2l1.8 1.8 3.8-4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    }
    box.addEventListener("mousedown", (e) => {
      e.preventDefault();
      if (view.state.readOnly) return;
      // `at` = position of the "[ ]" marker's inner char.
      const ch = view.state.doc.sliceString(this.at, this.at + 1);
      view.dispatch({
        changes: { from: this.at, to: this.at + 1, insert: ch === " " ? "x" : " " },
        userEvent: "input.task",
      });
    });
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

class AttributionWidget extends WidgetType {
  constructor(readonly a: QuoteAttribution) {
    super();
  }
  eq(o: AttributionWidget) {
    return JSON.stringify(o.a) === JSON.stringify(this.a);
  }
  toDOM() {
    const d = document.createElement("div");
    d.className = `cm-md-attr cm-md-attr-${this.a.mode}`;
    d.style.setProperty("--quote-bar", this.a.color);
    if (this.a.mode === "verify") {
      const line = document.createElement("span");
      line.className = this.a.matches ? "cm-md-verify" : "cm-md-verify cm-md-verify-off";
      line.innerHTML = this.a.matches
        ? '<svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6.2l2.3 2.3L9.5 3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>'
        : "";
      const t = document.createElement("span");
      t.textContent = this.a.matches
        ? `Highlight on ${this.a.page} · matches the PDF`
        : `Highlight on ${this.a.page} · differs from the PDF`;
      line.append(t);
      d.append(line);
    } else {
      const src = document.createElement("span");
      src.className = "cm-md-attr-source";
      src.textContent = `Highlight · ${this.a.source}`;
      const key = document.createElement("span");
      key.className = "cm-md-attr-key";
      key.textContent = `@${this.a.citekey}`;
      d.append(src, key);
    }
    return d;
  }
  ignoreEvent() {
    return true;
  }
}

// ── Decorations ─────────────────────────────────────────────────────────────

const hidden = Decoration.replace({});
const mark = (cls: string) => Decoration.mark({ class: cls });
const line = (cls: string) => Decoration.line({ class: cls });

export const CITE_RE = /(^|[^\w@\\])@([A-Za-z][\w:.-]*[\w])/g;
const LIST_LINE = /^\s*([-*+]|\d+[.)]) /;
export const WIKI_RE = /\[\[([^\]\n]+?)\]\]/g;

function activeLines(state: EditorState): Set<number> {
  const out = new Set<number>();
  if (!state.field(focusField, false) || state.readOnly) return out;
  for (const r of state.selection.ranges) {
    const a = state.doc.lineAt(r.from).number;
    const b = state.doc.lineAt(r.to).number;
    for (let n = a; n <= b; n++) out.add(n);
  }
  return out;
}

type Built = { deco: DecorationSet; atomic: RangeSet<Decoration> };

function build(state: EditorState): Built {
  const deco: Range<Decoration>[] = [];
  const atomic: Range<Decoration>[] = [];
  const doc = state.doc;
  const active = activeLines(state);
  const isActive = (pos: number) => active.has(doc.lineAt(pos).number);
  const attribution = state.field(attributionField, false) ?? null;
  const tree = ensureSyntaxTree(state, doc.length, 200);
  /** Ranges where @cites / [[links]] are not recognized (code). */
  const code: Array<[number, number]> = [];
  let firstQuoteDone = false;

  const hideMark = (from: number, to: number) => {
    if (to > from && !isActive(from)) deco.push(hidden.range(from, to));
  };

  tree?.iterate({
    enter: (n) => {
      const name = n.name;
      const h = /^ATXHeading(\d)$/.exec(name);
      if (h) {
        const level = Number(h[1]);
        deco.push(
          line(level >= 4 ? "cm-md-h cm-md-eyebrow" : `cm-md-h cm-md-h${level}`).range(
            doc.lineAt(n.from).from,
          ),
        );
        return;
      }
      switch (name) {
        case "HeaderMark": {
          // "## " incl. the following space.
          const after = doc.sliceString(n.to, n.to + 1) === " " ? n.to + 1 : n.to;
          if (n.from === doc.lineAt(n.from).from) hideMark(n.from, after);
          else hideMark(n.from, n.to); // closing #'s
          return;
        }
        case "Blockquote": {
          const first = doc.lineAt(n.from).number;
          const last = doc.lineAt(n.to).number;
          for (let ln = first; ln <= last; ln++) {
            const l = doc.line(ln);
            const sourceLine = /^\s{0,3}>\s*—\s+@[A-Za-z]/.test(l.text);
            const cls = ["cm-md-quote"];
            if (sourceLine) cls.push("cm-md-quote-attr");
            if (ln === first) cls.push("cm-md-quote-first");
            if (ln === last) cls.push("cm-md-quote-last");
            const attrs =
              !firstQuoteDone && attribution ? { style: `--quote-bar: ${attribution.color}` } : undefined;
            deco.push(Decoration.line({ class: cls.join(" "), attributes: attrs }).range(l.from));
            // The source line shows "@key, p. 4" (no em dash) inside the quote bar.
            if (sourceLine && !isActive(l.from)) {
              const m = /^(\s{0,3}>\s*)—\s+/.exec(l.text);
              if (m) {
                const from = l.from + m[1]!.length;
                deco.push(hidden.range(from, from + 2));
                atomic.push(hidden.range(from, from + 2));
              }
            }
          }
          if (!firstQuoteDone && attribution && attribution.mode !== "bar") {
            deco.push(
              Decoration.widget({ widget: new AttributionWidget(attribution), block: true, side: 1 }).range(
                doc.line(last).to,
              ),
            );
          }
          firstQuoteDone = true;
          return;
        }
        case "QuoteMark": {
          const after = doc.sliceString(n.to, n.to + 1) === " " ? n.to + 1 : n.to;
          if (!isActive(n.from)) {
            deco.push(hidden.range(n.from, after));
            atomic.push(hidden.range(n.from, after));
          }
          return;
        }
        case "ListItem": {
          const l = doc.lineAt(n.from);
          const isTask = /^\s*[-*+]\s+\[[ xX]\]/.test(l.text);
          deco.push(line(isTask ? "cm-md-li cm-md-task" : "cm-md-li").range(l.from));
          return;
        }
        case "ListMark": {
          const text = doc.sliceString(n.from, n.to);
          const l = doc.lineAt(n.from);
          const rest = doc.sliceString(n.to, l.to);
          const task = /^(\s+)\[([ xX])\]( ?)/.exec(rest);
          if (task && /^[-*+]$/.test(text)) {
            const inner = n.to + task[1]!.length + 1;
            const end = n.to + task[0].length;
            const checked = task[2] !== " ";
            const w = Decoration.replace({ widget: new CheckboxWidget(checked, inner) });
            deco.push(w.range(n.from, end));
            atomic.push(w.range(n.from, end));
            if (checked && end < l.to) deco.push(mark("cm-md-done").range(end, l.to));
            return;
          }
          if (/^[-*+]$/.test(text)) {
            const end = doc.sliceString(n.to, n.to + 1) === " " ? n.to + 1 : n.to;
            const w = Decoration.replace({ widget: new BulletWidget() });
            deco.push(w.range(n.from, end));
            atomic.push(w.range(n.from, end));
          } else {
            deco.push(mark("cm-md-olmark").range(n.from, n.to));
          }
          return;
        }
        case "Task":
          return;
        case "Emphasis":
          deco.push(mark("cm-md-em").range(n.from, n.to));
          return;
        case "StrongEmphasis":
          deco.push(mark("cm-md-strong").range(n.from, n.to));
          return;
        case "Strikethrough":
          deco.push(mark("cm-md-strike").range(n.from, n.to));
          return;
        case "EmphasisMark":
        case "StrikethroughMark":
          hideMark(n.from, n.to);
          return;
        case "InlineCode":
          code.push([n.from, n.to]);
          deco.push(mark("cm-md-code").range(n.from, n.to));
          return;
        case "CodeMark":
          if (n.node.parent?.name === "InlineCode") hideMark(n.from, n.to);
          return;
        case "FencedCode":
        case "CodeBlock": {
          code.push([n.from, n.to]);
          const a = doc.lineAt(n.from).number;
          const b = doc.lineAt(n.to).number;
          for (let ln = a; ln <= b; ln++) deco.push(line("cm-md-codeblock").range(doc.line(ln).from));
          return false;
        }
        case "Link": {
          const text = doc.sliceString(n.from, n.to);
          if (text.startsWith("[[") || doc.sliceString(n.from - 1, n.from) === "[") return false;
          deco.push(mark("cm-md-link").range(n.from, n.to));
          return;
        }
        case "LinkMark":
        case "URL":
        case "LinkTitle":
          if (n.node.parent?.name === "Link") hideMark(n.from, n.to);
          return;
        case "HorizontalRule":
          deco.push(line("cm-md-hr").range(doc.lineAt(n.from).from));
          return;
      }
      return;
    },
  });

  // Blank lines take the design's block spacing: 6 px under a heading (07A "Why it
  // matters for RQ2" → bullets), 11 px between two lists (bullets → checklist).
  for (let ln = 2; ln < doc.lines; ln++) {
    const l = doc.line(ln);
    if (l.length || isActive(l.from)) continue;
    const prev = doc.line(ln - 1).text;
    const next = doc.line(ln + 1).text;
    if (/^#{1,6} /.test(prev) && next.trim()) deco.push(line("cm-md-gap-heading").range(l.from));
    else if (LIST_LINE.test(prev) && LIST_LINE.test(next)) deco.push(line("cm-md-gap-list").range(l.from));
  }

  // @cites and [[links]] (outside code).
  const inCode = (pos: number) => code.some(([a, b]) => pos >= a && pos < b);
  const text = doc.toString();
  for (const m of text.matchAll(WIKI_RE)) {
    const from = m.index!;
    const to = from + m[0].length;
    if (inCode(from)) continue;
    deco.push(
      Decoration.mark({ class: "cm-md-wiki", attributes: { "data-note": m[1]! } }).range(from + 2, to - 2),
    );
    hideMark(from, from + 2);
    hideMark(to - 2, to);
  }
  for (const m of text.matchAll(CITE_RE)) {
    const from = m.index! + m[1]!.length;
    const to = from + 1 + m[2]!.length;
    if (inCode(from)) continue;
    deco.push(Decoration.mark({ class: "cm-md-cite", attributes: { "data-cite": m[2]! } }).range(from, to));
  }

  return { deco: Decoration.set(deco, true), atomic: Decoration.set(atomic, true) };
}

const previewField = StateField.define<Built>({
  create: (state) => build(state),
  update(v, tr) {
    const refocus = tr.effects.some((e) => e.is(setFocused) || e.is(setAttribution));
    if (tr.docChanged || tr.selection || refocus || tr.reconfigured) return build(tr.state);
    return v;
  },
  provide: (f) => [
    EditorView.decorations.from(f, (b) => b.deco),
    EditorView.atomicRanges.of((view) => view.state.field(f).atomic),
  ],
});

/** The live preview (needs the markdown language in the editor). */
export function livePreview(): Extension {
  return [
    focusField,
    attributionField,
    previewField,
    EditorView.focusChangeEffect.of((_state, focusing) => setFocused.of(focusing)),
  ];
}

/** Cite key at a document position (hover, ⌘-click). */
export function citeAt(state: EditorState, pos: number): { key: string; from: number; to: number } | null {
  const l = state.doc.lineAt(pos);
  for (const m of l.text.matchAll(CITE_RE)) {
    const from = l.from + m.index! + m[1]!.length;
    const to = from + 1 + m[2]!.length;
    if (pos >= from && pos <= to) return { key: m[2]!, from, to };
  }
  return null;
}

/** `[[Title]]` at a document position. */
export function wikiAt(state: EditorState, pos: number): { title: string; from: number; to: number } | null {
  const l = state.doc.lineAt(pos);
  for (const m of l.text.matchAll(WIKI_RE)) {
    const from = l.from + m.index!;
    const to = from + m[0].length;
    if (pos >= from && pos <= to) return { title: m[1]!.split("|")[0]!.trim(), from, to };
  }
  return null;
}
