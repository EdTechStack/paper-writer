import { describe, expect, it, vi } from "vitest";
import type { ChromeApi } from "./chrome";
import {
  MAX_PDF_BYTES,
  PDF_PIECE_BYTES,
  PdfTooLargeError,
  decodeBase64,
  encodeBase64,
  fetchPdfFromPage,
  fetchPdfFromPanel,
  fileNameFromUrl,
  findPdf,
  isHttpPdfUrl,
  isPdf,
  pdfErrorText,
} from "./pdf";
import { fetchPdfInPage } from "./page";

const pdfBytes = (size = 16): Uint8Array => {
  const bytes = new Uint8Array(size);
  const head = new TextEncoder().encode("%PDF-1.4\n");
  bytes.set(head);
  return bytes;
};

describe("pdf helpers", () => {
  it("recognises a PDF header within the first 1024 bytes", () => {
    expect(isPdf(pdfBytes())).toBe(true);
    const late = new Uint8Array(1024 + 5);
    late.set(new TextEncoder().encode("%PDF-"), 1024);
    expect(isPdf(late)).toBe(false);
    expect(isPdf(new TextEncoder().encode("<html>"))).toBe(false);
  });

  it("round-trips base64 and has 256 KB pieces", () => {
    expect(PDF_PIECE_BYTES).toBe(256 * 1024);
    expect(MAX_PDF_BYTES).toBe(200 * 1024 * 1024);
    const bytes = pdfBytes(700_000);
    const decoded = decodeBase64(encodeBase64(bytes));
    expect(decoded).toEqual(bytes);
  });

  it("extracts file names from PDF addresses", () => {
    expect(fileNameFromUrl("https://example.org/a/paper%20one.pdf?x=1")).toBe("paper one.pdf");
    expect(fileNameFromUrl("not a url")).toBeNull();
  });

  it("gives plain PDF error texts", () => {
    expect(pdfErrorText("too-large")).toContain("too large");
    expect(pdfErrorText("not-pdf")).toContain("could not be read");
    expect(pdfErrorText("none")).toContain("could not be found");
  });
});

describe("findPdf", () => {
  const result = (bytes: Uint8Array, status = 200) => ({ status, type: "application/pdf", bytes });

  it("tries the panel first, then the page, for a linked PDF", async () => {
    const calls: string[] = [];
    const found = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: null,
      pageTabId: 5,
      fetchPanel: async () => {
        calls.push("panel");
        return result(new TextEncoder().encode("<html>login</html>"));
      },
      fetchPage: async () => {
        calls.push("page");
        return result(pdfBytes());
      },
    });
    expect(calls).toEqual(["panel", "page"]);
    expect(found.ok).toBe(true);
    if (found.ok) expect(found.how).toBe("page");
  });

  it("tries the open PDF tab first, then the panel", async () => {
    const calls: string[] = [];
    const found = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: 9,
      pageTabId: 5,
      fetchPanel: async () => {
        calls.push("panel");
        return result(pdfBytes());
      },
      fetchPage: async (tabId) => {
        calls.push(`page:${tabId}`);
        return result(pdfBytes());
      },
    });
    expect(calls).toEqual(["page:9"]);
    expect(found.ok).toBe(true);
    if (found.ok) expect(found.how).toBe("page");
  });

  it("falls back to the panel when the page fetch fails", async () => {
    const calls: string[] = [];
    const found = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: 9,
      pageTabId: 5,
      fetchPanel: async () => {
        calls.push("panel");
        return result(pdfBytes());
      },
      fetchPage: async () => {
        calls.push("page");
        throw new Error("Failed to fetch");
      },
    });
    expect(calls).toEqual(["page", "panel"]);
    expect(found.ok).toBe(true);
    if (found.ok) expect(found.how).toBe("panel");
  });

  it("says not-pdf when bytes were fetched but no %PDF header", async () => {
    const found = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: null,
      pageTabId: 5,
      fetchPanel: async () => result(new TextEncoder().encode("<html></html>")),
      fetchPage: async () => result(new TextEncoder().encode("<html></html>")),
    });
    expect(found.ok).toBe(false);
    if (!found.ok) expect(found.reason).toBe("not-pdf");
  });

  it("says none when both ways error and never returns a too-large PDF", async () => {
    const none = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: null,
      pageTabId: 5,
      fetchPanel: async () => {
        throw new Error("blocked");
      },
      fetchPage: async () => {
        throw new Error("blocked");
      },
    });
    expect(none.ok).toBe(false);
    if (!none.ok) expect(none.reason).toBe("none");

    const huge = new Uint8Array(MAX_PDF_BYTES + 1);
    huge.set(new TextEncoder().encode("%PDF-1.4"));
    const tooLarge = await findPdf({
      url: "https://example.org/paper.pdf",
      openTabId: null,
      pageTabId: 5,
      fetchPanel: async () => result(huge),
      fetchPage: async () => {
        throw new Error("should not run");
      },
    });
    expect(tooLarge.ok).toBe(false);
    if (!tooLarge.ok) expect(tooLarge.reason).toBe("too-large");
  });
});

