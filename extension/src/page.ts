/**
 * Functions in this file run inside the page with `chrome.scripting.executeScript({ func })`.
 * `readPage` and `fetchPdfInPage` must stay self-contained: no references to module scope,
 * imports or helpers outside their own bodies. `src/built.test.ts` proves this on the built code.
 */

export interface PageData {
  type: string;
  href: string;
  referrer: string;
  title: string | null;
  authors: string[];
  year: number | null;
  doi: string | null;
  arxiv: string | null;
  venue: string | null;
  pdf: string | null;
}

/** Sent into the page. Must not use anything from outside itself. */
export function readPage(): PageData {
  const doc = document;
  const loc = location;
  const all = (name: string): string[] => {
    const nodes = Array.from(doc.querySelectorAll(`meta[name="${name}" i],meta[property="${name}" i]`));
    const values: string[] = [];
    for (const node of nodes) {
      const content = (node as HTMLMetaElement).content;
      if (typeof content === "string" && content.trim()) values.push(content.trim());
    }
    return values;
  };
  const one = (...names: string[]): string | null => {
    for (const name of names) {
      const values = all(name);
      if (values.length > 0 && values[0]) return values[0];
    }
    return null;
  };
  const decode = (value: string): string => {
    try {
      return decodeURIComponent(value);
    } catch {
      return value;
    }
  };
  const doiOf = (value: string): string | null => {
    const text = decode(value);
    const match = text.match(/10\.\d{4,9}\/[^\s?#"<>]+/i);
    if (!match) return null;
    return match[0].replace(/[.,;]+$/, "");
  };

  // JSON-LD (schema.org): headline/name, author, datePublished, identifier/doi/sameAs, isPartOf.
  const ldNodes: Array<Record<string, unknown>> = [];
  const addLd = (value: unknown): void => {
    if (!value) return;
    if (Array.isArray(value)) {
      for (const item of value) addLd(item);
      return;
    }
    if (typeof value === "object") {
      const node = value as Record<string, unknown>;
      ldNodes.push(node);
      if (node["@graph"]) addLd(node["@graph"]);
    }
  };
  const scripts = Array.from(doc.querySelectorAll('script[type="application/ld+json" i]'));
  for (const script of scripts) {
    try {
      addLd(JSON.parse(script.textContent || ""));
    } catch {
      // Broken JSON-LD is ignored; the other sources still work.
    }
  }
  const ldName = (value: unknown): string | null => {
    if (typeof value === "string") return value.trim() || null;
    if (value && typeof value === "object") {
      const name = (value as Record<string, unknown>).name;
      if (typeof name === "string") return name.trim() || null;
    }
    return null;
  };
  const ldAuthors = (value: unknown): string[] => {
    const out: string[] = [];
    const add = (item: unknown): void => {
      if (Array.isArray(item)) {
        for (const oneItem of item) add(oneItem);
      } else if (typeof item === "string") {
        const name = item.trim();
        if (name) out.push(name);
      } else if (item && typeof item === "object") {
        const name = ldName(item);
        if (name) out.push(name);
      }
    };
    add(value);
    return out;
  };
  const ldArticle =
    ldNodes.find((node) => {
      const type = node["@type"];
      const types = Array.isArray(type) ? type : [type];
      return types.some((value) => /article|paper|thesis|book|chapter/i.test(String(value)));
    }) ??
    ldNodes.find((node) => typeof node.headline === "string" || typeof node.name === "string") ??
    null;
  const ldTitle = ldArticle ? (ldName(ldArticle.headline) ?? ldName(ldArticle.name)) : null;
  const ldAuthorList = ldArticle ? ldAuthors(ldArticle.author) : [];
  const ldDateRaw = ldArticle ? ldArticle.datePublished : null;
  const ldDate = typeof ldDateRaw === "string" ? ldDateRaw : null;
  let ldDoi: string | null = null;
  let ldVenue: string | null = null;
  if (ldArticle) {
    const candidates: string[] = [];
    const addCandidate = (value: unknown): void => {
      if (typeof value === "string") candidates.push(value);
      else if (Array.isArray(value)) {
        for (const item of value) addCandidate(item);
      } else if (value && typeof value === "object") {
        const obj = value as Record<string, unknown>;
        if (typeof obj.value === "string") candidates.push(obj.value);
        if (typeof obj["@id"] === "string") candidates.push(obj["@id"]);
        if (typeof obj.url === "string") candidates.push(obj.url);
      }
    };
    addCandidate(ldArticle.doi);
    addCandidate(ldArticle.identifier);
    addCandidate(ldArticle.sameAs);
    addCandidate(ldArticle.url);
    for (const candidate of candidates) {
      const doi = doiOf(candidate);
      if (doi) {
        ldDoi = doi;
        break;
      }
    }
    const partOf = ldArticle.isPartOf;
    if (Array.isArray(partOf)) ldVenue = ldName(partOf[0]);
    else ldVenue = ldName(partOf);
  }

  const title =
    one("citation_title", "dc.title", "dcterms.title", "og:title", "twitter:title") ??
    ldTitle ??
    (doc.title && doc.title.trim() ? doc.title.trim() : null);

  const firstNonEmpty = (...lists: string[][]): string[] => {
    for (const list of lists) if (list.length > 0) return list;
    return [];
  };
  const authors = firstNonEmpty(
    all("citation_author"),
    all("dc.creator"),
    all("dcterms.creator"),
    ldAuthorList,
  );

  const dateText =
    one(
      "citation_publication_date",
      "citation_date",
      "citation_online_date",
      "citation_year",
      "dc.date",
      "dcterms.issued",
      "dcterms.date",
    ) ?? ldDate;
  const yearMatch = dateText ? dateText.match(/\d{4}/) : null;
  const year = yearMatch ? Number(yearMatch[0]) : null;

  const doiCandidates: string[] = [
    ...["citation_doi", "prism.doi", "dc.identifier", "dcterms.identifier"].flatMap(all),
    ...(ldDoi ? [ldDoi] : []),
    decode(loc.href),
  ];
  const doiLinks = Array.from(doc.querySelectorAll('a[href*="doi.org/10."]')).slice(0, 2);
  for (const link of doiLinks) {
    const href = (link as HTMLAnchorElement).href;
    if (href) doiCandidates.push(href);
  }
  let doi: string | null = null;
  for (const candidate of doiCandidates) {
    const found = doiOf(candidate);
    if (found) {
      doi = found;
      break;
    }
  }

  let arxiv: string | null = one("citation_arxiv_id");
  if (!arxiv) {
    const fromUrl = loc.href.match(
      /arxiv\.org\/(?:abs|pdf)\/([\w./-]+?)(?:v\d+)?(?:\.pdf)?(?:$|[?#])/i,
    );
    if (fromUrl && fromUrl[1]) arxiv = fromUrl[1];
  }
  if (!arxiv && doi) {
    const fromDoi = doi.match(/^10\.48550\/arXiv\.(.+)$/i);
    if (fromDoi && fromDoi[1]) arxiv = fromDoi[1];
  }

  const venue =
    one(
      "citation_conference_title",
      "citation_journal_title",
      "citation_inbook_title",
      "citation_book_title",
      "dc.source",
    ) ?? ldVenue;

  const doiPath = loc.pathname.match(/^\/doi\/(?:abs\/|full\/|epdf\/|pdf\/)?(10\..+?)\/?$/)?.[1];
  const ieee =
    loc.hostname.toLowerCase() === "ieeexplore.ieee.org"
      ? loc.pathname.match(/^\/document\/(\d+)/)?.[1]
      : undefined;
  const pdfRel =
    one("citation_pdf_url") ??
    (doiPath ? `/doi/pdf/${doiPath}?download=true` : null) ??
    (ieee ? `/stampPDF/getPDF.jsp?tp=&arnumber=${ieee}` : null);
  let pdf: string | null = null;
  if (pdfRel) {
    try {
      pdf = new URL(pdfRel, loc.href).href;
    } catch {
      pdf = null;
    }
  }

  return {
    type: doc.contentType,
    href: loc.href,
    referrer: doc.referrer,
    title,
    authors,
    year,
    doi,
    arxiv,
    venue,
    pdf,
  };
}

export interface PdfFetchResult {
  status?: number;
  type?: string | null;
  data?: string;
  error?: string;
}

/** Sent into the page. Fetches a PDF with the page's cookies. Must stay self-contained. */
export async function fetchPdfInPage(url: string): Promise<PdfFetchResult> {
  try {
    const response = await fetch(url, { credentials: "include" });
    const bytes = new Uint8Array(await response.arrayBuffer());
    let binary = "";
    for (let i = 0; i < bytes.length; i += 32768) {
      binary += String.fromCharCode(...bytes.subarray(i, i + 32768));
    }
    return { status: response.status, type: response.headers.get("content-type"), data: btoa(binary) };
  } catch (error) {
    return { error: String(error) };
  }
}

/** ArXiv id from an address (also usable outside the page). */
export function arxivFromUrl(url: string): string | null {
  const match = url.match(/arxiv\.org\/(?:abs|pdf)\/([\w./-]+?)(?:v\d+)?(?:\.pdf)?(?:$|[?#])/i);
  return match?.[1] ?? null;
}

/** DOI from an address (also usable outside the page). */
export function doiFromUrl(url: string): string | null {
  let text = url;
  try {
    text = decodeURIComponent(url);
  } catch {
    // keep raw
  }
  const match = text.match(/10\.\d{4,9}\/[^\s?#"<>]+/i);
  return match ? match[0].replace(/[.,;]+$/, "") : null;
}
