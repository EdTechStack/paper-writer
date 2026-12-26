/** Folders on this computer. Project files use project-relative paths with "/" everywhere. */
import { bootstrap } from "~/shell/stores";
import { isLinux } from "~/lib/platform";

/** Where new projects go unless Settings say otherwise: "~/Thesis", on Windows "C:\Users\lena\Thesis". */
export const defaultFolder = () => bootstrap()?.default_folder ?? "~/Thesis";

/** The last part of a native path. */
export const nativeName = (path: string) => path.split(/[\\/]/).pop() || path;

/** `name` inside `folder`, with the folder's own separator. */
export const joinNative = (folder: string, name: string) => `${folder}${folder.includes("\\") ? "\\" : "/"}${name}`;

const CLOUD = [
  { name: "OneDrive", folder: /^OneDrive( - .+)?$/i },
  { name: "Dropbox", folder: /^Dropbox( \(.+\))?$/i },
  { name: "Google Drive", folder: /^(Google ?Drive|My Drive|Meine Ablage)$/i },
  // Linux desktops (Nextcloud and Insync choose the folder name; Google Drive covers Insync's default).
  ...(isLinux
    ? [
        { name: "Nextcloud", folder: /^Nextcloud( \(.+\))?$/i },
        { name: "Insync", folder: /^Insync( \(.+\))?$/i },
      ]
    : []),
];

/** The sync service a native path belongs to. Live sync and a project's history damage each other. */
export function cloudService(path: string): string | null {
  const parts = path.split(/[\\/]/);
  return CLOUD.find((c) => parts.some((p) => c.folder.test(p)))?.name ?? null;
}
