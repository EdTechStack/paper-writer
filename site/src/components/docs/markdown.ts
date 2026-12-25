/** Docs Markdown renderer: rewrites page links, builds heading ids and the ToC. */
import { Marked } from "marked";

export type DocsHeading = { id: string; text: string };
export type DocsImage = { src: string; width?: number; height?: number };

export type RenderDocsOptions = {
  /** Site base path, e.g. "/paper-writer/". */
  base: string;
  /** Local image key (as written in Markdown) → emitted URL and display size. */
  images?: Record<string, DocsImage>;
};

export type RenderDocsResult = { html: string; headings: DocsHeading[]; title?: string };

function normalizeBase(base: string): string {
  if (!base) return "/";
  let value = base;
  if (!value.startsWith("/")) value = `/${value}`;
  if (!value.endsWith("/")) value = `${value}/`;
  return value;
}

function escapeAttr(value: string): string {
  return value.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function escapeText(value: string): string {
  return value.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

export function decodeEntities(value: string): string {
  return value
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&#x27;/g, "'")
    .replace(/&nbsp;/g, " ")
    .replace(/&amp;/g, "&");
}

export function plainText(html: string): string {
  let text = html;
  for (;;) {
    const next = text.replace(/<[^>]+>/g, "");
    if (next === text) break;
    text = next;
  }
  return decodeEntities(text).trim();
}

/** ToC label: heading text without a leading "1." / "2." step number. */
export function tocLabel(text: string): string {
  return text.replace(/^\s*\d+(?:\.\d+)*[.)]?\s+/, "").trim() || text;
}

export function slugifyHeading(text: string): string {
  const slug = text
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/&/g, " and ")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  return slug || "section";
}

/**
 * Rewrite Markdown links between docs pages: `other-page.md` →
 * `/paper-writer/docs/other-page/`. External URLs and fragments are untouched.
 */
export function rewriteDocsHref(href: string, base: string): string {
  if (!href || /^(?:[a-z][a-z0-9+.-]*:|#|\/)/i.test(href)) return href;
  const hashAt = href.indexOf("#");
  const queryAt = href.indexOf("?");
  const cutAt = [hashAt, queryAt].filter((i) => i >= 0).reduce((a, b) => Math.min(a, b), href.length);
  const path = href.slice(0, cutAt);
  const suffix = href.slice(cutAt);
  if (!/\.md$/i.test(path)) return href;
  const stem = path.split("/").pop()!.replace(/\.md$/i, "");
  const prefix = normalizeBase(base);
  const target = stem.toLowerCase() === "index" ? `${prefix}docs/` : `${prefix}docs/${stem}/`;
  return `${target}${suffix}`;
}

/** Remove a leading Markdown H1 (the layout renders the page title). */
export function stripLeadingH1(markdown: string): { body: string; title?: string } {
  const match = markdown.match(/^\s*#\s+(.+?)\s*(?:#+\s*)?(?:\r?\n|$)/);
  if (!match) return { body: markdown };
  const index = markdown.indexOf(match[0]);
  return { body: markdown.slice(index + match[0].length).replace(/^\s*\n/, ""), title: match[1].trim() };
}

export function estimateReadingTime(markdown: string): number {
  const text = markdown
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/[#>*_`\-\[\]()]/g, " ");
  const words = text.split(/\s+/).filter((word) => /[a-z0-9]/i.test(word)).length;
  return Math.max(1, Math.round(words / 200));
}

export function renderDocsMarkdown(markdown: string, options: RenderDocsOptions): RenderDocsResult {
  const { body, title } = stripLeadingH1(markdown);
  const headings: DocsHeading[] = [];
  const seen = new Map<string, number>();
  const base = normalizeBase(options.base);

  const uniqueId = (text: string): string => {
    const baseSlug = slugifyHeading(text);
    const count = seen.get(baseSlug) ?? 0;
    seen.set(baseSlug, count + 1);
    return count === 0 ? baseSlug : `${baseSlug}-${count + 1}`;
  };

  const renderer = {
    heading(this: { parser: { parseInline(tokens: unknown): string } }, token: { tokens: unknown; depth: number }) {
      const inline = this.parser.parseInline(token.tokens);
      const text = plainText(inline);
      const id = uniqueId(text);
      if (token.depth === 2) headings.push({ id, text });
      return `<h${token.depth} id="${escapeAttr(id)}">${inline}</h${token.depth}>\n`;
    },
    link(
      this: { parser: { parseInline(tokens: unknown): string } },
      token: { href: string; title?: string | null; tokens: unknown },
    ) {
      const href = rewriteDocsHref(token.href, base);
      const external = /^https?:\/\//i.test(href);
      const titleAttr = token.title ? ` title="${escapeAttr(token.title)}"` : "";
      const target = external ? ' target="_blank" rel="noopener noreferrer"' : "";
      return `<a href="${escapeAttr(href)}"${titleAttr}${target}>${this.parser.parseInline(token.tokens)}</a>`;
    },
    image(token: { href: string; title?: string | null; text: string }) {
      const image = options.images?.[token.href];
      const src = image?.src ?? token.href;
      const size = image?.width && image?.height ? ` width="${image.width}" height="${image.height}"` : "";
      const titleAttr = token.title ? ` title="${escapeAttr(token.title)}"` : "";
      const alt = escapeAttr(token.text);
      return `<figure class="shot"><img src="${escapeAttr(src)}" alt="${alt}"${titleAttr}${size} loading="lazy" decoding="async" /><figcaption>${escapeText(token.text)}</figcaption></figure>`;
    },
  };

  const marked = new Marked({ gfm: true, renderer });
  const rendered = marked.parse(body) as string;
  const html = rendered.replace(/<p>\s*(<figure class="shot">[\s\S]*?<\/figure>)\s*<\/p>/g, "$1");
  return { html, headings, title };
}
