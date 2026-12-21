import { highlightRuns, matchRow, matchToken } from "../fuzzy";

describe("settings fuzzy match", () => {
  it("matches substrings case- and accent-insensitively", () => {
    expect(matchRow("LINE", "Line numbers")).toEqual({ title: [0, 1, 2, 3], subtitle: [] });
    expect(matchRow("munster", "University", "e.g. University of Münster")?.subtitle).toEqual([
      19, 20, 21, 22, 23, 24, 25,
    ]);
  });

  it("requires every token, preferring the title", () => {
    expect(matchRow("wrap source", "Wrap long lines", "the .typ source is never changed")).toEqual({
      title: [0, 1, 2, 3],
      subtitle: [9, 10, 11, 12, 13, 14],
    });
    expect(matchRow("wrap banana", "Wrap long lines", "the .typ source is never changed")).toBeNull();
  });

  it("accepts tight subsequences at a word start but not letter soup", () => {
    expect(matchToken("lnum", "line numbers")).not.toBeNull();
    expect(matchToken("spck", "spell check")).toEqual([0, 1, 6, 10]);
    // Letters exist in order but spread far apart / not at a word start.
    expect(matchToken("font", "soft-wraps at the pane edge — the .typ source is never changed")).toBeNull();
  });

  it("empty query matches everything without highlights", () => {
    expect(matchRow("  ", "Anything")).toEqual({ title: [], subtitle: [] });
  });

  it("splits text into highlight runs", () => {
    expect(highlightRuns("Font", [0, 1])).toEqual([
      { text: "Fo", hit: true },
      { text: "nt", hit: false },
    ]);
  });
});
