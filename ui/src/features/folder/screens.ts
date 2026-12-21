/**
 * Deep link for the Folder artboard (Paper 03F): Manuscript with chapter 3 in
 * the editor, the Folder pane on the right, `refs.bib` selected and its context
 * menu open below the row (132 px into the pane, as in the artboard).
 */
import { whenManuscript } from "~/features/write/manuscriptApi";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { now } from "~/shell/stores";
import { folderApi } from "./api";

const CHAPTER = "chapters/03-retrieval.typ";
const SELECTED = "refs.bib";
/** Menu origin inside the pane (03F: left 132, top = the row's bottom edge). */
const MENU_X = 132;

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(16);
}

const route = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" as const });

export function registerFolderScreens() {
  registerScreen("03F", {
    description: "Manuscript: Folder pane, refs.bib selected with its context menu",
    route,
    setup: async (ctx) => {
      const pid = ctx.mainProject?.id;
      if (!pid) return;
      const api = await whenManuscript(pid);
      if (!api) return;
      api.setPane("folder");
      api.open(CHAPTER);
      api.markEdited(CHAPTER, now().getTime());
      await until(() => api.fileLoaded(CHAPTER) && !!api.view(), 8000);
      await until(() => !!folderApi()?.ready() && folderApi()?.projectId === pid, 8000);
      const folder = folderApi();
      if (!folder) return;
      await until(() => !!folder.row(SELECTED), 2000);
      const row = folder.row(SELECTED);
      if (!row) return;
      folder.select(SELECTED);
      const pane = row.closest("[role=tree]")?.parentElement?.getBoundingClientRect();
      const r = row.getBoundingClientRect();
      folder.openMenu(SELECTED, { x: (pane?.left ?? r.left) + MENU_X, y: r.bottom });
      await sleep(50);
    },
  });
}
