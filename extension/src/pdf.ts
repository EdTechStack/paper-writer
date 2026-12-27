import type { ChromeApi } from "./chrome";
import type { PdfProgress } from "./model";
import { fetchPdfInPage } from "./page";

export const MAX_PDF_BYTES = 200 * 1024 * 1024;
/** Before base64. Larger messages hang in Search. */
export const PDF_PIECE_BYTES = 256 * 1024;

export class PdfTooLargeError extends Error {
  constructor() {
    super("The PDF is too large.");
    this.name = "PdfTooLargeError";
  }
}

export function isPdf(bytes: Uint8Array): boolean {
  if (bytes.length <= 5) return false;
  const end = Math.min(bytes.length, 1024);
  let head = "";
  for (let i = 0; i < end; i++) head += String.fromCharCode(bytes[i] ?? 0);
  return head.includes("%PDF-");
}

export function isHttpPdfUrl(url: string): boolean {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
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
  onProgress?: (progress: PdfProgress) => void,
): Promise<PanelPdf> {
  if (!isHttpPdfUrl(url)) throw new Error("Only http(s) PDF addresses");
  const response = await fetchImpl(url, { credentials: "include" });
  const type = response.headers.get("content-type");
  const header = response.headers.get("content-length");
  const parsedLength = header ? Number(header) : NaN;
  const total = Number.isFinite(parsedLength) && parsedLength >= 0 ? parsedLength : null;
  if (total !== null && total > MAX_PDF_BYTES) throw new PdfTooLargeError();
  const trackProgress = !type || !/text\/html/i.test(type);
  const progress = (update: PdfProgress): void => {
    if (trackProgress) onProgress?.(update);
  };
  const body = response.body;
  if (body && typeof body.getReader === "function") {
    const reader = body.getReader();
    const chunks: Uint8Array[] = [];
    let done = 0;
    progress({ done: 0, total });
    for (;;) {
      const { done: finished, value } = await reader.read();
      if (finished) break;
      if (!value) continue;
      const chunk = value instanceof Uint8Array ? value : new Uint8Array(value as ArrayBuffer);
      done += chunk.length;
      if (done > MAX_PDF_BYTES) {
        try {
          await reader.cancel();
        } catch {
          // ignore cancel failure
        }
        throw new PdfTooLargeError();
      }
      chunks.push(chunk);
      progress({ done, total });
    }
    const bytes = new Uint8Array(done);
    let offset = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, offset);
      offset += chunk.length;
    }
    return { status: response.status, type, bytes };
  }
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (bytes.length > MAX_PDF_BYTES) throw new PdfTooLargeError();
  progress({ done: bytes.length, total: total ?? bytes.length });
  return { status: response.status, type, bytes };
}

export async function fetchPdfFromPage(
  api: ChromeApi,
  tabId: number,
  url: string,
): Promise<PanelPdf> {
  if (!isHttpPdfUrl(url)) throw new Error("Only http(s) PDF addresses");
  const results = await api.scripting.executeScript({
    target: { tabId },
    args: [url],
    func: fetchPdfInPage,
  });
  const result = results[0]?.result as
    | { status?: number; type?: string | null; data?: string; error?: string; tooLarge?: boolean }
    | undefined;
  if (!result) throw new Error("No answer from the page");
  if (result.tooLarge) throw new PdfTooLargeError();
  if (result.error) throw new Error(result.error);
  const bytes = result.data ? decodeBase64(result.data) : new Uint8Array();
  if (bytes.length > MAX_PDF_BYTES) throw new PdfTooLargeError();
  return {
    status: result.status ?? 0,
    type: result.type ?? null,
    bytes,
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
  const tries: PdfTry[] = [];
  if (!isHttpPdfUrl(sources.url)) {
    tries.push({ by: sources.openTabId !== null ? "page" : "panel", error: "Only http(s) PDF addresses" });
    return { ok: false, reason: "none", tries };
  }
  const order: PdfHow[] = sources.openTabId !== null ? ["page", "panel"] : ["panel", "page"];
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
      if (error instanceof PdfTooLargeError) {
        tries.push({ by, error: error.message });
        return { ok: false, reason: "too-large", tries };
      }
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
