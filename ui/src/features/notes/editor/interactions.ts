/**
 * Pointer interactions of the note editor: hover on `@key` → paper popover
 * (title, authors · venue year, first highlight, Open / Show in Library),
 * ⌘-click on `[[Title]]` opens the note, ⌘-click on `@key` opens the paper,
 * ⌘-click on a markdown link opens it in the browser.
 */
import type { Extension } from "@codemirror/state";
import { EditorView, hoverTooltip } from "@codemirror/view";
import { cachedPaper, paperPopoverTheme, renderPaperPopover } from "~/features/research/paperPopover";
import { citeAt, wikiAt } from "./livePreview";

export type InteractionDeps = {
  projectId: () => string;
  openNote: (title: string) => void;
  openPaper: (citekey: string) => void;
  showInLibrary: (citekey: string) => void;
  openUrl: (url: string) => void;
};

export const CITE_HOVER_MS = 350;

export function noteInteractions(deps: InteractionDeps): Extension {
  const hover = hoverTooltip(
    async (view, pos) => {
      const c = citeAt(view.state, pos);
      if (!c) return null;
      const d = await cachedPaper(deps.projectId(), c.key);
      return {
        pos: c.from,
        end: c.to,
        above: false,
        create: () => ({
          dom: renderPaperPopover(c.key, d, { open: deps.openPaper, showInLibrary: deps.showInLibrary }),
        }),
      };
    },
    { hoverTime: CITE_HOVER_MS },
  );

  const clicks = EditorView.domEventHandlers({
    mousedown(e, view) {
      if (!(e.metaKey || e.ctrlKey) || e.button !== 0) return false;
      const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
      if (pos == null) return false;
      const w = wikiAt(view.state, pos);
      if (w) {
        e.preventDefault();
        deps.openNote(w.title);
        return true;
      }
      const c = citeAt(view.state, pos);
      if (c) {
        e.preventDefault();
        deps.openPaper(c.key);
        return true;
      }
      const line = view.state.doc.lineAt(pos);
      for (const m of line.text.matchAll(/\[[^\]]*\]\((\S+?)\)|https?:\/\/\S+/g)) {
        const from = line.from + m.index!;
        if (pos >= from && pos <= from + m[0].length) {
          e.preventDefault();
          deps.openUrl(m[1] ?? m[0]);
          return true;
        }
      }
      return false;
    },
  });

  return [hover, clicks, paperPopoverTheme];
}
