import { describe, expect, it } from "vitest";
import { paperIdentity, samePaper } from "../quotePaste";

describe("same paper across projects (Issue 11 §4, review)", () => {
  it("uses DOI when both have one", () => {
    expect(samePaper({ doi: "https://doi.org/10.1000/A", title: "One" }, { doi: "doi:10.1000/a", title: "Two" })).toBe(true);
    expect(samePaper({ doi: "10.1000/a", title: "Same" }, { doi: "10.1000/b", title: "Same" })).toBe(false);
  });

  it("falls through to arXiv, then PDF hash, then title", () => {
    expect(samePaper({ arxiv: "arXiv:2401.12345v2" }, { arxiv: "2401.12345" })).toBe(true);
    expect(samePaper({ arxiv: "2401.12345" }, { arxiv: "2401.99999" })).toBe(false);
    expect(samePaper({ pdfSha: "abc123", title: "x" }, { pdfSha: "abc123", title: "y" })).toBe(true);
    expect(samePaper({ pdfSha: "abc123" }, { pdfSha: "def456" })).toBe(false);
    expect(samePaper({ title: "On  Office Letters." }, { title: "on office letters" })).toBe(true);
    expect(samePaper({ title: "On Office Letters" }, { title: "Another Paper" })).toBe(false);
    expect(samePaper({}, {})).toBe(false);
  });

  it("reads the identity fields from a paper detail", () => {
    expect(paperIdentity({ doi: "10.1/x", arxiv: "2401.1", pdf_sha: "sha", row: { title: "T" } } as never)).toEqual({
      doi: "10.1/x",
      arxiv: "2401.1",
      pdfSha: "sha",
      title: "T",
    });
    expect(paperIdentity(null)).toEqual({});
  });
});
