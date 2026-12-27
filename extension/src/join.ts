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
  const ids = [pii, pageData.doi, doiSuffix, pageData.arxiv].filter(
    (value): value is string => typeof value === "string" && value.length > 5,
  );
  if (ids.some((id) => target.includes(id.toLowerCase()))) return "same number in the address";
  if (pageData.pdf && withoutQuery(pageData.pdf) === withoutQuery(tab.url)) {
    return "the page's own PDF link";
  }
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
