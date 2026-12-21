import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

describe("docs client navigation wiring", () => {
  const layout = source("./DocsLayout.astro");
  const base = source("../../layouts/BaseLayout.astro");
  const page = source("../../pages/docs/[...slug].astro");
  const css = source("../../styles/global.css");

  it("enables the client router only for docs pages", () => {
    expect(page).toMatch(/<BaseLayout[^>]*\bclientRouter\b/);
    expect(base).toContain('import { ClientRouter } from "astro:transitions"');
    expect(base).toContain('clientRouter = false');
    expect(base).toContain('clientRouter && <ClientRouter fallback="swap" />');
  });

  it("persists the global nav, docs header and sidebar without changing layout", () => {
    expect(base).toContain('transition:persist="global-nav"');
    expect(layout).toContain('transition:persist="docs-header"');
    expect(layout).toContain('transition:persist="docs-sidebar"');
    expect(css).toContain("[data-persist-nav] { display: contents; }");
  });

  it("disables the view-transition fade", () => {
    expect(css).toMatch(/::view-transition-old\(\*\)[\s\S]*animation: none/);
    expect(css).toMatch(/::view-transition-new\(\*\)[\s\S]*animation: none/);
    expect(base).toContain('fallback="swap"');
  });

  it("re-syncs sidebar, ToC and scroll spy on astro:page-load", () => {
    expect(layout).toContain('document.addEventListener("astro:page-load", syncDocs)');
    expect(layout).toContain("syncSidebar");
    expect(layout).toContain("syncToc");
  });

  it("preloads the above-the-fold DM Sans files", () => {
    expect(base).toContain("fonts/DMSans.woff2`} as=\"font\"");
    expect(base).toContain("fonts/DMSans-Italic.woff2`} as=\"font\"");
  });
});
