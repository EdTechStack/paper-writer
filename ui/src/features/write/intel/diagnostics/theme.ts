/**
 * 03E styling (Paper `MOO-0`): error line `--c-editor-error-line` with a red
 * 600 line number, `underline 1px wavy` in `--c-danger` / `--c-warning`, and
 * the inline card. Specificity beats the editor's active-line styles.
 */
import { EditorView } from "@codemirror/view";

export const diagnosticsTheme = EditorView.theme({
  ".tw-diag-mark": {
    textDecorationLine: "underline",
    textDecorationStyle: "wavy",
    textDecorationThickness: "1px",
    textUnderlinePosition: "from-font",
    textDecorationSkipInk: "none",
  },
  ".tw-diag-error": { textDecorationColor: "var(--c-danger)" },
  ".tw-diag-warning": { textDecorationColor: "var(--c-warning)" },
  "& .cm-line.tw-diag-line-error": { background: "var(--c-editor-error-line)" },
  "&.cm-editor .cm-gutterElement.tw-diag-gutter-error": {
    color: "var(--c-danger)",
    fontWeight: "var(--w-semibold)",
    background: "var(--c-editor-error-line)",
  },
  ".tw-diag-cardRow": {
    padding: "6px 28px 10px 0",
    fontFamily: "var(--f-ui)",
    whiteSpace: "normal",
    lineHeight: "normal",
    cursor: "default",
    WebkitFontSmoothing: "antialiased",
  },
  ".tw-diag-card": {
    boxSizing: "border-box",
    display: "flex",
    flexDirection: "column",
    gap: "6px",
    width: "400px",
    maxWidth: "100%",
    padding: "11px 14px 12px",
    borderLeft: "2px solid var(--c-danger)",
    borderRadius: "10px",
    background: "var(--c-bg)",
    boxShadow: "var(--sh-diag-card)",
  },
  ".tw-diag-card-warning": { borderLeftColor: "var(--c-warning)" },
  ".tw-diag-cardTitle": {
    fontSize: "13px",
    lineHeight: "18px",
    fontWeight: "var(--w-semibold)",
    color: "var(--c-text)",
    overflowWrap: "anywhere",
  },
  ".tw-diag-toggle": { cursor: "pointer" },
  ".tw-diag-code": { fontFamily: "var(--f-code)", fontSize: "12px", fontWeight: "var(--w-medium)" },
  ".tw-diag-cardBody": {
    fontSize: "12.5px",
    lineHeight: "17px",
    color: "var(--c-text-2)",
    overflowWrap: "anywhere",
  },
  ".tw-diag-suggestion": { fontFamily: "var(--f-code)", fontSize: "12px", color: "var(--c-accent)" },
  ".tw-diag-details": {
    fontFamily: "var(--f-code)",
    fontSize: "11px",
    lineHeight: "16px",
    color: "var(--c-text-3)",
    whiteSpace: "pre-wrap",
    overflowWrap: "anywhere",
  },
  ".tw-diag-actions": { display: "flex", alignItems: "center", gap: "16px", paddingTop: "4px" },
  ".tw-diag-link": {
    padding: "0",
    border: "none",
    background: "none",
    color: "var(--c-accent)",
    font: "inherit",
    fontSize: "12.5px",
    lineHeight: "16px",
    cursor: "pointer",
  },
  ".tw-diag-link:hover": { textDecoration: "underline" },
  ".tw-diag-primary": { fontWeight: "var(--w-semibold)" },
  ".tw-diag-muted": { color: "var(--c-text-3)" },
  ".tw-diag-spacer": { flexGrow: "1" },
  ".tw-diag-kbd": {
    fontFamily: "var(--f-code)",
    fontSize: "11px",
    lineHeight: "16px",
    color: "var(--c-text-4)",
  },
});
