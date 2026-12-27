/**
 * Quote paste in notes (Issue 11 §4): the note's own Markdown quote format with
 * paper and page. Only in note prose, only when the clipboard still holds the
 * clean text copied in the reader; code and other files stay plain.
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
  addPaperToProject,
  findInsertedRange,
  keyResolves,
} from "~/features/research/quotePaste";
import { askAddToLibrary } from "~/features/research/QuotePasteCard";

let plainPaste = false;
let plainTimer: ReturnType<typeof setTimeout> | undefined;

function markPlainPaste() {
  plainPaste = true;
  clearTimeout(plainTimer);
  plainTimer = setTimeout(() => (plainPaste = false), 250);
}

function takePlainPaste(): boolean {
  const v = plainPaste;
  plainPaste = false;
  return v;
}

function anchorAt(view: EditorView, pos: number) {
  try {
    const c = view.coordsAtPos(pos);
    if (c) return { x: c.left, y: c.bottom, width: 1, height: 1 };
  } catch {
    // Layout is not measured yet (tests): fall back to a safe spot.
  }
  return { x: 80, y: 80, width: 1, height: 1 };
}

function insertAt(view: EditorView, from: number, to: number, text: string) {
  const at = Math.min(from, view.state.doc.length);
  const end = Math.min(Math.max(to, at), view.state.doc.length);
  view.dispatch({
    changes: { from: at, to: end, insert: text },
    selection: { anchor: at + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
  return at;
}

async function pastePlainAction(
  view: EditorView,
  source: CopiedQuote,
  near: number,
  inserted: string,
): Promise<boolean> {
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
  from: number,
  to: number,
) {
  let resolved = (await resolveCopiedQuote(source)) ?? source;
  const exists = await keyResolves(projectId, resolved.citekey);
  if (!exists) {
    if (resolved.projectId === projectId) {
      toast.show({ title: t("research.quote.notInLibrary"), tone: "error" });
      return;
    }
    const choice = await askAddToLibrary(anchorAt(view, from), resolved);
    if (choice === "cancel") return;
    if (choice === "plain") {
      insertAt(view, from, to, plainInsertion(resolved));
      return;
    }
    const added = await addPaperToProject(resolved, projectId);
    if (!added || !(await keyResolves(projectId, resolved.citekey))) {
      toast.show({ title: t("research.quote.couldntAdd"), tone: "error" });
      return;
    }
    resolved = (await resolveCopiedQuote(resolved)) ?? resolved;
  }
  const inserted = noteQuoteMarkdown(resolved);
  const at = insertAt(view, from, to, inserted);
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
}

/** CodeMirror extension for editable note bodies. */
export function notePasteExtension(projectId: () => string): Extension {
  return EditorView.domEventHandlers({
    keydown(event) {
      if ((event.metaKey || event.ctrlKey) && event.shiftKey && !event.altKey && event.key.toLowerCase() === "v") {
        markPlainPaste();
      } else if (!event.metaKey && !event.ctrlKey) {
        plainPaste = false;
      }
      return false;
    },
    paste(event, view) {
      const data = event.clipboardData;
      const text = data?.getData("text/plain") ?? "";
      if (takePlainPaste()) return false;
      const source = copiedQuote();
      if (!source || !clipboardMatches(source, text)) return false;
      const sel = view.state.selection.main;
      if (!notePasteAllowed(view.state.doc.toString(), sel.from)) return false;
      event.preventDefault();
      void insertNoteQuote(view, projectId(), source, sel.from, sel.to);
      return true;
    },
  });
}
