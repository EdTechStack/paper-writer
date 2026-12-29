/**
 * Quick-fix application (03E "Fix" / ⌘.).
 *
 * - Edits in the editor's own file: one undoable CodeMirror transaction
 *   (positions already follow local typing, see `model.ts`).
 * - Edits in other files: open the file through `editorNav`, wait until its
 *   editor shows it, apply there as one undoable transaction.
 * - `FixAction`s: open file · create file (`doc_create_file`) · choose file
 *   (menu of project files; replaces the path literal) · add reference
 *   (Issue 3: `library.tsx` opens the Add Paper sheet with the key prefilled).
 */
import type { EditorView } from "@codemirror/view";
import { toast } from "~/components";
import { call, commands, type FileEdit, type FixAction, type QuickFix } from "~/ipc/client";
import { loadSettings } from "~/features/settings/store";
import { manuscriptApi } from "../../manuscriptApi";
import { peekDoc } from "../../docs";
import { editorNav, openFile } from "../../seams";

/** The problem a stand-alone action belongs to (lets choose-file jump there first). */
export type FixTarget = { path: string; from: number; to: number };

export type FixHost = {
  projectId: string;
  path: string;
  view: EditorView;
  /** Range of the diagnostic in `view` (for choose-file). */
  range: { from: number; to: number };
  /** Anchor for menus (choose-file), viewport rect. */
  anchor?: () => DOMRect | null;
};

type AddReferenceHandler = (projectId: string, key: string) => void;
let addReference: AddReferenceHandler | null = null;
/** Issue 3: open the Add Paper sheet for an unknown citation key. */
export function setAddReferenceHandler(fn: AddReferenceHandler | null) {
  addReference = fn;
}

type ChooseFileHandler = (host: FixHost, missing: string) => void;
let chooseFile: ChooseFileHandler | null = null;
/** Installed by the overlay host (menu of project files). */
export function setChooseFileHandler(fn: ChooseFileHandler | null) {
  chooseFile = fn;
}

