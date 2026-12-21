import { GAP_PAGE } from "~/features/preview/api";
import type { CursorBoxDto, PageInfo } from "~/ipc/client";
import {
  AFTER_EYEBROW,
  BEFORE_EYEBROW,
  chaptersLabel,
  currentTarget,
  dropOffsets,
  fieldAtPoint,
  insertionIndex,
  MAIN_TEXT,
  mainTextPagesLabel,
  movePart,
  overlaysFromMarkers,
  pageOverlay,
  partsAtPage,
  partBlocks,
  partTargets,
  stepTarget,
  citationLabel,
  fieldAtOffset,
  focusOffset,
  fontLabel,
  formatDate,
  languageChoices,
  languagesLabel,
  monthGrid,
  overlaysFromBoxes,
  spreadPages,
  textValue,
  toUpdates,
  valueText,
} from "../model";
import { demoInfo, munsterForm } from "./fixtures";

describe("form mapping", () => {
  const form = munsterForm();
  const f = (key: string) => form.fields.find((x) => x.key === key)!;

  it("maps values to editable text and back", () => {
    expect(valueText(f("title").value)).toMatch(/^When to Retrieve/);
    expect(valueText({ kind: "auto" })).toBe("");
    expect(valueText({ kind: "image", path: "figures/logo.svg" })).toBe("figures/logo.svg");
    expect(valueText({ kind: "raw", source: "upper(x)" })).toBe("upper(x)");
    expect(textValue(f("author"), "Lena")).toEqual({ kind: "text", value: "Lena" });
    // Clearing an optional field writes `none`, a required one keeps an empty string.
    expect(textValue(f("supervisor"), "")).toEqual({ kind: "none" });
    expect(textValue(f("author"), "")).toEqual({ kind: "text", value: "" });
    expect(textValue(f("submission"), "2027-03-01")).toEqual({ kind: "date", value: "2027-03-01" });
  });

  it("formats dates, fonts, citations and languages like the design", () => {
    expect(formatDate("2027-02-14")).toBe("14 February 2027");
    expect(formatDate("not a date")).toBe("not a date");
    expect(fontLabel({ body_font: "Libertinus Serif", body_size: 11 })).toBe("Libertinus Serif, 11 pt");
    expect(fontLabel({ body_font: "Libertinus Serif", body_size: 10.5 })).toBe("Libertinus Serif, 10.5 pt");
    expect(citationLabel(form.typography)).toBe("IEEE — numeric [1]");
    expect(languagesLabel(["en", "de"])).toBe("EN + DE");
    expect(languageChoices(["en", "de"])).toEqual([["en"], ["de"], ["en", "de"]]);
  });

  it("serializes front matter rows in order with their options", () => {
    expect(toUpdates(form.front_matter).slice(0, 3)).toEqual([
      { key: "abstract", side: "before", enabled: true, languages: ["en", "de"], depth: null },
      { key: "toc", side: "before", enabled: true, languages: null, depth: 2 },
      { key: "list-of-figures", side: "before", enabled: true, languages: null, depth: null },
    ]);
  });
});

