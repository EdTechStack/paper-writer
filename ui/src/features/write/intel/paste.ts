/**
 * Quote paste in the manuscript editor (Issue 11 §4). CodeMirror's paste event
 * is intercepted when the clipboard still holds text copied in the reader:
 * prose gets quote + citation, everything else (⇧⌘V, code, math, comments,
 * cite commands, preamble, title fields, search) stays plain text.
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
import { ensureSyntaxLoaded, pasteAllowedAt } from "~/features/research/pasteContext";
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
  insertPlainText,
  keyResolves,
  paperInProject,
  replaceInsertedQuote,
  saveQuoteHighlight,
  toastPasteRangeLost,
  toastPlainWithoutCitation,
  trackPlainPasteKey,
} from "~/features/research/quotePaste";
import { askAddToLibrary } from "~/features/research/QuotePasteCard";
import type { EditorContext } from "../seams";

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

const stillThere = (view: EditorView, tracked: TrackedPasteRange, ctx: EditorContext, path: string) =>
  pasteRangeLive(view, tracked) && ctx.path() === path;

async function insertManuscriptQuote(
  view: EditorView,
  ctx: EditorContext,
  source: CopiedQuote,
  tracked: TrackedPasteRange,
  path: string,
) {
  const targetProject = ctx.projectId;
  try {
    let resolved = (await resolveCopiedQuote(source)) ?? source;
    if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
    const status = await paperInProject(targetProject, resolved);
    if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
    let plainReason: string | null = null;
    if (status !== "same") {
      if (resolved.projectId === targetProject) {
        plainReason = t("research.quote.notInLibrary");
      } else {
        const choice = await askAddToLibrary(anchorAt(view, tracked.from), resolved);
        if (choice === "cancel") return;
        if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
        if (choice === "plain") {
          insertPlainText(view, tracked.from, tracked.to, plainInsertion(resolved));
          return;
        }
        const added = await addPaperToProject(resolved, targetProject);
        if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
        if (!added || !(await keyResolves(targetProject, resolved.citekey))) {
          plainReason = t("research.quote.reasonAddFailed");
        } else {
          resolved = (await resolveCopiedQuote(resolved)) ?? resolved;
        }
      }
    }
    if (plainReason === null) {
      const context = await loadCitationContext(targetProject, path);
      if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
      if (!context) {
        plainReason = t("research.quote.reasonNoContext");
      } else {
        const text = citationText({
          context,
          keys: [resolved.citekey],
          pages: resolved.pages,
          quote: resolved.area ? null : resolved.text,
          form: "normal",
        });
        const from = tracked.from;
        const line = view.state.doc.lineAt(Math.min(from, view.state.doc.length)).number;
        const at = insertPlainText(view, tracked.from, tracked.to, text);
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
        return;
      }
    }
    if (!stillThere(view, tracked, ctx, path)) return toastPasteRangeLost();
    insertPlainText(view, tracked.from, tracked.to, plainInsertion(resolved));
    toastPlainWithoutCitation(plainReason);
  } finally {
    releasePasteRange(view, tracked);
  }
}

/** CodeMirror extension for `.typ` / `.tex` manuscript editors. */
export function quotePasteExtension(ctx: EditorContext): Extension {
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
        const path = ctx.path();
        if (!path.endsWith(".typ") && !path.endsWith(".tex")) return false;
        const sel = view.state.selection.main;
        event.preventDefault();
        const tracked = trackPasteRange(view, sel.from, sel.to);
        void (async () => {
          const syntaxReady = path.endsWith(".typ") ? await ensureSyntaxLoaded() : true;
          const allowed =
            syntaxReady && stillThere(view, tracked, ctx, path)
              ? pasteAllowedAt(view.state.doc.toString(), tracked.from, path)
              : false;
          if (!allowed) {
            if (stillThere(view, tracked, ctx, path)) insertPlainText(view, tracked.from, tracked.to, text);
            else toastPasteRangeLost();
            releasePasteRange(view, tracked);
            return;
          }
          await insertManuscriptQuote(view, ctx, source, tracked, path);
        })();
        return true;
      },
    }),
  ];
}