/** Apply `edits` of one file to a view as a single undoable step. */
export function applyEditsToView(view: EditorView, edits: readonly FileEdit[]): boolean {
  const len = view.state.doc.length;
  const changes = edits
    .filter((e) => e.from <= len && e.to <= len)
    .map((e) => ({ from: Math.min(e.from, e.to), to: Math.max(e.from, e.to), insert: e.insert }))
    .sort((a, b) => a.from - b.from);
  if (!changes.length) return false;
  const last = changes[changes.length - 1]!;
  view.dispatch({
    changes,
    selection: { anchor: last.from + last.insert.length },
    userEvent: "input.fix",
    scrollIntoView: true,
  });
  view.focus();
  return true;
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** The view showing `path` once its document is loaded (after `editorNav.open`). */
async function viewFor(
  projectId: string,
  path: string,
  minLength: number,
  timeoutMs = 4000,
): Promise<EditorView | null> {
  const start = performance.now();
  while (performance.now() - start < timeoutMs) {
    const m = peekDoc(projectId, path);
    const v = m?.view;
    if (m?.loaded() && v && v.state.doc.length >= minLength) return v;
    await sleep(25);
  }
  return null;
}

async function applyElsewhere(
  projectId: string,
  path: string,
  edits: FileEdit[],
): Promise<EditorView | null> {
  const first = edits.reduce((a, e) => Math.min(a, e.from), Number.MAX_SAFE_INTEGER);
  await editorNav.open({ path, offset: first });
  const v = await viewFor(projectId, path, Math.max(...edits.map((e) => e.to)));
  if (v) applyEditsToView(v, edits);
  return v;
}

export async function applyFix(host: FixHost, fix: QuickFix): Promise<void> {
  const byPath = new Map<string, FileEdit[]>();
  for (const e of fix.edits) byPath.set(e.path, [...(byPath.get(e.path) ?? []), e]);
  const own = byPath.get(host.path);
  if (own) applyEditsToView(host.view, own);
  for (const [path, edits] of byPath) {
    if (path !== host.path) await applyElsewhere(host.projectId, path, edits);
  }
  if (fix.action) await runAction(host, fix.action);
}

async function runAction(host: FixHost, action: FixAction): Promise<void> {
  await performAction(host.projectId, action, host);
}

/** Put focus back into the live editor of `projectId` (after a problem-list action). */
export function focusLiveEditor(projectId: string): boolean {
  const api = manuscriptApi();
  if (api && api.projectId === projectId) {
    const v = api.view();
    if (v) {
      v.focus();
      return true;
    }
  }
  const f = openFile();
  if (f && f.projectId === projectId) {
    const v = peekDoc(projectId, f.path)?.view;
    if (v) {
      v.focus();
      return true;
    }
  }
  return false;
}

function anchorAt(view: EditorView, from: number): DOMRect | null {
  try {
    const c = view.coordsAtPos(from);
    return c ? new DOMRect(c.left, c.top, Math.max(1, c.right - c.left), c.bottom - c.top) : null;
  } catch {
    return null;
  }
}

/** Run an action from a view-less surface (the problem list). */
export async function runStandaloneAction(projectId: string, action: FixAction, target?: FixTarget): Promise<void> {
  await performAction(projectId, action, undefined, target);
  // The chooser menu and the Add Paper sheet own focus themselves; everything
  // else goes back to the editor once the problem list has closed.
  if (action.kind !== "choose-file" && action.kind !== "add-reference") focusLiveEditor(projectId);
}

async function performAction(projectId: string, action: FixAction, host?: FixHost, target?: FixTarget): Promise<void> {
  switch (action.kind) {
    case "open-file": {
      await editorNav.open({ path: action.path, offset: action.offset ?? undefined, center: true });
      return;
    }
    case "create-file": {
      const r = await call(commands.docCreateFile(projectId, action.path, null));
      if (r.ok || r.error.kind === "Conflict") await editorNav.open({ path: action.path, offset: 0 });
      return;
    }
    case "choose-file": {
      if (host) {
        chooseFile?.(host, action.path);
        return;
      }
      if (!target || !chooseFile) return;
      // Jump to the problem first, then hand the chooser the live editor view.
      await editorNav.open({ path: target.path, offset: target.from, center: true, flash: true });
      const view = await viewFor(projectId, target.path, 0);
      if (!view) return;
      chooseFile(
        {
          projectId,
          path: target.path,
          view,
          range: { from: target.from, to: target.to },
          anchor: () => anchorAt(view, target.from),
        },
        action.path,
      );
      return;
    }
    case "add-reference":
      addReference?.(projectId, action.key);
      return;
    case "use-system-fonts": {
      // The backend flips the setting, reloads the engine with system fonts and compiles.
      const r = await call(commands.engineUseSystemFonts(projectId));
      if (r.ok) await loadSettings();
      return;
    }
    case "switch-to-lua-latex": {
      const form = await call(commands.frontmatterGet(projectId));
      if (!form.ok || !form.data.latex) return;
      const { spec, version } = form.data.latex;
      await call(commands.frontmatterSetCompiler(projectId, { ...spec, compiler: "lualatex" }, version));
      return;
    }
    case "select-range":
      await editorNav.open({
        path: action.path,
        select: { from: action.from, to: action.to },
        center: true,
        flash: true,
      });
      return;
    case "install-package": {
      const r = await call(commands.latexInstallPackage(projectId, action.package));
      if (!r.ok) {
        toast.show({ title: `Couldn't install ${action.package}`, meta: r.error.message, tone: "error" });
        return;
      }
      await call(commands.engineCompile(projectId));
      return;
    }
  }
}

/**
 * Replace the path literal inside `range` with `chosen` (project-relative),
 * written relative to the directory of `fromFile` like Typst resolves it.
 */
export function replacePathLiteral(
  view: EditorView,
  range: { from: number; to: number },
  fromFile: string,
  chosen: string,
): boolean {
  const text = view.state.sliceDoc(range.from, range.to);
  const q = text.indexOf('"');
  const q2 = text.lastIndexOf('"');
  const rel = relativePath(fromFile, chosen);
  if (q >= 0 && q2 > q)
    return applyEditsToView(view, [
      { path: fromFile, from: range.from + q + 1, to: range.from + q2, insert: rel },
    ]);
  return applyEditsToView(view, [
    { path: fromFile, from: range.from, to: range.to, insert: JSON.stringify(rel) },
  ]);
}

/** `chapters/03.typ` + `figures/a.png` → `../figures/a.png`. */
export function relativePath(fromFile: string, target: string): string {
  const base = fromFile.split("/").slice(0, -1);
  const parts = target.split("/");
  let i = 0;
  while (i < base.length && i < parts.length - 1 && base[i] === parts[i]) i++;
  return [...base.slice(i).map(() => ".."), ...parts.slice(i)].join("/");
}