describe("document parts", () => {
  const rows = munsterForm().front_matter;
  const keys = (r: { key: string; side: string }[]) => r.map((x) => `${x.side === "after" ? "+" : ""}${x.key}`);

  it("lists the parts before, the main text, then the parts after", () => {
    expect(partBlocks(rows)).toEqual([
      BEFORE_EYEBROW,
      "abstract",
      "toc",
      "list-of-figures",
      "list-of-tables",
      "acknowledgements",
      MAIN_TEXT,
      AFTER_EYEBROW,
      "bibliography",
      "appendix",
      "declaration",
    ]);
    expect(chaptersLabel(6)).toBe("6 chapters");
    expect(chaptersLabel(1)).toBe("1 chapter");
  });

  it("offers only the drop positions a part's placement allows; fixed parts have none", () => {
    // Acknowledgements (either): 3 before positions (it is one of 3 movable before parts) + 3 after positions.
    expect(partTargets(rows, "acknowledgements")).toEqual([
      { side: "before", index: 0 },
      { side: "before", index: 1 },
      { side: "before", index: 2 },
      { side: "after", index: 0 },
      { side: "after", index: 1 },
      { side: "after", index: 2 },
    ]);
    // Appendix (after only) never crosses the main text.
    expect(partTargets(rows, "appendix").every((t) => t.side === "after")).toBe(true);
    expect(partTargets(rows, "bibliography")).toEqual([]);
    expect(currentTarget(rows, "acknowledgements")).toEqual({ side: "before", index: 2 });
    expect(currentTarget(rows, "declaration")).toEqual({ side: "after", index: 1 });
  });

  it("moves a part across the main text and changes its side; fixed parts stay put", () => {
    expect(keys(movePart(rows, "acknowledgements", { side: "after", index: 0 }))).toEqual([
      "abstract",
      "toc",
      "list-of-figures",
      "list-of-tables",
      "+bibliography",
      "+acknowledgements",
      "+appendix",
      "+declaration",
    ]);
    expect(keys(movePart(rows, "declaration", { side: "before", index: 0 }))).toEqual([
      "abstract",
      "toc",
      "declaration",
      "list-of-figures",
      "list-of-tables",
      "acknowledgements",
      "+bibliography",
      "+appendix",
    ]);
    // Within a side.
    expect(keys(movePart(rows, "list-of-figures", { side: "before", index: 2 })).slice(0, 5)).toEqual([
      "abstract",
      "toc",
      "list-of-tables",
      "acknowledgements",
      "list-of-figures",
    ]);
    // A side the placement forbids, or a fixed part: no change.
    expect(movePart(rows, "appendix", { side: "before", index: 0 })).toEqual(rows);
    expect(movePart(rows, "bibliography", { side: "after", index: 2 })).toEqual(rows);
  });

  it("⌥↑ / ⌥↓ step through the positions and cross the main text", () => {
    expect(stepTarget(rows, "acknowledgements", 1)).toEqual({ side: "after", index: 0 });
    expect(stepTarget(rows, "declaration", -1)).toEqual({ side: "after", index: 0 });
    const declFirstAfter = movePart(rows, "declaration", { side: "after", index: 0 });
    expect(stepTarget(declFirstAfter, "declaration", -1)).toEqual({ side: "before", index: 3 });
    // Appendix rubber-bands at the main text: no step up out of "after".
    expect(stepTarget(rows, "appendix", -1)).toBeNull();
    expect(stepTarget(rows, "list-of-figures", -1)).toBeNull();
  });

  it("serializes the new order with sides (the update payload)", () => {
    const next = movePart(rows, "declaration", { side: "before", index: 0 });
    expect(toUpdates(next).map((u) => [u.key, u.side])).toEqual([
      ["abstract", "before"],
      ["toc", "before"],
      ["declaration", "before"],
      ["list-of-figures", "before"],
      ["list-of-tables", "before"],
      ["acknowledgements", "before"],
      ["bibliography", "after"],
      ["appendix", "after"],
    ]);
  });

  it("drag layout: the origin closes, the gap opens where the row lands, every block in between shifts", () => {
    // eyebrow(28) a(40) b(40) main(8+44) eyebrow(46) c(40)
    const boxes = [
      { top: 0, height: 28 },
      { top: 28, height: 40 },
      { top: 68, height: 40 },
      { top: 116, height: 44 },
      { top: 160, height: 46 },
      { top: 206, height: 40 },
    ];
    // b (2) lands after c: main, eyebrow and c move up one row; b lands below c.
    expect(dropOffsets(boxes, 2, 5)).toEqual([0, 0, 138, -40, -40, -40]);
    // b lands before c (first after position): c keeps its place.
    expect(dropOffsets(boxes, 2, 4)).toEqual([0, 0, 98, -40, -40, 0]);
    // Back home: nothing moves.
    expect(dropOffsets(boxes, 2, 2)).toEqual([0, 0, 0, 0, 0, 0]);
    const blocks = partBlocks(rows);
    expect(insertionIndex(blocks, rows, "acknowledgements", { side: "after", index: 0 })).toBe(blocks.indexOf("appendix") - 1);
    expect(insertionIndex(blocks, rows, "acknowledgements", { side: "before", index: 2 })).toBe(blocks.indexOf(MAIN_TEXT) - 1);
  });

  it("labels the main text's own page range", () => {
    expect(mainTextPagesLabel(demoInfo())).toBe("pp. 1–47");
    expect(mainTextPagesLabel(demoInfo({ back_matter_page: null }))).toBe("pp. 1–50");
    expect(mainTextPagesLabel(null)).toBe("");
  });
});

