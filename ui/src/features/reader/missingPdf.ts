/** 02D "PDF not on this Mac": source line + Download again / Choose File… */
import { call, commands, inTauri, type PaperDetail } from "~/ipc/client";

/** "From arxiv.org/abs/9912.10000 · 19 pages" (hidden when there is no source URL). */
export function sourceLabel(detail: PaperDetail): string | null {
  const a = detail.attachments.find((x) => x.primary) ?? detail.attachments[0];
  const url = detail.arxiv ? `https://arxiv.org/abs/${detail.arxiv}` : (a?.source_url ?? null);
  const host = url ? hostOf(url) : null;
  const pages = detail.page_count ?? (a && a.pages > 0 ? a.pages : null);
  const parts = [host ? `From ${host}` : null, pages ? `${pages} pages` : null].filter(Boolean);
  return parts.length ? parts.join(" · ") : null;
}

function hostOf(url: string): string | null {
  try {
    const u = new URL(url);
    const parts = u.pathname.split("/").filter(Boolean);
    const doi = u.hostname === "doi.org" || u.hostname === "dx.doi.org";
    if (doi) return `doi.org/${parts.join("/")}`;
    const tail = parts.length > 1 ? `/${parts[0]}/${parts[1]}` : parts[0] ? `/${parts[0]}` : "";
    return `${u.hostname.replace(/^www\./, "")}${tail}`.replace(/\.pdf$/i, "");
  } catch {
    return null;
  }
}

export async function downloadAgain(projectId: string, citekey: string): Promise<boolean> {
  const r = await call(commands.libraryDownloadPdf(projectId, citekey));
  return r.ok;
}

/** Native "Choose File…"; "cancelled" is not an error (no toast). */
export type ChooseOutcome = "saved" | "cancelled" | "failed";

export async function choosePdfFile(projectId: string, citekey: string): Promise<ChooseOutcome> {
  if (!inTauri) return "failed";
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ multiple: false, directory: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  if (!picked || Array.isArray(picked)) return "cancelled";
  const r = await call(commands.libraryChoosePdf(projectId, citekey, picked));
  return r.ok ? "saved" : "failed";
}
