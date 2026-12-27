import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { JSDOM } from "jsdom";
import { afterEach, describe, expect, it, vi } from "vitest";

const distPage = resolve(process.cwd(), "dist/page.js");
const pagesDir = resolve(process.cwd(), "test/pages");

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("built page functions", () => {
  it("readPage from dist/page.js is self-contained (works after new Function)", async () => {
    const built = (await import(`${pathToFileURL(distPage).href}?t=${Date.now()}`)) as {
      readPage: () => unknown;
    };
    const source = built.readPage.toString();
    const standalone = new Function(`return (${source});`)() as () => Record<string, unknown>;

    const html = readFileSync(`${pagesDir}/arxiv.html`, "utf8");
    const dom = new JSDOM(html, { url: "https://arxiv.org/abs/1706.03762" });
    vi.stubGlobal("document", dom.window.document);
    vi.stubGlobal("location", dom.window.location);

    const page = standalone();
    expect(page.title).toBe("Attention Is All You Need");
    expect(page.doi).toBe("10.48550/arXiv.1706.03762");
    expect(page.arxiv).toBe("1706.03762");
    expect(page.pdf).toBe("https://arxiv.org/pdf/1706.03762");
    expect(Array.isArray(page.authors)).toBe(true);
  });

  it("fetchPdfInPage from dist/page.js is self-contained (works after new Function)", async () => {
    const built = (await import(`${pathToFileURL(distPage).href}?t=${Date.now()}`)) as {
      fetchPdfInPage: (url: string) => Promise<{ status?: number; data?: string; error?: string }>;
    };
    const source = built.fetchPdfInPage.toString();
    const standalone = new Function(`return (${source});`)() as (
      url: string,
    ) => Promise<{ status?: number; data?: string; error?: string }>;

    const bytes = new Uint8Array([37, 80, 68, 70, 45, 49, 46, 52]);
    const fakeFetch = vi.fn(async () => ({
      status: 200,
      headers: { get: () => "application/pdf" },
      arrayBuffer: async () => bytes.buffer,
    }));
    vi.stubGlobal("fetch", fakeFetch);

    const result = await standalone("https://example.org/paper.pdf");
    expect(fakeFetch).toHaveBeenCalledWith("https://example.org/paper.pdf", {
      credentials: "include",
    });
    expect(result.status).toBe(200);
    expect(result.data).toBe(btoa("%PDF-1.4"));
  });

  it("dist/page.js has no imports of its own", () => {
    const source = readFileSync(distPage, "utf8");
    expect(source).not.toMatch(/^\s*import\s/m);
  });
});
