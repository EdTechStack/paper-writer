/**
 * App-wide handlers for Insert Block… and Save as Block… (Issue 12).
 *
 * Registered once for the whole app: inside the Manuscript view they use the
 * live editor; outside it (or with no Typst/LaTeX file open) they say what is
 * missing. A read-only project says so instead of opening the block menu.
 */
import { toast } from "~/components/Toast";
import { t } from "~/i18n";
import { projectById } from "~/shell/stores";
import { registerAction } from "~/shell/actions";
import { manuscriptApi } from "~/features/write/manuscriptApi";
import { peekWriteSession } from "~/features/write/session";
import { isLatexFile, isTypFile } from "~/features/write/model";
import { openBlockSheet } from "./seams";
import { checkSelection, documentLanguage } from "./store";

type ManuscriptContext = { api: NonNullable<ReturnType<typeof manuscriptApi>>; projectId: string };

function activeManuscript(): ManuscriptContext | null {
  const api = manuscriptApi();
  if (!api || !api.ready()) return null;
  return { api, projectId: api.projectId };
}

function isReadOnly(projectId: string): boolean {
  return peekWriteSession(projectId)?.info()?.read_only ?? projectById(projectId)?.read_only ?? false;
}

function say(title: string, tone: "info" | "error" = "info") {
  toast.show({ title, tone });
}

/** "Insert Block…": opens the Add menu with the cursor in the search field. */
export function runBlockInsert(): void {
  const ctx = activeManuscript();
  if (!ctx) {
    say(t("blocks.menu.openFileFirst"));
    return;
  }
  if (isReadOnly(ctx.projectId)) {
    say(t("blocks.action.readOnly"));
    return;
  }
  ctx.api.openAddMenu(true);
}

/** "Save as Block…": checks the selection in the live editor and opens the save sheet. */
export async function runBlockSave(): Promise<void> {
  const ctx = activeManuscript();
  if (!ctx) {
    say(t("blocks.menu.openFileFirst"));
    return;
  }
  if (isReadOnly(ctx.projectId)) {
    say(t("blocks.action.readOnly"));
    return;
  }
  const file = ctx.api.openFile();
  const view = ctx.api.view();
  if (!file || !view || (!isTypFile(file) && !isLatexFile(file))) {
    say(t("blocks.menu.openFileFirst"));
    return;
  }
  const sel = view.state.selection.main;
  if (sel.empty) {
    say(t("blocks.menu.selectFirst"));
    return;
  }
  const check = await checkSelection(ctx.projectId, file, sel.from, sel.to);
  if (!check) {
    say(t("blocks.action.saveFailed"), "error");
    return;
  }
  openBlockSheet({
    mode: "new",
    check,
    projectId: ctx.projectId,
    file,
    language: documentLanguage(projectById(ctx.projectId)?.language ?? "en"),
  });
}

let installed = false;
export function installBlockActions(): void {
  if (installed) return;
  installed = true;
  registerAction("block.insert", () => runBlockInsert());
  registerAction("block.save", () => void runBlockSave());
}

installBlockActions();
