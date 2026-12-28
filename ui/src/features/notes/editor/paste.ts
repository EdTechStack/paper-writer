/**
 * Quote paste in notes (Issue 11 §4): the note's own Markdown quote format with
 * the paper key and page inside the quote block. Only in note prose, only when
 * the clipboard still holds text copied in the reader; code stays plain.
 */
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { toast } from "~/components";
import { t } from "~/i18n";
import {
  clipboardMatches,
  copiedQuote,
  noteQuoteMarkdown,
  plainInsertion,
  quoteToastTitle,
  resolveCopiedQuote,
  type CopiedQuote,
} from "~/features/research/copiedQuote";
import { notePasteAllowed } from "~/features/research/pasteContext";
import {
  pasteRangeExtension,
  pasteRangeLive,
  releasePasteRange,
  trackPasteRange,
  type TrackedPasteRange,
} from "~/features/research/pasteRange";
import {
  addPaperToProject,
  anchorAt,
  consumePlainPaste,
  findInsertedRange,
  insertPlainText,
  keyResolves,
  paperInProject,
  toastPasteRangeLost,
  toastPlainWithoutCitation,
  trackPlainPasteKey,
} from "~/features/research/quotePaste";
import { askAddToLibrary } from "~/features/research/QuotePasteCard";

async function pastePlainAction(
  view: EditorView,
  source: CopiedQuote,
  near: number,
  inserted: string,
): Promise<boolean> {
  if (!view.dom.isConnected) {
    toast.show({
      title: t("research.quote.plainChangedTitle"),
      meta: t("research.quote.plainChangedMeta"),
      tone: "info",
    });
    return false;
  }
  const text = view.state.doc.toString();
  const from = findInsertedRange(text, inserted, near);
  if (from < 0) {
    toast.show({
      title: t("research.quote.plainChangedTitle"),
      meta: t("research.quote.plainChangedMeta"),
      tone: "info",
    });
    return false;
  }
  view.dispatch({
    changes: { from, to: from + inserted.length, insert: plainInsertion(source) },
    userEvent: "input.paste",
  });
  toast.show({ title: t("research.quote.plainDone"), tone: "success" });
  return true;
}

async function insertNoteQuote(
  view: EditorView,
  projectId: string,
  source: CopiedQuote,
  tracked: TrackedPasteRange,
) {
  try {
    let resolved = (await resolveCopiedQuote(source)) ?? source;
    if (!pasteRangeLive(view, tracked)) return toastPasteRangeLost();
    const status = await paperInProject(projectId, resolved);
    if (!pasteRangeLive(view, tracked)) return toastPasteRangeLost();
    let plainReason: string | null = null;
    if (status !== "same") {
      if (resolved.projectId === projectId) {
        plainReason = t("research.quote.notInLibrary");
      } else {
        const choice = await askAddToLibrary(anchorAt(view, tracked.from), resolved);
        if (choice === "cancel") return;
        if (!pasteRangeLive(view, tracked)) return toastPasteRangeLost();
        if (choice === "plain") {
          insertPlainText(view, tracked.from, tracked.to, plainInsertion(resolved));
          return;
        }
        const added = await addPaperToProject(resolved, projectId);
        if (!pasteRangeLive(view, tracked)) return toastPasteRangeLost();
        if (!added || !(await keyResolves(projectId, resolved.citekey))) {
          plainReason = t("research.quote.reasonAddFailed");
        } else {
          resolved = (await resolveCopiedQuote(resolved)) ?? resolved;
        }
      }
    }
    if (plainReason) {
      if (!pasteRangeLive(view, tracked)) return toastPasteRangeLost();
      insertPlainText(view, tracked.from, tracked.to, plainInsertion(resolved));
      toastPlainWithoutCitation(plainReason);
      return;
    }
    const block = noteQuoteMarkdown(resolved);
    // The block needs its own lines: break first when mid-line, leave a blank line after.
    const atFrom = Math.min(tracked.from, view.state.doc.length);
    const line = view.state.doc.lineAt(atFrom);
    const inserted = `${atFrom > line.from ? "\n" : ""}${block}\n\n`;
    const at = insertPlainText(view, tracked.from, tracked.to, inserted);
    toast.show({
      title: quoteToastTitle(resolved),
      meta: t("research.quote.noteSaved"),
      actions: [
        {
          label: t("research.quote.pastePlain"),
          onClick: () => void pastePlainAction(view, resolved, at, inserted),
        },
      ],
    });
  } finally {
    releasePasteRange(view, tracked);
  }
}

/** CodeMirror extension for editable note bodies. */
export function notePasteExtension(projectId: () => string): Extension {
  return [
    pasteRangeExtension(),
    EditorView.domEventHandlers({
      keydown(event) {
        trackPlainPasteKey(event);
        return false;
      },
      paste(event, view) {
        const data = event.clipboardData;
        const text = data?.getData("text/plain") ?? "";
        if (consumePlainPaste()) return false;
        const source = copiedQuote();
        if (!source || !clipboardMatches(source, text)) return false;
        const sel = view.state.selection.main;
        if (!notePasteAllowed(view.state.doc.toString(), sel.from)) return false;
        event.preventDefault();
        const tracked = trackPasteRange(view, sel.from, sel.to);
        void insertNoteQuote(view, projectId(), source, tracked);
        return true;
      },
    }),
  ];
}
