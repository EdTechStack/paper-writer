import { describe, expect, it } from "vitest";
import type { HighlightDto } from "~/ipc/client";
import { highlightRows, splitNote } from "../highlightRows";

const hl = (o: Partial<HighlightDto>): HighlightDto => ({
  id: "h",
  citekey: "abernathy2020selecting",
  page: 0,
  color: "yellow",
  kind: "text",
  text: "",
  rects: [],
  section: null,
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-11-01T10:00:00Z",
  edited: null,
  not_found: false,
  ...o,
});

describe("highlights below a paper note", () => {
  it("splits trailing cite keys off the margin note", () => {
    expect(splitNote("Retriever = Dune, frozen index — cf. Ballard 2020 @ballard2020twotower", ["ballard2020twotower"])).toEqual({
      note: "Retriever = Dune, frozen index — cf. Ballard 2020",
      cites: ["ballard2020twotower"],
    });
    expect(splitNote("mail me at a@b.de")).toEqual({ note: "mail me at a@b.de", cites: [] });
  });

  it("orders by page and position, quotes the text and drops empty rows", () => {
    const rows = highlightRows([
      hl({ id: "c", page: 3, text: "later", rects: [{ x0: 0, y0: 500, x1: 1, y1: 510 }] }),
      hl({ id: "b", page: 3, text: "earlier", rects: [{ x0: 0, y0: 100, x1: 1, y1: 110 }], color: "blue" }),
      hl({ id: "a", page: 1, text: "first", note: "why it matters", color: "pink" }),
      hl({ id: "area", page: 2, kind: "area" }),
    ]);
    expect(rows.map((r) => r.id)).toEqual(["a", "b", "c"]);
    expect(rows[0]).toMatchObject({ quote: "“first”", note: "why it matters", color: "pink" });
  });
});
