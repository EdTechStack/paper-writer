import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import {
  adoptCopiedQuote,
  clipboardMatches,
  clearCopiedQuote,
  copiedQuote,
  noteQuoteMarkdown,
  pageLabelForSource,
  quoteToastTitle,
  rememberCopiedQuote,
  resolveCopiedQuote,
  shortAuthorYear,
  type CopiedQuoteInput,
} from "../copiedQuote";
import { fallbackCiteContext } from "../format";

const base = (over: Partial<CopiedQuoteInput> = {}): CopiedQuoteInput => ({
  projectId: "p1",
  citekey: "khan2018",
  text: "A letter from an office is never only a message.",
  clipboard: "A letter from an office is never only a message.",
  page: 3,
  lastPage: 3,
  rects: [{ x0: 0, y0: 0, x1: 10, y1: 10 }],
  section: "§2 Methods",
  prefix: "",
  suffix: "",
  color: "yellow",
  highlightId: null,
  area: false,
  paperTitle: "On Office Letters",
  paperShort: "Khan 2018",
  sourceProjectTitle: "Master's Thesis",
  ...over,
});

afterEach(() => {
  clearCopiedQuote();
  clearMocks();
});

describe("copied quote memory (Issue 11 §4)", () => {
  it("matches the clean text, also with Windows line ends in the clipboard", () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "pdf" }) });
    const s = rememberCopiedQuote(base());
    expect(clipboardMatches(s, "A letter from an office is never only a message.")).toBe(true);
    expect(clipboardMatches(s, "A letter from an office is never\r\nonly a message.")).toBe(true);
    expect(clipboardMatches(s, "Something else entirely.")).toBe(false);
  });

  it("pastes plain text again after a restart (memory cleared)", () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "pdf" }) });
    const s = rememberCopiedQuote(base());
    clearCopiedQuote();
    expect(copiedQuote()).toBeNull();
    expect(clipboardMatches(s, s.text)).toBe(true); // old object only; new window has no memory
  });

  it("knows a printed page from the PDF page alone", async () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["6791", "6792", "6793", "6794"], source: "label" }) });
    const printed = await resolveCopiedQuote(rememberCopiedQuote(base({ citekey: "brattle2024input", paperShort: "Brattle et al. 2024" })))!;
    expect(printed!.printedKnown).toBe(true);
    expect(pageLabelForSource(printed!, fallbackCiteContext("main.typ"))).toBe("p. 6794");
    expect(quoteToastTitle(printed!, fallbackCiteContext("main.typ"))).toBe("Quoted from Brattle et al. 2024, p. 6794");

    clearCopiedQuote();
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "pdf" }) });
    const pdf = await resolveCopiedQuote(rememberCopiedQuote(base({ page: 3, lastPage: 3 })))!;
    expect(pdf!.printedKnown).toBe(false);
    expect(pageLabelForSource(pdf!)).toBe("PDF page 4");
    expect(quoteToastTitle(pdf!)).toBe("Quoted from Khan 2018, PDF page 4");
  });

  it("formats two pages and web pages without a printed number", async () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["4455", "4456"], source: "entry" }) });
    const two = await resolveCopiedQuote(rememberCopiedQuote(base({ page: 0, lastPage: 1 })))!;
    expect(pageLabelForSource(two!, fallbackCiteContext("main.typ"))).toBe("pp. 4455–4456");
    expect(two!.pages).toEqual({ from: "4455", to: "4456" });

    clearCopiedQuote();
    mockCommands({ library_printed_pages: () => ({ labels: [], source: null }) });
    const web = await resolveCopiedQuote(rememberCopiedQuote(base()))!;
    expect(web!.pages).toBeNull();
    expect(quoteToastTitle(web!)).toBe("Quoted from Khan 2018");
  });

  it("area highlights remember only their clipboard citation", () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "pdf" }) });
    const s = rememberCopiedQuote(base({ text: "", clipboard: "@khan2018[p. 4]", area: true }));
    expect(clipboardMatches(s, "@khan2018[p. 4]")).toBe(true);
    expect(clipboardMatches(s, "a letter")).toBe(false);
  });

  it("notes get their own quote format with paper and page", async () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }) });
    const s = await resolveCopiedQuote(rememberCopiedQuote(base()))!;
    expect(noteQuoteMarkdown(s!)).toBe("> “A letter from an office is never only a message.”\n>\n> — @khan2018, p. 4");
  });

  it("adopts the main window's event in the Notes window", () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "pdf" }) });
    const s = adoptCopiedQuote({
      project_id: "p1",
      citekey: "khan2018",
      text: "A letter",
      clipboard: "A letter",
      page: 3,
      last_page: 3,
      area: false,
      highlight_id: null,
      paper_title: "On Office Letters",
      paper_short: "Khan 2018",
      source_project_title: "Master's Thesis",
    });
    expect(copiedQuote()).toBe(s);
    expect(s.text).toBe("A letter");
  });

  it("builds short author-year labels", () => {
    expect(shortAuthorYear([{ family: "Khan" }], "Khan", 2018)).toBe("Khan 2018");
    expect(shortAuthorYear([{ family: "A" }, { family: "B" }], "A and B", 2020)).toBe("A & B 2020");
    expect(shortAuthorYear([{ family: "A" }, { family: "B" }, { family: "C" }], "A et al.", 2020)).toBe("A et al. 2020");
    expect(shortAuthorYear(undefined, "Abernathy et al.", 2020)).toBe("Abernathy et al. 2020");
  });
});
