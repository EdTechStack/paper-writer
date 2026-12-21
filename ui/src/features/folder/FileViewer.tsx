/**
 * Read-only viewer for files the text editor can't show (Issue 2b §B4,
 * `registerFileViewer`). Paper has no artboard for it, so it follows the
 * editor's empty-state pattern: centered, 13 px muted, one primary action.
 *
 * - Images: the picture (`twfile://`) + "Insert as figure".
 * - PDFs: embedded (`twfile://`) + "Insert as figure" / "Open with default app".
 * - Anything else: file icon + name + kind + "Open with default app".
 *
 * "Insert as figure" opens the most recently shown `.typ` file (or `main.typ`)
 * and inserts `#figure(image("/<path>"), caption: [])` at its cursor: the file
 * already lives in the project, so nothing is copied (`doc_add_figure` would
 * only return the same path).
 */
import { createSignal, Match, Show, Switch } from "solid-js";
import { Button } from "~/components/Button";
import { toast } from "~/components/Toast";
import { manuscriptApi } from "~/features/write/manuscriptApi";
import { peekDoc } from "~/features/write/docs";
import { editorNav, type FileViewerProps } from "~/features/write/seams";
import { writeSession } from "~/features/write/session";
import { t } from "~/i18n";
import { call, commands } from "~/ipc/client";
import { lastTypFile } from "./api";
import { FileKindIcon } from "./icons";
import { baseName, canInsertAsFigure, fileUrl, figureSnippet, kindLabel, viewerKind } from "./model";
import s from "./FileViewer.module.css";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** Open `target` in the editor and insert the figure snippet at its cursor. */
export async function insertFigure(projectId: string, path: string): Promise<boolean> {
  const target = lastTypFile(projectId) ?? writeSession(projectId).info()?.main ?? "main.typ";
  const snippet = figureSnippet(path);
  await editorNav.open({ path: target });
  const start = performance.now();
  while (performance.now() - start < 4000) {
    const api = manuscriptApi();
    const v = api?.view();
    const doc = peekDoc(projectId, target);
    if (api && v && doc?.loaded() && doc.view === v && api.openFile() === target) {
      // Let the editor restore the file's cursor first.
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const at = v.state.selection.main.head;
      const lineStart = v.state.doc.lineAt(at).from === at;
      const insert = lineStart ? `${snippet}\n` : `\n${snippet}\n`;
      v.dispatch({
        changes: { from: at, insert },
        selection: { anchor: at + insert.length },
        scrollIntoView: true,
        userEvent: "input.figure",
      });
      v.focus();
      return true;
    }
    await sleep(16);
  }
  toast.show({ title: t("folder.failedInsert"), meta: t("folder.insertHint", { snippet }), tone: "error" });
  return false;
}

export function FileViewer(props: FileViewerProps) {
  const kind = () => viewerKind(props.path);
  const [broken, setBroken] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const openDefault = async () => {
    const r = await call(commands.filesOpenDefault(props.projectId, props.path));
    if (!r.ok) toast.show({ title: t("folder.failedOpen"), meta: r.error.message, tone: "error" });
  };
  const insert = async () => {
    setBusy(true);
    await insertFigure(props.projectId, props.path);
    setBusy(false);
  };
  const InsertButton = () => (
    <Button variant="primary" size={30} loading={busy()} onClick={() => void insert()}>
      {t("folder.insertFigure")}
    </Button>
  );
  const OpenLink = () => (
    <button type="button" class={s.link} onClick={() => void openDefault()}>
      {t("folder.openDefault")}
    </button>
  );

  return (
    <div class={s.viewer} aria-label={t("folder.readOnly", { name: baseName(props.path) })} role="region">
      <Switch>
        <Match when={kind() === "image" && !broken()}>
          <div class={s.stage}>
            <img
              class={s.image}
              src={fileUrl(props.projectId, props.path)}
              alt={baseName(props.path)}
              draggable={false}
              onError={() => setBroken(true)}
            />
          </div>
          <div class={s.bar}>
            <span class={s.name}>{props.path}</span>
            <Show when={canInsertAsFigure(props.path)}>
              <InsertButton />
            </Show>
            <OpenLink />
          </div>
        </Match>
        <Match when={kind() === "pdf"}>
          <embed class={s.pdf} type="application/pdf" src={fileUrl(props.projectId, props.path)} title={baseName(props.path)} />
          <div class={s.bar}>
            <span class={s.name}>{props.path}</span>
            <InsertButton />
            <OpenLink />
          </div>
        </Match>
        <Match when={true}>
          <div class={s.empty}>
            <span class={s.bigIcon}>
              <FileKindIcon kind={kind() === "image" ? "image" : "other"} size={32} />
            </span>
            <p class={s.title}>{baseName(props.path)}</p>
            <p>{broken() ? t("folder.imageBroken") : t("folder.cantEdit", { kind: kindLabel(props.path) })}</p>
            <Button variant="primary" size={30} onClick={() => void openDefault()}>
              {t("folder.openDefault")}
            </Button>
          </div>
        </Match>
      </Switch>
    </div>
  );
}

export default FileViewer;
