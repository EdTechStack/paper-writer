import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  mapSearchResults,
  normalizeBase,
  normalizeSearchUrl,
  stepResultIndex,
} from "~/components/Search/search-logic";

describe("search result mapping", () => {
  it("normalizes the site base", () => {
    expect(normalizeBase("/paper-writer")).toBe("/paper-writer/");
    expect(normalizeBase("paper-writer/")).toBe("/paper-writer/");
    expect(normalizeBase("")).toBe("/");
  });

  it("keeps anchors and queries after the trailing slash", () => {
    expect(normalizeSearchUrl("/docs/troubleshooting/#logs", "/paper-writer/")).toBe("/paper-writer/docs/troubleshooting/#logs");
    expect(normalizeSearchUrl("/docs/troubleshooting#logs", "/paper-writer/")).toBe("/paper-writer/docs/troubleshooting/#logs");
    expect(normalizeSearchUrl("/docs/faq?q=a", "/paper-writer/")).toBe("/paper-writer/docs/faq/?q=a");
    expect(normalizeSearchUrl("https://edtechstack.github.io/paper-writer/docs/faq#x", "/paper-writer/")).toBe(
      "/paper-writer/docs/faq/#x",
    );
  });

  it("prefixes site-relative Pagefind URLs with the base exactly once", () => {
    expect(normalizeSearchUrl("/docs/faq/", "/paper-writer/")).toBe("/paper-writer/docs/faq/");
    expect(normalizeSearchUrl("/paper-writer/docs/faq/", "/paper-writer/")).toBe("/paper-writer/docs/faq/");
    expect(normalizeSearchUrl("docs/faq", "/paper-writer")).toBe("/paper-writer/docs/faq/");
    expect(normalizeSearchUrl("https://edtechstack.github.io/paper-writer/docs/overleaf/", "/paper-writer/")).toBe(
      "/paper-writer/docs/overleaf/",
    );
  });

  it("maps Pagefind records to title, excerpt and href", () => {
    const results = mapSearchResults(
      [
        { url: "/docs/citations/", excerpt: "Cite with <mark>@</mark>", meta: { title: "Citations" } },
        { url: "/docs/faq/", excerpt: "Short answers" },
      ],
      "/paper-writer/",
    );
    expect(results).toEqual([
      { href: "/paper-writer/docs/citations/", title: "Citations", excerpt: "Cite with <mark>@</mark>" },
      { href: "/paper-writer/docs/faq/", title: "faq", excerpt: "Short answers" },
    ]);
  });
});

describe("search keyboard active index", () => {
  it("steps through results and wraps both ways", () => {
    expect(stepResultIndex(0, 3, 1)).toBe(1);
    expect(stepResultIndex(2, 3, 1)).toBe(0);
    expect(stepResultIndex(0, 3, -1)).toBe(2);
    expect(stepResultIndex(1, 3, -1)).toBe(0);
  });

  it("stays at zero when there are no results", () => {
    expect(stepResultIndex(4, 0, 1)).toBe(0);
  });
});

describe("search UI copy", () => {
  const source = readFileSync(new URL("./Search.tsx", import.meta.url), "utf8");

  it("has no move / enter keyboard hint footer", () => {
    expect(source).not.toMatch(/to move|↩ to open|↑↓|Esc to close\./i);
    expect(source).toContain("Type to search the docs.");
  });

  it("keeps the field variant inline (no dialog) with clear and results panel", () => {
    expect(source).toContain("downloads-search-results");
    expect(source).toContain("clearButton");
    expect(source).toContain('aria-label="Clear search"');
    expect(source).toContain("onClick={() => closeDialog()}");
    expect(source).not.toMatch(/readOnly/);
  });
});
