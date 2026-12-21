/**
 * CodeMirror 6 extension: Typst highlighting via the incremental wasm tree
 * (visible ranges only) plus a fold service for heading sections and blocks.
 */
import { foldService } from "@codemirror/language";
import { RangeSetBuilder, StateEffect, type EditorState, type Extension, type Text } from "@codemirror/state";
import {
  Decoration,
  ViewPlugin,
  type DecorationSet,
  type EditorView,
  type ViewUpdate,
} from "@codemirror/view";
import s from "./syntax.module.css";
import { TAGS, type SyntaxTag } from "./tags";
import { TypstTree, type FoldRange } from "./tree";
import { loadSyntax, syntaxLoaded } from "./wasm";

/** Dispatched once the wasm module is ready so the plugin redraws. */
const syntaxReady = StateEffect.define<null>();

const marks = Object.fromEntries(
  TAGS.map((t) => [t, s[t] ? Decoration.mark({ class: s[t] }) : null]),
) as Record<SyntaxTag, Decoration | null>;

/** Doc → the plugin whose tree describes it (for the fold service). */
const trees = new WeakMap<Text, SyntaxPlugin>();

class SyntaxPlugin {
  decorations: DecorationSet = Decoration.none;
  private tree: TypstTree | null = null;
  private destroyed = false;
  private folds: { doc: Text; ranges: FoldRange[] } | null = null;

  constructor(private view: EditorView) {
    if (syntaxLoaded()) {
      this.attach(view.state.doc);
      this.decorations = this.build(view);
    } else {
      void loadSyntax().then(() => {
        if (this.destroyed) return;
        this.attach(this.view.state.doc);
        this.view.dispatch({ effects: syntaxReady.of(null) });
      });
    }
  }

  private attach(doc: Text) {
    this.tree = new TypstTree(doc.toString());
    trees.set(doc, this);
  }

  update(u: ViewUpdate) {
    if (!this.tree) return;
    if (u.docChanged) {
      this.tree.applyChanges(u.changes);
      trees.set(u.state.doc, this);
    }
    const ready = u.transactions.some((tr) => tr.effects.some((e) => e.is(syntaxReady)));
    if (u.docChanged || u.viewportChanged || ready) this.decorations = this.build(u.view);
  }

  private build(view: EditorView): DecorationSet {
    const tree = this.tree;
    const ranges = view.visibleRanges;
    if (!tree || ranges.length === 0) return Decoration.none;
    const doc = view.state.doc;
    // One window over all visible ranges keeps the spans sorted for the builder.
    const from = ranges[0]!.from;
    const to = ranges[ranges.length - 1]!.to;
    const builder = new RangeSetBuilder<Decoration>();
    for (const span of tree.highlight(from, to, (a, b) => doc.sliceString(a, b))) {
      const mark = marks[span.tag];
      if (mark && span.to <= doc.length) builder.add(span.from, span.to, mark);
    }
    return builder.finish();
  }

  /** Fold ranges of `doc` (cached per document version). */
  foldRanges(doc: Text): FoldRange[] {
    if (!this.tree) return [];
    if (this.folds?.doc !== doc) {
      this.folds = { doc, ranges: this.tree.foldRanges((a, b) => doc.sliceString(a, b)) };
    }
    return this.folds.ranges;
  }

  destroy() {
    this.destroyed = true;
    this.tree?.free();
    this.tree = null;
  }
}

const syntaxPlugin = ViewPlugin.fromClass(SyntaxPlugin, { decorations: (p) => p.decorations });

/** First fold range starting on the line `lineStart..lineEnd` and ending after it. */
export function foldOnLine(
  ranges: readonly FoldRange[],
  lineStart: number,
  lineEnd: number,
): FoldRange | null {
  // Binary search for the first range with from >= lineStart.
  let lo = 0;
  let hi = ranges.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (ranges[mid]!.from < lineStart) lo = mid + 1;
    else hi = mid;
  }
  for (let i = lo; i < ranges.length && ranges[i]!.from <= lineEnd; i++) {
    if (ranges[i]!.to > lineEnd) return ranges[i]!;
  }
  return null;
}

const typstFolds = foldService.of((state: EditorState, lineStart: number, lineEnd: number) => {
  const plugin = trees.get(state.doc);
  if (!plugin) return null;
  return foldOnLine(plugin.foldRanges(state.doc), lineStart, lineEnd);
});

/** Typst highlighting (visible range, incremental) + folding by headings/blocks. */
export function typstSyntax(): Extension {
  return [syntaxPlugin, typstFolds];
}
