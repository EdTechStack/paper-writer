import { arxivFromUrl, doiFromUrl } from "./page";

/**
 * Is this PDF tab the paper the user just looked at?
 * Matches: same PII/DOI/arXiv id in the address, the page's own PDF link, the same tab,
 * a tab opened from the paper's page (`openerTabId`), or a referrer from the paper's page.
 */

export interface JoinArticle {
  url: string;
  /** The tab the article was last seen in; cleared when that tab moved to another page. */
  tabId: number | null;
  page: {
    doi: string | null;
    arxiv: string | null;
    pdf: string | null;
  };
}

export interface JoinTab {
  id: number;
  url: string;
  openerTabId?: number | null;
}

export interface JoinPageInfo {
  referrer?: string;
}

function withoutQuery(url: string): string {
  return url.split("#")[0]?.split("?")[0] ?? url;
}

function decodeSafe(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * The id must sit on boundaries: before it is not a word character; after it is the end,
 * `/`, `?`, `#`, `&` or a file ending such as `.pdf` / `.full.pdf` (arXiv may add `v2`).
 */
function containsId(target: string, id: string, versioned: boolean, bareSuffix: boolean): boolean {
  const escaped = escapeRegExp(id.toLowerCase());
  const version = versioned ? "(?:v\\d+)?" : "";
  const after = "(?=$|[/?#&]|\\.(?:full(?:\\.pdf)?|pdf)(?:$|[/?#&]))";
  const pattern = new RegExp(`${escaped}${version}${after}`, "g");
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(target))) {
    const start = match.index;
    const before = target[start - 1] ?? "";
    if (/[a-z0-9_]/.test(before)) continue;
    if (bareSuffix && /10\.\d{4,9}\/$/.test(target.slice(0, start))) continue;
    return true;
  }
  return false;
}

export function joinReason(
  article: JoinArticle | null | undefined,
  tab: JoinTab,
  page?: JoinPageInfo | null,
): string | null {
  if (!article) return null;
  const pageData = article.page;
  const target = decodeSafe(tab.url).toLowerCase();
  const pii = article.url.match(/\/pii\/([A-Z0-9]+)/i)?.[1] ?? null;
  const doiSuffix = pageData.doi ? pageData.doi.split("/").slice(1).join("/") : null;
  const ids: Array<{ value: string; versioned: boolean; bareSuffix: boolean }> = [
    { value: pii ?? "", versioned: false, bareSuffix: false },
    { value: pageData.doi ?? "", versioned: false, bareSuffix: false },
    { value: doiSuffix ?? "", versioned: false, bareSuffix: true },
    { value: pageData.arxiv ?? "", versioned: true, bareSuffix: false },
  ].filter((entry) => entry.value.length > 5);
  if (ids.some((id) => containsId(target, id.value, id.versioned, id.bareSuffix))) {
    return "same number in the address";
  }
  if (pageData.pdf && withoutQuery(pageData.pdf) === withoutQuery(tab.url)) {
    return "the page's own PDF link";
  }
  if (pdfNamesOtherPaper(article, tab.url)) return null;
  if (article.tabId != null && tab.id === article.tabId) {
    return "the paper's page was replaced in the same tab";
  }
  if (article.tabId != null && tab.openerTabId != null && tab.openerTabId === article.tabId) {
    return "opened from the paper's page";
  }
  if (page?.referrer && withoutQuery(page.referrer) === withoutQuery(article.url)) {
    return "came from the paper's page";
  }
  return null;
}

function normalizeDoi(value: string | null | undefined): string | null {
  return value ? value.trim().toLowerCase() || null : null;
}

function normalizeArxiv(value: string | null | undefined): string | null {
  if (!value) return null;
  return value.trim().replace(/v\d+$/i, "").toLowerCase() || null;
}

/** The PDF address names a DOI or arXiv id that is not the paper's own id. */
function pdfNamesOtherPaper(article: JoinArticle, pdfUrl: string): boolean {
  const pageDoi = normalizeDoi(article.page.doi);
  const pageArxiv = normalizeArxiv(article.page.arxiv);
  const arxivFromDoi = pageDoi?.match(/^10\.48550\/arxiv\.(.+)$/i)?.[1] ?? null;
  const pageArxivs = new Set(
    [pageArxiv, normalizeArxiv(arxivFromDoi)].filter((value): value is string => !!value),
  );
  if (!pageDoi && pageArxivs.size === 0) return false;
  const pdfArxiv = normalizeArxiv(arxivFromUrl(pdfUrl));
  if (pdfArxiv && !pageArxivs.has(pdfArxiv)) return true;
  const pdfDoi = normalizeDoi(doiFromUrl(pdfUrl));
  if (pdfDoi) {
    if (pageDoi && pdfDoi === pageDoi) return false;
    const arxivPart = pdfDoi.match(/^10\.48550\/arxiv\.(.+)$/i)?.[1] ?? null;
    const normalized = normalizeArxiv(arxivPart);
    if (normalized && pageArxivs.has(normalized)) return false;
    return true;
  }
  return false;
}
