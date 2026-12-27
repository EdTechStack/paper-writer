import type { ChromeApi } from "./chrome";
import { fetchPdfInPage } from "./page";

export const MAX_PDF_BYTES = 200 * 1024 * 1024;
/** Before base64. Larger messages hang in Search. */
export const PDF_PIECE_BYTES = 256 * 1024;

export function isPdf(bytes: Uint8Array): boolean {
  if (bytes.length <= 5) return false;
  const end = Math.min(bytes.length, 1024);
  let head = "";
  for (let i = 0; i < end; i++) head += String.fromCharCode(bytes[i] ?? 0);
  return head.includes("%PDF-");
}

export function encodeBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 32768) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
  }
  return btoa(binary);
}

export function decodeBase64(data: string): Uint8Array {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export type PdfHow = "panel" | "page";

export interface PdfTry {
  by: PdfHow;
  status?: number;
  type?: string | null;
  bytes?: number;
  error?: string;
}

export type PdfResult =
  | { ok: true; bytes: Uint8Array; how: PdfHow; tries: PdfTry[] }
  | { ok: false; reason: "too-large" | "not-pdf" | "none"; tries: PdfTry[] };

export interface PanelPdf {
  status: number;
  type: string | null;
  bytes: Uint8Array;
}

export async function fetchPdfFromPanel(
  url: string,
  fetchImpl: typeof fetch = fetch,
): Promise<PanelPdf> {
  const response = await fetchImpl(url, { credentials: "include" });
  const bytes = new Uint8Array(await response.arrayBuffer());
  return { status: response.status, type: response.headers.get("content-type"), bytes };
}

export async function fetchPdfFromPage(
  api: ChromeApi,
  tabId: number,
  url: string,
): Promise<PanelPdf> {
  const results = await api.scripting.executeScript({
    target: { tabId },
    args: [url],
    func: fetchPdfInPage,
  });
  const result = results[0]?.result as
    | { status?: number; type?: string | null; data?: string; error?: string }
    | undefined;
  if (!result) throw new Error("No answer from the page");
  if (result.error) throw new Error(result.error);
  return {
    status: result.status ?? 0,
    type: result.type ?? null,
    bytes: result.data ? decodeBase64(result.data) : new Uint8Array(),
  };
}

export interface PdfSources {
  url: string;
  /** Set when the PDF is already open in its own tab: that tab is tried first. */
  openTabId: number | null;
  /** Tab of the article page (for the in-page fetch). */
  pageTabId: number | null;
  fetchPanel: (url: string) => Promise<PanelPdf>;
  fetchPage: (tabId: number, url: string) => Promise<PanelPdf>;
}

export function pdfErrorText(reason: "too-large" | "not-pdf" | "none"): string {
  if (reason === "too-large") return "The PDF is too large.";
  if (reason === "not-pdf") return "The PDF could not be read. Open the PDF in the browser, then try again.";
  return "The PDF could not be found. Open the PDF in the browser, then try again.";
}

/** Open PDF: its own tab first, then the panel. Otherwise: the panel first, then the page. */
export async function findPdf(sources: PdfSources): Promise<PdfResult> {
  const order: PdfHow[] = sources.openTabId !== null ? ["page", "panel"] : ["panel", "page"];
  const tries: PdfTry[] = [];
  for (const by of order) {
    const panelWay = by === "panel";
    if (!panelWay && sources.openTabId === null && sources.pageTabId === null) continue;
    const tabId = panelWay ? null : (sources.openTabId ?? sources.pageTabId);
    if (!panelWay && tabId === null) continue;
    try {
      const result = panelWay
        ? await sources.fetchPanel(sources.url)
        : await sources.fetchPage(tabId as number, sources.url);
      tries.push({ by, status: result.status, type: result.type, bytes: result.bytes.length });
      if (!isPdf(result.bytes)) continue;
      if (result.bytes.length > MAX_PDF_BYTES) return { ok: false, reason: "too-large", tries };
      return { ok: true, bytes: result.bytes, how: by, tries };
    } catch (error) {
      tries.push({ by, error: error instanceof Error ? error.message : String(error) });
    }
  }
  const sawBytes = tries.some((t) => typeof t.bytes === "number");
  return { ok: false, reason: sawBytes ? "not-pdf" : "none", tries };
}

export function fileNameFromUrl(url: string): string | null {
  try {
    const path = new URL(url).pathname;
    const last = path.split("/").filter(Boolean).pop();
    if (!last) return null;
    const decoded = decodeURIComponent(last);
    return decoded || null;
  } catch {
    return null;
  }
}
