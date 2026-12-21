/**
 * What the note editor needs from the rest of the app: `[[` titles, opening
 * notes by title, papers (reader / library), URLs, and the highlight behind a
 * quote (attribution + bar color).
 */
import { toast } from "~/components/Toast";
import { openExternal } from "~/features/preview/platform";
import { openPaper as openReader, type ReaderTarget } from "~/features/reader/api";
import { call, commands, events, inTauri, type HighlightColor, type NoteDetail } from "~/ipc/client";
import { router } from "~/shell/router";
import type { CompletionDeps } from "./editor/completion";
import type { InteractionDeps } from "./editor/interactions";
import type { QuoteAttribution } from "./editor/livePreview";
import { pageLabel, sourceDetail } from "./model";
import { noteTitles, rememberSelection } from "./store";
import { notesWindowParams } from "./window";

export const HIGHLIGHT_BAR: Record<HighlightColor, string> = {
  yellow: "var(--c-hl-yellow)",
  green: "var(--c-success)",
  blue: "var(--c-hl-blue)",
  pink: "var(--c-hl-pink)",
};

/** Open a paper in the reader (optionally at a page / highlight). */
export function openPaper(projectId: string, citekey: string, target: ReaderTarget = {}) {
  // The Notes window (03D) has no reader: the main window opens it and comes to the front.
  if (notesWindowParams()) {
    if (inTauri)
      void events.windowOpenPaper.emit({
        project_id: projectId,
        citekey,
        page: target.page ?? null,
        highlight_id: target.highlightId ?? null,
      });
    return;
  }
  openReader(projectId, citekey, target);
}

/** Show a note in the Notes view (07A). */
export function openNoteInView(projectId: string, id: string) {
  rememberSelection(`07A:${projectId}`, { projectId, id });
  router.navigate({ kind: "project", projectId, view: "notes" });
}

export function noteDeps(o: {
  projectId: () => string;
  selfTitle: () => string;
  openNote: (id: string) => void;
}) {
  const completion: CompletionDeps = {
    projectId: o.projectId,
    titles: noteTitles,
    selfTitle: o.selfTitle,
  };
  const interactions: InteractionDeps = {
    projectId: o.projectId,
    openNote: (title) =>
      void noteTitles(o.projectId()).then((list) => {
        const t = title.toLowerCase();
        const hit = list.find((n) => n.title.toLowerCase() === t);
        if (hit) o.openNote(hit.id);
        else toast.show({ title: `No note called “${title}”`, tone: "info" });
      }),
    openPaper: (key) => openPaper(o.projectId(), key),
    showInLibrary: (key) =>
      router.navigate({ kind: "project", projectId: o.projectId(), view: "library", params: { paper: key } }),
    openUrl: (url) => void openExternal(url),
  };
  return { completion, interactions };
}

/** Attribution of the note's quote (07A two lines, 03D verification) with the highlight's color. */
export async function quoteAttribution(
  d: NoteDetail,
  mode: QuoteAttribution["mode"],
): Promise<QuoteAttribution | null> {
  const h = d.highlight;
  const p = d.item.paper;
  if (!h || !p) return null;
  let color = HIGHLIGHT_BAR.green;
  const r = await call(commands.highlightsList(d.item.project_id, h.citekey));
  if (r.ok) {
    const dto = r.data.find((x) => x.id === h.highlight_id);
    if (dto) color = HIGHLIGHT_BAR[dto.color];
  }
  return {
    mode,
    source: sourceDetail({ ...p, page: h.page }),
    citekey: h.citekey,
    page: pageLabel(h.page) ?? "",
    matches: h.matches_pdf,
    color,
  };
}