describe("fetchPdfFromPage", () => {
  it("runs the self-contained function and decodes its base64", async () => {
    const api = {
      scripting: {
        executeScript: vi.fn(async () => [{ result: { status: 200, type: "application/pdf", data: encodeBase64(pdfBytes(20)) } }]),
      },
    } as unknown as ChromeApi;
    const result = await fetchPdfFromPage(api, 7, "https://example.org/paper.pdf");
    expect(result.status).toBe(200);
    expect(isPdf(result.bytes)).toBe(true);
    expect(api.scripting.executeScript).toHaveBeenCalledWith({
      target: { tabId: 7 },
      args: ["https://example.org/paper.pdf"],
      func: fetchPdfInPage,
    });
  });

  it("throws when the page reports an error", async () => {
    const api = {
      scripting: { executeScript: vi.fn(async () => [{ result: { error: "Failed to fetch" } }]) },
    } as unknown as ChromeApi;
    await expect(fetchPdfFromPage(api, 7, "https://example.org/paper.pdf")).rejects.toThrow(
      "Failed to fetch",
    );
  });

  it("refuses non-http(s) addresses before fetching", async () => {
    expect(isHttpPdfUrl("https://example.org/a.pdf")).toBe(true);
    expect(isHttpPdfUrl("http://example.org/a.pdf")).toBe(true);
    expect(isHttpPdfUrl("file:///tmp/a.pdf")).toBe(false);
    expect(isHttpPdfUrl("ftp://example.org/a.pdf")).toBe(false);
    expect(isHttpPdfUrl("javascript:alert(1)")).toBe(false);

    const fetchSpy = vi.fn();
    await expect(fetchPdfFromPanel("file:///tmp/a.pdf", fetchSpy as unknown as typeof fetch)).rejects.toThrow(
      /http\(s\)/,
    );
    expect(fetchSpy).not.toHaveBeenCalled();

    const api = { scripting: { executeScript: vi.fn() } } as unknown as ChromeApi;
    await expect(fetchPdfFromPage(api, 1, "ftp://example.org/a.pdf")).rejects.toThrow(/http\(s\)/);
    expect(api.scripting.executeScript).not.toHaveBeenCalled();

    const panel = vi.fn();
    const pageFetch = vi.fn();
    const found = await findPdf({
      url: "file:///tmp/a.pdf",
      openTabId: null,
      pageTabId: 1,
      fetchPanel: panel,
      fetchPage: pageFetch,
    });
    expect(found.ok).toBe(false);
    expect(panel).not.toHaveBeenCalled();
    expect(pageFetch).not.toHaveBeenCalled();
  });

  it("checks content-length against 200 MB before reading the body (panel and page)", async () => {
    const arrayBuffer = vi.fn(async () => new ArrayBuffer(0));
    const bigFetch = vi.fn(async () => ({
      status: 200,
      headers: {
        get: (name: string) =>
          name.toLowerCase() === "content-length" ? String(MAX_PDF_BYTES + 1) : "application/pdf",
      },
      arrayBuffer,
      body: null,
    }));
    await expect(
      fetchPdfFromPanel("https://example.org/big.pdf", bigFetch as unknown as typeof fetch),
    ).rejects.toBeInstanceOf(PdfTooLargeError);
    expect(arrayBuffer).not.toHaveBeenCalled();

    const execute = vi.fn(async () => [{ result: { status: 200, type: "application/pdf", tooLarge: true } }]);
    const api = { scripting: { executeScript: execute } } as unknown as ChromeApi;
    await expect(fetchPdfFromPage(api, 1, "https://example.org/big.pdf")).rejects.toBeInstanceOf(
      PdfTooLargeError,
    );

    const found = await findPdf({
      url: "https://example.org/big.pdf",
      openTabId: null,
      pageTabId: 1,
      fetchPanel: async () => {
        throw new PdfTooLargeError();
      },
      fetchPage: async () => {
        throw new Error("should not run");
      },
    });
    expect(found.ok).toBe(false);
    if (!found.ok) expect(found.reason).toBe("too-large");
  });

  it("streams the panel fetch and reports bytes and total", async () => {
    const chunks = [new Uint8Array(10).fill(1), new Uint8Array(8).fill(2), new Uint8Array(6).fill(3)];
    let index = 0;
    const body = {
      getReader: () => ({
        read: async () =>
          index < chunks.length
            ? { done: false, value: chunks[index++] }
            : { done: true, value: undefined },
        cancel: async () => {},
      }),
    };
    const fakeFetch = vi.fn(async () => ({
      status: 200,
      headers: {
        get: (name: string) => {
          const key = name.toLowerCase();
          if (key === "content-length") return "24";
          if (key === "content-type") return "application/pdf";
          return null;
        },
      },
      body,
    }));
    const progress: Array<{ done: number; total: number | null }> = [];
    const result = await fetchPdfFromPanel(
      "https://example.org/paper.pdf",
      fakeFetch as unknown as typeof fetch,
      (update) => progress.push(update),
    );
    expect(result.bytes).toHaveLength(24);
    expect(progress).toEqual([
      { done: 0, total: 24 },
      { done: 10, total: 24 },
      { done: 18, total: 24 },
      { done: 24, total: 24 },
    ]);
  });
});
