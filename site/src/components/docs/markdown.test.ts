import { describe, expect, it } from "vitest";
import {
  decodeEntities,
  estimateReadingTime,
  plainText,
  renderDocsMarkdown,
  rewriteDocsHref,
  tocLabel,
} from "~/components/docs/markdown";

describe("rewriteDocsHref", () => {
  it("rewrites docs page links under the site base", () => {
    expect(rewriteDocsHref("typst-basics.md", "/paper-writer/")).toBe("/paper-writer/docs/typst-basics/");
    expect(rewriteDocsHref("troubleshooting.md#logs", "/paper-writer/")).toBe("/paper-writer/docs/troubleshooting/#logs");
    expect(rewriteDocsHref("index.md", "/paper-writer/")).toBe("/paper-writer/docs/");
  });

  it("normalizes a base without a trailing slash", () => {
    expect(rewriteDocsHref("faq.md", "/paper-writer")).toBe("/paper-writer/docs/faq/");
  });

  it("leaves external links, anchors and images alone", () => {
    expect(rewriteDocsHref("https://example.com/a.md", "/paper-writer/")).toBe("https://example.com/a.md");
    expect(rewriteDocsHref("#section", "/paper-writer/")).toBe("#section");
    expect(rewriteDocsHref("/paper-writer/docs/faq/", "/paper-writer/")).toBe("/paper-writer/docs/faq/");
    expect(rewriteDocsHref("images/editor.webp", "/paper-writer/")).toBe("images/editor.webp");
  });
});

describe("renderDocsMarkdown", () => {
  it("strips the leading H1 and collects H2 headings", () => {
    const out = renderDocsMarkdown("# Getting started\n\n## 1. Download and open\n\nText.\n\n## 2. Start a project\n", {
      base: "/paper-writer/",
    });
    expect(out.title).toBe("Getting started");
    expect(out.html).not.toContain("<h1");
    expect(out.headings).toEqual([
      { id: "1-download-and-open", text: "1. Download and open" },
      { id: "2-start-a-project", text: "2. Start a project" },
    ]);
    expect(out.html).toContain('id="1-download-and-open"');
  });

  it("rewrites links and renders figures with mapped images", () => {
    const out = renderDocsMarkdown(
      "# Page\n\nSee [Typst basics](typst-basics.md) and [site](https://example.com).\n\n![A caption](images/editor.webp)\n",
      { base: "/paper-writer/", images: { "images/editor.webp": { src: "/paper-writer/_astro/editor.webp", width: 1304, height: 798 } } },
    );
    expect(out.html).toContain('<a href="/paper-writer/docs/typst-basics/">Typst basics</a>');
    expect(out.html).toContain('href="https://example.com" target="_blank" rel="noopener noreferrer"');
    expect(out.html).toContain('<figure class="shot"><img src="/paper-writer/_astro/editor.webp" alt="A caption" width="1304" height="798"');
    expect(out.html).toContain("<figcaption>A caption</figcaption></figure>");
    expect(out.html).not.toContain("<p><figure");
  });

  it("strips step numbers from ToC labels", () => {
    expect(tocLabel("1. Download and open")).toBe("Download and open");
    expect(tocLabel("2. Start a project")).toBe("Start a project");
    expect(tocLabel("Download and open")).toBe("Download and open");
  });

  it("estimates reading time", () => {
    expect(estimateReadingTime("one two three")).toBe(1);
    expect(estimateReadingTime(Array.from({ length: 800 }, () => "word").join(" "))).toBe(4);
  });
});

describe("heading text safety", () => {
  it("decodes &amp; last so double-escaped entities stay escaped once", () => {
    expect(decodeEntities("&amp;lt;b&amp;gt;")).toBe("&lt;b&gt;");
    expect(decodeEntities("&lt;b&gt; &amp;")).toBe("<b> &");
  });

  it("strips markup in headings and keeps angle brackets that are plain text", () => {
    expect(plainText("<b>One</b> <i>two</i>")).toBe("One two");
    expect(plainText("a &lt; b and c &gt; d")).toBe("a < b and c > d");
  });
});
