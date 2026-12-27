/**
 * Live-preview theme. Sizes come from CSS variables set by the host
 * (`NoteBody.module.css` variants): 07A `note` 15/23 · 03D `window` 15/24 ·
 * 03B `card` 13.5/20. Values from Paper (07A JRE-0, 03D MNA-0, 03B LAM-0).
 */
import { EditorView } from "@codemirror/view";

export const noteTheme = EditorView.theme({
  "&": {
    color: "var(--note-color, var(--c-text))",
    fontSize: "var(--note-fs, 15px)",
    backgroundColor: "transparent",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--f-ui)",
    lineHeight: "var(--note-lh, 23px)",
    overflow: "visible",
  },
  ".cm-content": { padding: "0", caretColor: "var(--c-accent)" },
  ".cm-line": { padding: "0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--c-accent)", borderLeftWidth: "1.5px" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--c-editor-selection) !important",
  },

  // Headings (H2 18/24 bold −0.01em, 07A "Why it matters for RQ2").
  ".cm-md-h": { fontWeight: "var(--w-bold)", color: "var(--c-text)" },
  ".cm-md-h1": { fontSize: "22px", lineHeight: "28px", letterSpacing: "-0.015em", paddingTop: "6px" },
  ".cm-md-h2": {
    fontSize: "var(--note-h2-fs, 18px)",
    lineHeight: "var(--note-h2-lh, 24px)",
    letterSpacing: "-0.01em",
    paddingTop: "5px",
    paddingBottom: "2px",
  },
  ".cm-md-h3": { fontSize: "15px", lineHeight: "22px", fontWeight: "var(--w-semibold)", paddingTop: "3px" },
  // H4+: eyebrow (03D "OPEN QUESTION FOR PROF. WEBER": 11/14 510 +0.06em uppercase).
  ".cm-md-eyebrow": {
    fontSize: "11px",
    lineHeight: "14px",
    fontWeight: "var(--w-medium)",
    letterSpacing: "0.06em",
    textTransform: "uppercase",
    color: "var(--c-text-3)",
    paddingTop: "8px",
    paddingBottom: "6px",
  },

  ".cm-md-gap-heading": { lineHeight: "6px", height: "6px" },
  ".cm-md-gap-list": { lineHeight: "11px", height: "11px" },
  ".cm-md-strong": { fontWeight: "var(--w-bold)" },
  ".cm-md-em": { fontStyle: "italic" },
  ".cm-md-strike": { textDecorationLine: "line-through", textDecorationThickness: "1px" },
  ".cm-md-code": { fontFamily: "var(--f-code)", fontSize: "0.88em", color: "var(--c-text-2)" },
  ".cm-md-codeblock": { fontFamily: "var(--f-code)", fontSize: "13px", backgroundColor: "var(--c-field)" },
  ".cm-md-link": { color: "var(--c-accent)" },
  ".cm-md-hr": { color: "var(--c-text-4)" },

  // Bullets (• 15/23 #8A8A8E in a 14 px slot, gap 10) and tasks (16 px box, gap 10).
  ".cm-md-li": { paddingLeft: "24px !important", textIndent: "-24px", paddingBlock: "3px !important" },
  ".cm-md-task": { paddingBlock: "4px !important" },
  ".cm-md-bullet": {
    display: "inline-block",
    width: "24px",
    textIndent: "0",
    color: "var(--c-text-4)",
  },
  ".cm-md-olmark": { color: "var(--c-text-4)" },
  ".cm-md-check": {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    width: "16px",
    height: "16px",
    marginRight: "10px",
    verticalAlign: "-2px",
    textIndent: "0",
    borderRadius: "5px",
    backgroundColor: "var(--c-bg)",
    boxShadow: "inset 0 0 0 1px var(--c-text-5)",
    color: "var(--c-bg)",
    cursor: "default",
  },
  ".cm-md-check-on": { backgroundColor: "var(--c-accent)", boxShadow: "none" },
  ".cm-md-done": {
    color: "var(--c-text-4)",
    textDecorationLine: "line-through",
    textDecorationThickness: "1px",
  },
  ".cm-md-done .cm-md-match, .cm-md-match .cm-md-done": { color: "var(--c-accent)" },

  // Blockquote: serif with a 3 px bar (07A 18/26, gap 14).
  ".cm-md-quote": {
    fontFamily: "var(--f-serif)",
    fontSize: "var(--note-quote-fs, 18px)",
    lineHeight: "var(--note-quote-lh, 26px)",
    color: "var(--c-text)",
    paddingLeft: "var(--note-quote-indent, 17px) !important",
    backgroundImage: "linear-gradient(var(--quote-bar, var(--c-text-5)), var(--quote-bar, var(--c-text-5)))",
    backgroundSize: "3px 100%",
    backgroundRepeat: "no-repeat",
  },
  ".cm-md-quote-first": { borderTopLeftRadius: "2px" },
  // Source line inside a pasted quote block: "@key, p. 4" blue, sans, inside the bar.
  ".cm-md-quote-attr": {
    fontFamily: "var(--f-ui)",
    fontSize: "12px",
    lineHeight: "18px",
    fontWeight: "var(--w-medium)",
    color: "var(--c-accent)",
  },
  ".cm-md-attr": {
    paddingLeft: "var(--note-quote-indent, 17px)",
    paddingTop: "6px",
    paddingBottom: "2px",
    backgroundImage: "linear-gradient(var(--quote-bar), var(--quote-bar))",
    backgroundSize: "3px 100%",
    backgroundRepeat: "no-repeat",
    fontFamily: "var(--f-ui)",
    fontSize: "12px",
    lineHeight: "18px",
    color: "var(--c-text-3)",
    display: "flex",
    flexDirection: "column",
  },
  ".cm-md-attr-key": { color: "var(--c-accent)", fontFamily: "var(--f-code)", fontSize: "11.5px" },
  ".cm-md-attr-verify": { paddingTop: "8px", paddingBottom: "4px" },
  ".cm-md-verify": {
    display: "inline-flex",
    alignItems: "center",
    gap: "6px",
    lineHeight: "16px",
    color: "var(--c-text-3)",
  },
  ".cm-md-verify svg": { color: "var(--c-success)" },
  ".cm-md-verify-off": { color: "var(--c-warning-text)" },

  // @cites and [[links]].
  ".cm-md-cite": { color: "var(--c-accent)", fontWeight: "var(--w-medium)" },
  ".cm-md-wiki": { color: "var(--c-accent)" },

  // 07B matches.
  ".cm-md-match": { color: "var(--c-accent)", fontWeight: "var(--w-bold)" },
  // The current match is tinted once the user steps through matches (⌃ ⌄, Enter).
  ".cm-md-match-current": { backgroundColor: "var(--c-accent-wash)", borderRadius: "3px" },

  // Popovers (completion, cite hover): glass, radius 14.
  ".cm-tooltip": {
    border: "none",
    borderRadius: "var(--r-pop)",
    background: "var(--glass-pop-bg)",
    backdropFilter: "var(--glass-blur)",
    WebkitBackdropFilter: "var(--glass-blur)",
    boxShadow: "var(--sh-glass-pop)",
    overflow: "hidden",
  },
  ".cm-tooltip.cm-note-complete > ul": {
    fontFamily: "var(--f-ui)",
    maxHeight: "280px",
    minWidth: "280px",
    maxWidth: "420px",
    padding: "6px",
  },
  ".cm-tooltip.cm-note-complete > ul > li": {
    display: "flex",
    alignItems: "baseline",
    gap: "8px",
    padding: "5px 8px",
    borderRadius: "8px",
    fontSize: "13px",
    lineHeight: "18px",
    color: "var(--c-text)",
  },
  ".cm-tooltip.cm-note-complete > ul > li[aria-selected]": {
    background: "var(--c-accent)",
    color: "var(--c-bg)",
  },
  ".cm-tooltip.cm-note-complete .cm-completionLabel": {
    flex: "1",
    minWidth: "0",
    overflow: "hidden",
    textOverflow: "ellipsis",
  },
  ".cm-tooltip.cm-note-complete .cm-completionDetail": {
    fontFamily: "var(--f-code)",
    fontStyle: "normal",
    fontSize: "11.5px",
    color: "var(--c-accent)",
    marginLeft: "0",
  },
  ".cm-tooltip.cm-note-complete li[aria-selected] .cm-completionDetail": { color: "inherit" },
  ".cm-tooltip.cm-completionInfo": { padding: "6px 10px", fontSize: "12px", color: "var(--c-text-3)" },
});
