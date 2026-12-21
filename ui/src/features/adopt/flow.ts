/**
 * The one flow into the Set up sheet (06b agent brief, "Shared rules"):
 * detect → sheet → apply. Cancel of an Overleaf import deletes the folder the
 * service created; a folder the user picked is never touched.
 */
import { call, commands, type AdoptDetection, type AdoptParams, type AppError, type Result } from "~/ipc/client";
import { toast } from "~/components";
import { router } from "~/shell/router";
import { refetchProjects, rememberProject } from "~/shell/stores";
import { closeAdoptSheet, closeOverleafSheet, openAdoptSheet, type AdoptRequest } from "./request";
/** Apply the sheet's choices, then open the project as a normal LaTeX project. */
export async function applyAdopt(params: AdoptParams): Promise<{ ok: boolean; message?: string }> {
  const r = await call(commands.adoptApply(params));
  if (!r.ok) return { ok: false, message: r.error.message };
  closeAdoptSheet();
  await refetchProjects();
  rememberProject(r.data);
  router.navigate({ kind: "project", projectId: r.data.id, view: "manuscript" });
  void call(commands.projectsOpen(r.data.id));
  return { ok: true };
}

/** Cancel the sheet. An Overleaf import's new folder is removed; the user's own folder stays. */
export function cancelAdopt(req: AdoptRequest) {
  closeAdoptSheet();
  if (req.discardPath) void discardOverleaf(req.discardPath);
}

export function discardOverleaf(path: string) {
  void call(commands.overleafDiscard(path)).then((r) => {
    if (!r.ok) toast.show({ title: "Couldn’t remove the imported copy", meta: r.error.message, tone: "error" });
  });
}

/** Unpack a chosen zip, then open the Set up sheet for the new folder. */
export async function importOverleafZip(path: string): Promise<Result<AdoptDetection>> {
  return call(commands.overleafImportZip(path));
}

/** Clone an Overleaf git project, then open the Set up sheet for the new folder. */
export async function cloneOverleaf(
  url: string,
  token: string | null,
  rememberToken: boolean,
  onProgress: Parameters<typeof commands.overleafClone>[3],
): Promise<Result<AdoptDetection>> {
  return call(commands.overleafClone(url, token, rememberToken, onProgress));
}

/** The Overleaf sheet is done: swap to Set up in place (a new folder waits behind it). */
export function finishOverleafImport(detection: AdoptDetection) {
  closeOverleafSheet();
  openAdoptSheet({ detection, discardPath: detection.path });
}

export type { AppError };