describe("preview ⇄ fields", () => {
  const form = munsterForm();
  const pages: PageInfo[] = [
    { hash: "a".repeat(32), width_pt: 595, height_pt: 842 },
    { hash: "b".repeat(32), width_pt: 595, height_pt: 842 },
  ];

  it("maps a click offset in template.typ to the field containing it", () => {
    expect(fieldAtOffset(form.fields, 301)?.key).toBe("title");
    expect(fieldAtOffset(form.fields, 371)?.key).toBe("title");
    expect(fieldAtOffset(form.fields, 390)?.key).toBe("author");
    expect(fieldAtOffset(form.fields, 10)).toBeUndefined();
    expect(fieldAtOffset(form.fields, 375)).toBeUndefined();
  });

  it("asks the engine just inside the value", () => {
    expect(focusOffset({ from: 300, to: 371 })).toBe(301);
    expect(focusOffset({ from: 5, to: 5 })).toBe(5);
    expect(focusOffset({ from: null, to: null })).toBeNull();
  });

  it("builds one padded overlay per page from cursor boxes", () => {
    const boxes: CursorBoxDto[] = [
      { page: 0, x_pt: 120, top_pt: 200, bottom_pt: 240, cursor_x_pt: 120, cursor_y_pt: 210 },
      { page: 0, x_pt: 110, top_pt: 236, bottom_pt: 260, cursor_x_pt: 110, cursor_y_pt: 250 },
    ];
    expect(overlaysFromBoxes(boxes, pages, "Title")).toEqual([
      { page: 0, x_pt: 104, y_pt: 194, width_pt: 595 - 220 + 12, height_pt: 72, label: "Title" },
    ]);
    expect(overlaysFromBoxes([{ ...boxes[0]!, x_pt: null }], pages, "Title")).toEqual([]);
  });

  it("shows the parts before and after the main text in the spread", () => {
    const all = Array.from({ length: 56 }, () => pages[0]!);
    expect(spreadPages(all, demoInfo())).toEqual([0, 1, 2, 3, 4, 5, GAP_PAGE, 53, 54, 55]);
    expect(spreadPages(all, demoInfo({ back_matter_page: null }))).toEqual([0, 1, 2, 3, 4, 5, GAP_PAGE]);
    expect(spreadPages(all, null)).toEqual([0, 1, GAP_PAGE]);
    expect(spreadPages(all.slice(0, 2), null)).toEqual([0, 1]); // no main text left out: no gap
    expect(spreadPages(all.slice(0, 1), demoInfo())).toEqual([0]);
  });

  it("shows the parts of a LaTeX file without our labels (title page + part pages)", () => {
    const all = Array.from({ length: 13 }, () => pages[0]!);
    const part = (key: string, page: number) => ({ kind: "part" as const, key, page, x_pt: 0, y_pt: 0, width_pt: 595, height_pt: 842 });
    const seminar = demoInfo({
      page_count: 13,
      front_matter_pages: 0,
      back_matter_page: 9,
      markers: [part("abstract", 0), part("toc", 0), part("appendix", 9), part("bibliography", 10)],
    });
    expect(spreadPages(all, seminar)).toEqual([0, GAP_PAGE, 9, 10, 11, 12]);
    expect(partsAtPage(seminar.markers, 0, seminar)).toEqual(["abstract", "toc"]); // one page, both parts
    expect(partsAtPage(seminar.markers, 4, seminar)).toEqual([]); // main text
    expect(partsAtPage(seminar.markers, 9, seminar)).toEqual(["appendix"]);
    expect(partsAtPage(seminar.markers, 11, seminar)).toEqual(["bibliography"]);
  });
});

