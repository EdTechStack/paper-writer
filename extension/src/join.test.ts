import { describe, expect, it } from "vitest";
import { joinReason, type JoinArticle } from "./join";

const article = (overrides: Partial<JoinArticle> = {}): JoinArticle => ({
  url: "https://www.sciencedirect.com/science/article/pii/S0167739X17300012",
  tabId: 10,
  page: {
    doi: null,
    arxiv: null,
    pdf: null,
  },
  ...overrides,
});

describe("joinReason", () => {
  it("matches the same PII in the PDF address", () => {
    const reason = joinReason(article(), {
      id: 11,
      url: "https://www.sciencedirect.com/science/article/pii/S0167739X17300012/pdfft?md5=x&pid=1",
    });
    expect(reason).toBe("same number in the address");
  });

  it("matches the same DOI in the PDF address", () => {
    const reason = joinReason(
      article({
        url: "https://dl.acm.org/doi/10.1145/3442188.3445922",
        page: { doi: "10.1145/3442188.3445922", arxiv: null, pdf: null },
      }),
      { id: 11, url: "https://dl.acm.org/doi/pdf/10.1145/3442188.3445922?download=true" },
    );
    expect(reason).toBe("same number in the address");
  });

  it("matches the same arXiv id in the PDF address", () => {
    const reason = joinReason(
      article({
        url: "https://arxiv.org/abs/1706.03762",
        page: { doi: null, arxiv: "1706.03762", pdf: null },
      }),
      { id: 11, url: "https://arxiv.org/pdf/1706.03762v5" },
    );
    expect(reason).toBe("same number in the address");
  });

  it("matches the page's own PDF link regardless of query", () => {
    const reason = joinReason(
      article({
        url: "https://proceedings.neurips.cc/paper/2017/hash/abc-Abstract.html",
        page: {
          doi: null,
          arxiv: null,
          pdf: "https://proceedings.neurips.cc/paper_files/paper/2017/file/abc-Paper.pdf",
        },
      }),
      { id: 12, url: "https://proceedings.neurips.cc/paper_files/paper/2017/file/abc-Paper.pdf?x=1" },
    );
    expect(reason).toBe("the page's own PDF link");
  });

  it("matches a PDF opened from the article's tab (openerTabId)", () => {
    const reason = joinReason(article({ tabId: 10 }), {
      id: 11,
      url: "https://example.org/paper.pdf",
      openerTabId: 10,
    });
    expect(reason).toBe("opened from the paper's page");
  });

  it("matches a PDF with a referrer from the paper's page", () => {
    const reason = joinReason(
      article({ tabId: 10 }),
      { id: 11, url: "https://example.org/paper.pdf" },
      { referrer: "https://www.sciencedirect.com/science/article/pii/S0167739X17300012" },
    );
    expect(reason).toBe("came from the paper's page");
  });

  it("matches a PDF that replaced the paper in the same tab", () => {
    const reason = joinReason(article({ tabId: 10 }), { id: 10, url: "https://example.org/paper.pdf" });
    expect(reason).toBe("the paper's page was replaced in the same tab");
  });

  it("does not match an unrelated PDF", () => {
    const reason = joinReason(article({ tabId: 10 }), {
      id: 20,
      url: "https://example.org/another.pdf",
      openerTabId: 3,
    });
    expect(reason).toBeNull();
  });

  it("does not match when the tab id was cleared and the PDF is unrelated", () => {
    const reason = joinReason(article({ tabId: null }), {
      id: 10,
      url: "https://example.org/another.pdf",
      openerTabId: 10,
    });
    expect(reason).toBeNull();
  });

  it("returns null without a previous article", () => {
    expect(joinReason(null, { id: 1, url: "https://example.org/paper.pdf" })).toBeNull();
  });

  it("does not join through same tab, opener or referrer when the PDF names another DOI", () => {
    const paper = article({
      url: "https://dl.acm.org/doi/10.1145/3442188.3445922",
      page: { doi: "10.1145/3442188.3445922", arxiv: null, pdf: null },
      tabId: 10,
    });
    const otherDoi = "https://example.org/doi/pdf/10.1000/other.paper.99";
    expect(joinReason(paper, { id: 10, url: otherDoi })).toBeNull();
    expect(joinReason(paper, { id: 11, url: otherDoi, openerTabId: 10 })).toBeNull();
    expect(
      joinReason(paper, { id: 11, url: otherDoi }, { referrer: paper.url }),
    ).toBeNull();
  });

  it("does not join through same tab, opener or referrer when the PDF names another arXiv id", () => {
    const paper = article({
      url: "https://arxiv.org/abs/1706.03762",
      page: { doi: null, arxiv: "1706.03762", pdf: null },
      tabId: 10,
    });
    const otherArxiv = "https://arxiv.org/pdf/1810.04805";
    expect(joinReason(paper, { id: 10, url: otherArxiv })).toBeNull();
    expect(joinReason(paper, { id: 11, url: otherArxiv, openerTabId: 10 })).toBeNull();
    expect(joinReason(paper, { id: 11, url: otherArxiv }, { referrer: paper.url })).toBeNull();
  });

  it("does not join a DOI paper to a PDF that names another arXiv id (and the reverse)", () => {
    const doiPaper = article({
      url: "https://example.org/doi/10.1000/paper.a",
      page: { doi: "10.1000/paper.a", arxiv: null, pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(doiPaper, { id: 11, url: "https://arxiv.org/pdf/1810.04805", openerTabId: 10 }),
    ).toBeNull();
    const arxivPaper = article({
      url: "https://arxiv.org/abs/1706.03762",
      page: { doi: null, arxiv: "1706.03762", pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(
        arxivPaper,
        { id: 11, url: "https://example.org/doi/pdf/10.1000/another", openerTabId: 10 },
      ),
    ).toBeNull();
  });

  it("still joins the same paper when arxiv id and its DOI name each other", () => {
    const paper = article({
      url: "https://arxiv.org/abs/1706.03762",
      page: { doi: "10.48550/arXiv.1706.03762", arxiv: "1706.03762", pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(paper, {
        id: 11,
        url: "https://example.org/doi/pdf/10.48550/arXiv.1706.03762",
        openerTabId: 10,
      }),
    ).toBe("same number in the address");
  });

  it("still joins through weak rules when the paper has no ids to conflict with", () => {
    const paper = article({
      url: "https://example.org/article",
      page: { doi: null, arxiv: null, pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(paper, { id: 10, url: "https://example.org/doi/pdf/10.1000/other" }),
    ).toBe("the paper's page was replaced in the same tab");
  });

  it("does not match a DOI prefix inside a longer chapter DOI", () => {
    const paper = article({
      url: "https://link.springer.com/chapter/10.1007/978-3-030-58452-8",
      page: { doi: "10.1007/978-3-030-58452-8", arxiv: null, pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(paper, {
        id: 11,
        url: "https://example.org/files/10.1007/978-3-030-58452-8_13.pdf",
      }),
    ).toBeNull();
  });

  it("matches a DOI after end, /, ?, #, & and .pdf / .full.pdf", () => {
    const paper = article({
      url: "https://link.springer.com/chapter/10.1007/978-3-030-58452-8",
      page: { doi: "10.1007/978-3-030-58452-8", arxiv: null, pdf: null },
      tabId: 10,
    });
    for (const suffix of ["", "/", "/paper", "?x=1", "#frag", "&x=1", ".pdf", ".full.pdf", ".full"]) {
      const url = `https://example.org/files/10.1007/978-3-030-58452-8${suffix}`;
      expect(joinReason(paper, { id: 11, url }), suffix).toBe("same number in the address");
    }
  });

  it("needs a boundary before the id and accepts arXiv versions", () => {
    const paper = article({
      url: "https://link.springer.com/chapter/10.1007/978-3-030-58452-8",
      page: { doi: "10.1007/978-3-030-58452-8", arxiv: null, pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(paper, {
        id: 11,
        url: "https://example.org/files/x10.1007/978-3-030-58452-8.pdf",
      }),
    ).toBeNull();
    const arxivPaper = article({
      url: "https://arxiv.org/abs/1706.03762",
      page: { doi: null, arxiv: "1706.03762", pdf: null },
      tabId: 10,
    });
    expect(
      joinReason(arxivPaper, {
        id: 11,
        url: "https://arxiv.org/pdf/1706.03762v2.pdf",
      }),
    ).toBe("same number in the address");
    expect(
      joinReason(arxivPaper, {
        id: 11,
        url: "https://arxiv.org/pdf/1706.037620.pdf",
      }),
    ).toBeNull();
  });
});
