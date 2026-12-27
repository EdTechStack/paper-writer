/**
 * Quote paste in the manuscript editor (Issue 11 §4). CodeMirror's paste event
 * is intercepted only when the clipboard still holds the clean text copied in
 * the reader and the caret is in prose; everything else stays plain text
 * (⇧⌘V, code, math, comments, cite commands, preamble, title fields, search).
 */
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { toast } from "~/components";
import { t } from "~/i18n";
import { loadCitationContext } from "~/features/research/actions";
import {
  clipboardMatches,
  copiedQuote,
  plainInsertion,
  quoteToastTitle,
  resolveCopiedQuote,
  type CopiedQuote,
} from "~/features/research/copiedQuote";
import { citationText } from "~/features/research/format";
import { pasteAllowedAt } from "~/features/research/pasteContext";
import {
  addPaperToProject,
  keyResolves,
  replaceInsertedQuote,
  saveQuoteHighlight,
} from "~/features/research/quotePaste";
import { askAddToLibrary } from "~/features/research/QuotePasteCard";
import type { EditorContext } from "../seams";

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
    // Layout is not measured yet (tests / hidden editor): fall back to a safe spot.
  }
  return { x: 80, y: 80, width: 1, height: 1 };
}

/** The toast action: replace exactly what we inserted with the plain quote text. */
export async function pasteAsPlainText(
  source: CopiedQuote,
  projectId: string,
  path: string,
  near: number,
  inserted: string,
): Promise<boolean> {
  const ok = await replaceInsertedQuote(projectId, path, near, inserted, plainInsertion(source));
  if (ok) toast.show({ title: t("research.quote.plainDone"), tone: "success" });
  else {
    toast.show({
      title: t("research.quote.plainChangedTitle"),
      meta: t("research.quote.plainChangedMeta"),
      tone: "info",
    });
  }
  return ok;
}

async function insertManuscriptQuote(
  view: EditorView,
  ctx: EditorContext,
  source: CopiedQuote,
  from: number,
  to: number,
) {
  const targetProject = ctx.projectId;
  const path = ctx.path();
  let resolved = (await resolveCopiedQuote(source)) ?? source;
  const exists = await keyResolves(targetProject, resolved.citekey);
  if (!exists) {
    if (resolved.projectId === targetProject) {
      toast.show({ title: t("research.quote.notInLibrary"), tone: "error" });
      return;
    }
    const choice = await askAddToLibrary(anchorAt(view, from), resolved);
    if (choice === "cancel") return;
    if (choice === "plain") {
      insertPlain(view, resolved, from, to);
      return;
    }
    const added = await addPaperToProject(resolved, targetProject);
    if (!added || !(await keyResolves(targetProject, resolved.citekey))) {
      toast.show({ title: t("research.quote.couldntAdd"), tone: "error" });
      return;
    }
    resolved = (await resolveCopiedQuote(resolved)) ?? resolved;
  }
  const context = await loadCitationContext(targetProject, path);
  if (!context) {
    toast.show({ title: t("research.quote.notInLibrary"), tone: "error" });
    return;
  }
  const text = citationText({
    context,
    keys: [resolved.citekey],
    pages: resolved.pages,
    quote: resolved.area ? null : resolved.text,
    form: "normal",
  });
  const at = Math.min(from, view.state.doc.length);
  const end = Math.min(Math.max(to, at), view.state.doc.length);
  const line = view.state.doc.lineAt(at).number;
  view.dispatch({
    changes: { from: at, to: end, insert: text },
    selection: { anchor: at + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
  const saved = await saveQuoteHighlight(targetProject, resolved, path, text, line);
  toast.show({
    title: quoteToastTitle(resolved, context),
    meta: saved ? t("research.quote.highlightSaved") : undefined,
    actions: [
      {
        label: t("research.quote.pastePlain"),
        onClick: () => void pasteAsPlainText(resolved, targetProject, path, at, text),
      },
    ],
  });
}

function insertPlain(view: EditorView, source: CopiedQuote, from: number, to: number) {
  const at = Math.min(from, view.state.doc.length);
  const end = Math.min(Math.max(to, at), view.state.doc.length);
  const text = plainInsertion(source);
  view.dispatch({
    changes: { from: at, to: end, insert: text },
    selection: { anchor: at + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
}

/** CodeMirror extension for `.typ` / `.tex` manuscript editors. */
export function quotePasteExtension(ctx: EditorContext): Extension {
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
      const path = ctx.path();
      if (!path.endsWith(".typ") && !path.endsWith(".tex")) return false;
      const sel = view.state.selection.main;
      if (!pasteAllowedAt(view.state.doc.toString(), sel.from, path)) return false;
      event.preventDefault();
      void insertManuscriptQuote(view, ctx, source, sel.from, sel.to);
      return true;
    },
  });
}