describe("field ⇄ page markers (§B7) and page → part (§B8)", () => {
  const info = demoInfo();
  const pages: PageInfo[] = Array.from({ length: 56 }, () => ({ hash: "a".repeat(32), width_pt: 595, height_pt: 842 }));

  it("outlines every rendered place of a field; identical values get different boxes", () => {
    const sup = overlaysFromMarkers(info.markers, "supervisor", "Supervisor");
    const first = overlaysFromMarkers(info.markers, "first-assessor", "First assessor");
    expect(sup).toEqual([{ page: 0, x_pt: 294, y_pt: 634, width_pt: 152, height_pt: 24, label: "Supervisor" }]);
    expect(first).toHaveLength(1);
    expect(first[0]!.y_pt).not.toBe(sup[0]!.y_pt);
    // Author is on the title page and in the declaration.
    expect(overlaysFromMarkers(info.markers, "author", "Author").map((o) => o.page)).toEqual([0, 55]);
    expect(overlaysFromMarkers(info.markers, "email", "Email")).toEqual([]);
  });

  it("maps a click inside a field box to that field, the smallest box winning", () => {
    expect(fieldAtPoint(info.markers, { page: 0, x_pt: 350, y_pt: 645 })).toBe("supervisor");
    expect(fieldAtPoint(info.markers, { page: 0, x_pt: 350, y_pt: 665 })).toBe("first-assessor");
    expect(fieldAtPoint(info.markers, { page: 55, x_pt: 100, y_pt: 505 })).toBe("author");
    expect(fieldAtPoint(info.markers, { page: 0, x_pt: 20, y_pt: 20 })).toBeUndefined();
    const nested = [...info.markers, { kind: "field", key: "degree", page: 0, x_pt: 300, y_pt: 638, width_pt: 20, height_pt: 8 }];
    expect(fieldAtPoint(nested, { page: 0, x_pt: 305, y_pt: 640 })).toBe("degree");
  });

  it("maps a page to the part it belongs to (until the next part, the main text or the end)", () => {
    expect(partsAtPage(info.markers, 0, info)).toEqual([]); // title page
    expect(partsAtPage(info.markers, 1, info)).toEqual(["abstract"]);
    expect(partsAtPage(info.markers, 2, info)).toEqual(["abstract"]);
    expect(partsAtPage(info.markers, 4, info)).toEqual(["list-of-figures"]);
    expect(partsAtPage(info.markers, 5, info)).toEqual(["acknowledgements"]);
    expect(partsAtPage(info.markers, 6, info)).toEqual([]); // main text
    expect(partsAtPage(info.markers, 52, info)).toEqual([]);
    expect(partsAtPage(info.markers, 54, info)).toEqual(["bibliography"]);
    expect(partsAtPage(info.markers, 55, info)).toEqual(["declaration"]);
  });

  it("outlines the whole clicked page with the part's label", () => {
    expect(pageOverlay(4, pages, "List of figures")).toEqual([
      { page: 4, x_pt: 0, y_pt: 0, width_pt: 595, height_pt: 842, label: "List of figures", kind: "page" },
    ]);
    expect(pageOverlay(99, pages, "x")).toEqual([]);
  });
});

describe("calendar", () => {
  it("starts weeks on Monday and fills 6 weeks", () => {
    const grid = monthGrid(2027, 1); // February 2027 starts on a Monday
    expect(grid).toHaveLength(42);
    expect(grid[0]).toMatchObject({ day: 1, inMonth: true, iso: "2027-02-01" });
    expect(grid.filter((d) => d.inMonth)).toHaveLength(28);
    const april = monthGrid(2027, 3); // April 1 2027 is a Thursday
    expect(april[0]).toMatchObject({ iso: "2027-03-29", inMonth: false });
    expect(april[3]).toMatchObject({ iso: "2027-04-01", inMonth: true });
  });
});
