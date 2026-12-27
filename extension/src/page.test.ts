import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { JSDOM } from "jsdom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { doiFromUrl, fetchPdfInPage, readPage } from "./page";

const pagesDir = resolve(process.cwd(), "test/pages");

function readHtml(html: string, url: string): ReturnType<typeof readPage> {
  const dom = new JSDOM(html, { url });
  vi.stubGlobal("document", dom.window.document);
  vi.stubGlobal("location", dom.window.location);
  return readPage();
}

function readFixture(name: string, url: string): ReturnType<typeof readPage> {
  return readHtml(readFileSync(`${pagesDir}/${name}`, "utf8"), url);
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("readPage", () => {
  it("reads arXiv citation tags and arxiv id", () => {
    const page = readFixture("arxiv.html", "https://arxiv.org/abs/1706.03762");
    expect(page.type).toBe("text/html");
    expect(page.href).toBe("https://arxiv.org/abs/1706.03762");
    expect(page.title).toBe("Attention Is All You Need");
    expect(page.authors).toEqual(["Vaswani, Ashish", "Shazeer, Noam", "Parmar, Niki"]);
    expect(page.year).toBe(2017);
    expect(page.doi).toBe("10.48550/arXiv.1706.03762");
    expect(page.arxiv).toBe("1706.03762");
    expect(page.pdf).toBe("https://arxiv.org/pdf/1706.03762");
  });

  it("reads ACL citation tags", () => {
    const page = readFixture("acl.html", "https://aclanthology.org/N19-1423/");
    expect(page.title).toBe("BERT: Pre-training of Deep Bidirectional Transformers for Language Understanding");
    expect(page.authors).toEqual(["Devlin, Jacob", "Chang, Ming-Wei"]);
    expect(page.year).toBe(2019);
    expect(page.doi).toBe("10.18653/v1/N19-1423");
    expect(page.pdf).toBe("https://aclanthology.org/N19-1423.pdf");
  });

  it("reads PLOS tags, relative PDF and DOI from dc.identifier", () => {
    const url = "https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0211234";
    const page = readFixture("plos.html", url);
    expect(page.title).toBe("A PLOS paper");
    expect(page.authors).toEqual(["Doe, Jane", "Roe, Richard"]);
    expect(page.year).toBe(2019);
    expect(page.doi).toBe("10.1371/journal.pone.0211234");
    expect(page.pdf).toBe(
      "https://journals.plos.org/plosone/article/file?id=10.1371/journal.pone.0211234&type=printable",
    );
  });

  it("reads bioRxiv tags and PDF", () => {
    const page = readFixture(
      "biorxiv.html",
      "https://www.biorxiv.org/content/10.1101/2020.01.01.123456v1",
    );
    expect(page.title).toBe("bioRxiv paper");
    expect(page.authors).toEqual(["Smith, Alice"]);
    expect(page.year).toBe(2020);
    expect(page.doi).toBe("10.1101/2020.01.01.123456");
    expect(page.pdf).toBe("https://www.biorxiv.org/content/10.1101/2020.01.01.123456v1.full.pdf");
  });

  it("reads Frontiers online date and PDF", () => {
    const page = readFixture(
      "frontiers.html",
      "https://www.frontiersin.org/articles/10.3389/fpsyg.2020.01234/full",
    );
    expect(page.title).toBe("Frontiers paper");
    expect(page.year).toBe(2020);
    expect(page.doi).toBe("10.3389/fpsyg.2020.01234");
    expect(page.pdf).toBe("https://www.frontiersin.org/articles/10.3389/fpsyg.2020.01234/pdf");
  });

  it("reads NeurIPS title and authors without DOI or PDF tag", () => {
    const page = readFixture(
      "neurips.html",
      "https://proceedings.neurips.cc/paper/2017/hash/3f5ee243547dee91fbd053c1c4a845aa-Abstract.html",
    );
    expect(page.title).toBe("Attention is All you Need");
    expect(page.authors).toEqual(["Ashish Vaswani", "Noam Shazeer"]);
    expect(page.year).toBe(2017);
    expect(page.doi).toBeNull();
    expect(page.arxiv).toBeNull();
    expect(page.pdf).toBeNull();
  });

  it("builds the ACM PDF address with the /doi/ platform rule", () => {
    const page = readFixture("acm.html", "https://dl.acm.org/doi/10.1145/3442188.3445922");
    expect(page.doi).toBe("10.1145/3442188.3445922");
    expect(page.venue).toBe("FAccT 2021");
    expect(page.pdf).toBe("https://dl.acm.org/doi/pdf/10.1145/3442188.3445922?download=true");
  });

  it("builds the IEEE PDF address with the IEEE rule", () => {
    const page = readFixture("ieee.html", "https://ieeexplore.ieee.org/document/8466590");
    expect(page.doi).toBe("10.1109/TPAMI.2018.2850000");
    expect(page.year).toBe(2018);
    expect(page.pdf).toBe("https://ieeexplore.ieee.org/stampPDF/getPDF.jsp?tp=&arnumber=8466590");
  });

  it("leaves PDF empty on MDPI where the PDF lies elsewhere", () => {
    const page = readFixture("mdpi.html", "https://www.mdpi.com/2078-2489/11/2/108");
    expect(page.title).toBe("Fastai: A Layered API for Deep Learning");
    expect(page.authors).toEqual(["Howard, Jeremy", "Gugger, Sylvain"]);
    expect(page.doi).toBe("10.3390/info11020108");
    expect(page.pdf).toBeNull();
  });

  it("uses the /doi/ PDF rule on Taylor and Francis", () => {
    const page = readFixture(
      "tandf.html",
      "https://www.tandfonline.com/doi/full/10.1080/10580530.2020.1849465",
    );
    expect(page.doi).toBe("10.1080/10580530.2020.1849465");
    expect(page.pdf).toBe(
      "https://www.tandfonline.com/doi/pdf/10.1080/10580530.2020.1849465?download=true",
    );
  });

  it("reads Springer tags, venue and citation PDF URL", () => {
    const page = readFixture("springer.html", "https://link.springer.com/article/10.1007/s11263-020-01300-7");
    expect(page.title).toBe("Springer paper");
    expect(page.authors).toEqual(["Miller, Kim"]);
    expect(page.year).toBe(2020);
    expect(page.doi).toBe("10.1007/s11263-020-01300-7");
    expect(page.venue).toBe("International Journal of Computer Vision");
    expect(page.pdf).toBe("https://link.springer.com/content/pdf/10.1007/s11263-020-01300-7.pdf");
  });

  it("reads Nature tags without a PDF link", () => {
    const page = readFixture("nature.html", "https://www.nature.com/articles/s41586-022-00001-1");
    expect(page.title).toBe("Nature paper");
    expect(page.doi).toBe("10.1038/s41586-022-00001-1");
    expect(page.venue).toBe("Nature");
    expect(page.year).toBe(2022);
    expect(page.pdf).toBeNull();
  });

  it("reads Dublin Core meta tags", () => {
    const page = readFixture("dublin.html", "https://repository.example.edu/items/123");
    expect(page.title).toBe("Dublin Core paper");
    expect(page.authors).toEqual(["Davis, Morgan", "Patel, Riya"]);
    expect(page.year).toBe(2018);
    expect(page.doi).toBe("10.1234/dc.example.2018");
    expect(page.venue).toBe("Journal of Dublin Tests");
  });

  it("reads JSON-LD ScholarlyArticle in an @graph", () => {
    const page = readFixture("jsonld.html", "https://repo.example.org/record/42");
    expect(page.title).toBe("Structured Data Paper");
    expect(page.authors).toEqual(["Khan, Ayesha", "Ortiz, Mateo"]);
    expect(page.year).toBe(2021);
    expect(page.doi).toBe("10.5555/jsonld.2021.42");
    expect(page.venue).toBe("Journal of Structured Web");
  });

  it("ignores broken JSON-LD and keeps the other sources", () => {
    const html = `<html><head><title>Fallback title</title>
      <script type="application/ld+json">{ broken</script>
      <meta name="citation_title" content="Meta title">
      <meta name="citation_author" content="Author, One">
      </head><body></body></html>`;
    const page = readHtml(html, "https://example.org/work");
    expect(page.title).toBe("Meta title");
    expect(page.authors).toEqual(["Author, One"]);
  });

  it("finds a DOI on a doi.org link when there are no tags", () => {
    const page = readFixture("doi-link.html", "https://publisher.example/landing");
    expect(page.title).toBe("Publisher landing page");
    expect(page.authors).toEqual([]);
    expect(page.doi).toBe("10.1145/3442188.3445922");
  });

  it("reads ScienceDirect metadata and leaves PDF empty", () => {
    const page = readFixture(
      "sciencedirect.html",
      "https://www.sciencedirect.com/science/article/pii/S0167739X17300012",
    );
    expect(page.title).toBe("ScienceDirect paper");
    expect(page.authors).toEqual(["Wilson, Ada"]);
    expect(page.doi).toBe("10.1016/j.future.2018.01.001");
    expect(page.pdf).toBeNull();
  });

  it("ignores non-http(s) PDF addresses", () => {
    const page = readHtml(
      `<html><head><meta name="citation_title" content="Local"><meta name="citation_author" content="A, B"><meta name="citation_pdf_url" content="javascript:alert(1)"></head><body></body></html>`,
      "https://example.org/article",
    );
    expect(page.citation).toBe(true);
    expect(page.pdf).toBeNull();
  });

  it("reports the document content type for a PDF tab", () => {
    const dom = new JSDOM("<html><head><title>paper.pdf</title></head><body></body></html>", {
      url: "https://example.org/paper.pdf",
    });
    Object.defineProperty(dom.window.document, "contentType", {
      value: "application/pdf",
      configurable: true,
    });
    vi.stubGlobal("document", dom.window.document);
    vi.stubGlobal("location", dom.window.location);
    const page = readPage();
    expect(page.type).toBe("application/pdf");
    expect(page.href).toBe("https://example.org/paper.pdf");
  });

  it("reads the referrer and URL arxiv id from a PDF address", () => {
    const dom = new JSDOM("<html><head></head><body></body></html>", {
      url: "https://arxiv.org/pdf/1810.04805v2.pdf",
    });
    Object.defineProperty(dom.window.document, "referrer", {
      value: "https://arxiv.org/abs/1810.04805",
      configurable: true,
    });
    vi.stubGlobal("document", dom.window.document);
    vi.stubGlobal("location", dom.window.location);
    const page = readPage();
    expect(page.referrer).toBe("https://arxiv.org/abs/1810.04805");
    expect(page.arxiv).toBe("1810.04805");
  });

  it("adds no DOI when several different doi.org links are on the page", () => {
    const page = readFixture("references.html", "https://blog.example.org/reading-list");
    expect(page.title).toBe("Reading list");
    expect(page.authors).toEqual([]);
    expect(page.doi).toBeNull();
    expect(page.pdf).toBeNull();
  });

  it("uses a DOI from links when every doi.org link names the same DOI", () => {
    const page = readFixture("same-links.html", "https://blog.example.org/one-paper");
    expect(page.doi).toBe("10.1234/same.2021");
  });

  it("ignores authors on JSON-LD NewsArticle and Article pages", () => {
    const news = readFixture("news.html", "https://news.example.org/lab");
    expect(news.title).toBe("New lab opens");
    expect(news.authors).toEqual([]);
    expect(news.doi).toBeNull();
    expect(news.citation).toBe(false);
    const article = readHtml(
      `<html><head><title>Blog</title><script type="application/ld+json">{"@context":"https://schema.org","@type":"Article","headline":"A blog post","author":[{"@type":"Person","name":"Blogger"}]}</script></head><body></body></html>`,
      "https://blog.example.org/post",
    );
    expect(article.authors).toEqual([]);
  });

  it("keeps JSON-LD authors for scholarly types, and DOI/arXiv/citation tags still count", () => {
    for (const type of [
      "ScholarlyArticle",
      "MedicalScholarlyArticle",
      "Thesis",
      "Book",
      "Chapter",
      "Report",
    ]) {
      const page = readHtml(
        `<html><head><title>Work</title><script type="application/ld+json">{"@context":"https://schema.org","@type":"${type}","name":"A scholarly work","author":[{"@type":"Person","name":"Ada Author"}]}</script></head><body></body></html>`,
        "https://repo.example.org/work",
      );
      expect(page.title).toBe("A scholarly work");
      expect(page.authors).toEqual(["Ada Author"]);
    }
    const newsWithDoi = readHtml(
      `<html><head><title>News</title><script type="application/ld+json">{"@context":"https://schema.org","@type":"NewsArticle","headline":"News with DOI","author":{"@type":"Person","name":"Alex Reporter"},"identifier":"10.5555/news.1"}</script></head><body></body></html>`,
      "https://news.example.org/item",
    );
    expect(newsWithDoi.authors).toEqual([]);
    expect(newsWithDoi.doi).toBe("10.5555/news.1");
    const citationPage = readHtml(
      `<html><head><title>Tagged</title><meta name="citation_title" content="Tagged paper"><meta name="citation_author" content="Tag, Author"><meta name="citation_doi" content="10.5555/tagged.2"></head><body></body></html>`,
      "https://publisher.example.org/tagged",
    );
    expect(citationPage.authors).toEqual(["Tag, Author"]);
    expect(citationPage.doi).toBe("10.5555/tagged.2");
    expect(citationPage.citation).toBe(true);
    const titleOnlyCitation = readHtml(
      `<html><head><meta name="citation_title" content="Only a title tag"></head><body></body></html>`,
      "https://publisher.example.org/only-title",
    );
    expect(titleOnlyCitation.citation).toBe(true);
  });
});

describe("DOI cleaning (same table for readPage and doiFromUrl)", () => {
  const table: Array<[string, string]> = [
    [
      "https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0211234&type=printable",
      "10.1371/journal.pone.0211234",
    ],
    ["https://www.frontiersin.org/articles/10.3389/fpsyg.2020.01234/full", "10.3389/fpsyg.2020.01234"],
    ["https://www.frontiersin.org/articles/10.3389/fpsyg.2020.01234/epub", "10.3389/fpsyg.2020.01234"],
    ["https://example.org/articles/10.1234/abc/pdf", "10.1234/abc"],
    ["https://example.org/articles/10.1234/abc/full", "10.1234/abc"],
    ["https://example.org/content/10.1234/abc.full", "10.1234/abc"],
    ["https://example.org/content/10.1234/abc.full.pdf", "10.1234/abc"],
    ["https://example.org/content/10.1234/abc.pdf", "10.1234/abc"],
    ["https://www.biorxiv.org/content/10.1101/2020.01.01.123456v1", "10.1101/2020.01.01.123456"],
    [
      "https://www.biorxiv.org/content/10.1101/2020.01.01.123456v1.full.pdf",
      "10.1101/2020.01.01.123456",
    ],
    ["https://www.medrxiv.org/content/10.1101/2020.01.01.123456v2", "10.1101/2020.01.01.123456"],
    ["https://example.org/doi/10.1145/3442188.3445922?download=true", "10.1145/3442188.3445922"],
  ];

  it("cleans every address in the table in both helpers", () => {
    for (const [address, expected] of table) {
      expect(doiFromUrl(address), address).toBe(expected);
      const page = readHtml("<html><head></head><body></body></html>", address);
      expect(page.doi, address).toBe(expected);
    }
  });
});

describe("fetchPdfInPage guards", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("refuses non-http(s) addresses without calling fetch", async () => {
    const fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
    vi.stubGlobal("location", { href: "https://example.org/page" });
    const result = await fetchPdfInPage("file:///tmp/paper.pdf");
    expect(result.error).toContain("http(s)");
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it("checks content-length before reading the body", async () => {
    const arrayBuffer = vi.fn(async () => new ArrayBuffer(0));
    const fetchSpy = vi.fn(async () => ({
      status: 200,
      headers: {
        get: (name: string) =>
          name.toLowerCase() === "content-length" ? String(200 * 1024 * 1024 + 1) : "application/pdf",
      },
      arrayBuffer,
    }));
    vi.stubGlobal("fetch", fetchSpy);
    vi.stubGlobal("location", { href: "https://example.org/page" });
    const result = await fetchPdfInPage("https://example.org/paper.pdf");
    expect(result.tooLarge).toBe(true);
    expect(arrayBuffer).not.toHaveBeenCalled();
  });
});
