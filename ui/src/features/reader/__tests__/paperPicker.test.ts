import type { ReadingRow } from "~/ipc/client";
import { citedInChapter, citeOccurrences, lineAt, recentlyOpened } from "../paperPicker";

const TEXT = [
  "= Retrieval Strategies <ch:retrieval>", // 1
  "",
  "verify them @abernathy2020selecting. Retrieval", // 3
  "at inference time @bellweather2020hidden.", // 4
  "see @tab:granularity", // 5
  "the whole output @abernathy2020selecting and @corrigan2024segmentlevel", // 6
  "mail a@b.de @unknown2020x", // 7
].join("\n");

const CANDIDATES = [
  { citekey: "abernathy2020selecting", title: "Retrieval-Grounded Generation", has_pdf: true },
  { citekey: "corrigan2024segmentlevel", title: "Tessera", has_pdf: true },
  { citekey: "bellweather2020hidden", title: "Quarry", has_pdf: true },
];

describe("Paper pane picker (03K)", () => {
  it("finds citations, skipping label refs and e-mail addresses", () => {
    expect(citeOccurrences(TEXT).map((o) => o.key)).toEqual(["abernathy2020selecting", "bellweather2020hidden", "abernathy2020selecting", "corrigan2024segmentlevel", "unknown2020x"]);
  });

  it("counts lines from 1", () => {
    expect(lineAt(TEXT, 0)).toBe(1);
    expect(lineAt(TEXT, TEXT.indexOf("@bellweather2020hidden"))).toBe(4);
  });

  it("lists the chapter's library papers nearest the cursor first, with the line of the closest citation", () => {
    const cursor = TEXT.indexOf("@abernathy2020selecting and") + "@abernathy2020selecting".length;
    const rows = citedInChapter(TEXT, cursor, CANDIDATES);
    expect(rows).toEqual([
      { citekey: "abernathy2020selecting", title: "Retrieval-Grounded Generation", line: 6, nearest: true },
      { citekey: "corrigan2024segmentlevel", title: "Tessera", line: 6, nearest: false },
      { citekey: "bellweather2020hidden", title: "Quarry", line: 4, nearest: false },
    ]);
  });

  it("skips papers without a PDF and keys outside the library", () => {
    const rows = citedInChapter(TEXT, 0, [{ ...CANDIDATES[0]!, has_pdf: false }]);
    expect(rows).toEqual([]);
  });

  it("lists recently opened papers newest first, without the chapter's ones", () => {
    const row = (citekey: string, last: string | null) => ({ paper: { citekey, title: citekey }, reading: { last_opened: last } }) as unknown as ReadingRow;
    const rows = [row("a", "2026-11-17T10:00:00Z"), row("b", "2026-11-18T09:00:00Z"), row("c", null), row("abernathy2020selecting", "2026-11-18T10:00:00Z")];
    expect(recentlyOpened(rows, new Set(["abernathy2020selecting"])).map((r) => r.citekey)).toEqual(["b", "a"]);
  });
});
