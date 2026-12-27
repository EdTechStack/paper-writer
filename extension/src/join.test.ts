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
});
