/** Pure helpers for the Pagefind-backed docs search. */

export type PagefindRecord = {
  url: string;
  excerpt?: string;
  meta?: { title?: string; [key: string]: string | undefined };
};

export type SearchResult = {
  href: string;
  title: string;
  excerpt: string;
};

export function normalizeBase(base: string): string {
  if (!base) return "/";
  let value = base;
  if (!value.startsWith("/")) value = `/${value}`;
  if (!value.endsWith("/")) value = `${value}/`;
  return value;
}

/** Prefix Pagefind's site-relative URL with the Astro base path, once. */
export function normalizeSearchUrl(url: string, base: string): string {
  const normalizedBase = normalizeBase(base);
  const prefix = normalizedBase === "/" ? "" : normalizedBase.slice(0, -1);
  let path = url.trim();
  let suffix = "";
  if (/^https?:\/\//i.test(path)) {
    try {
      const parsed = new URL(path);
      path = parsed.pathname;
      suffix = parsed.search + parsed.hash;
    } catch {
      return url;
    }
  } else {
    // Keep `?query` and `#anchor` out of the path logic and add them back at the end.
    const cut = path.search(/[?#]/);
    if (cut !== -1) {
      suffix = path.slice(cut);
      path = path.slice(0, cut);
    }
  }
  if (!path.startsWith("/")) path = `/${path}`;
  const alreadyPrefixed = prefix !== "" && (path === prefix || path.startsWith(`${prefix}/`));
  let out = alreadyPrefixed ? path : `${prefix}${path}`;
  if (!out.startsWith("/")) out = `/${out}`;
  // Docs pages route with a trailing slash; keep file URLs as they are.
  if (!out.endsWith("/") && !/\.[a-z0-9]+$/i.test(out)) out = `${out}/`;
  return out + suffix;
}

export function mapSearchResults(records: readonly PagefindRecord[], base: string): SearchResult[] {
  return records.map((record) => {
    const fallback = record.url.split("/").filter(Boolean).pop() ?? "Docs";
    return {
      href: normalizeSearchUrl(record.url, base),
      title: record.meta?.title?.trim() || fallback,
      excerpt: record.excerpt ?? "",
    };
  });
}

/** Move the highlighted result with wrap-around; 0 when there is nothing to move through. */
export function stepResultIndex(current: number, count: number, delta: 1 | -1): number {
  if (count <= 0) return 0;
  return (current + delta + count) % count;
}
