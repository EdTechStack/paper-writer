import { describe, expect, it } from "vitest";
import { inlineSegs, sourceDiff, type SourceRow } from "../sourceLines";

function lines(rows: SourceRow[]) {
  return rows.filter((r): r is Extract<SourceRow, { kind: "line" }> => r.kind === "line").map((r) => r.line);
}

describe("source diff (05I)", () => {
  it("keeps a modified line as one line with inline word marks", () => {
    const base = ["Intro", "Models differ in how often the granularity", "Outro"].join("\n");
    const target = ["Intro", "Models differ in the granularity", "Outro"].join("\n");
    const diff = sourceDiff(base, target);
    const changed = lines(diff.rows).filter((l) => l.status === "modified");
    expect(changed).toHaveLength(1);
    const segs = changed[0]!.segs;
    expect(segs.filter((s) => s.kind === "delete").map((s) => s.text).join("")).toContain("how often");
    const withoutDeletes = segs.filter((s) => s.kind !== "delete").map((s) => s.text).join("");
    expect(withoutDeletes).toBe("Models differ in the granularity");
    expect(changed[0]!.number).toBe(2);
  });

  it("marks fully added and fully removed lines separately", () => {
    const added = sourceDiff("A\nB", "A\nX\nY\nB");
    expect(lines(added.rows).filter((l) => l.status === "added").map((l) => l.segs[0]!.text)).toEqual(["X", "Y"]);
    const removed = sourceDiff("A\nX\nY\nB", "A\nB");
    const gone = lines(removed.rows).filter((l) => l.status === "removed");
    expect(gone.map((l) => l.segs[0]!.text)).toEqual(["X", "Y"]);
    expect(gone.every((l) => l.number === null)).toBe(true);
  });

  it("re-splits a reflowed paragraph onto target lines instead of red+green blocks", () => {
    const base = ["Models differ in how often they", "consult the retriever. Early systems", "retrieve once per query."].join("\n");
    const target = [
      "Models differ in the granularity at",
      "which they consult the retriever.",
      "Early systems retrieve once per query",
      "and cache the result.",
    ].join("\n");
    const rows = lines(sourceDiff(base, target).rows);
    expect(rows).toHaveLength(4);
    const all = rows.flatMap((l) => l.segs);
    expect(all.some((x) => x.kind === "delete")).toBe(true);
    expect(all.some((x) => x.kind === "insert")).toBe(true);
    expect(rows.filter((l) => l.status === "added" || l.status === "removed")).toHaveLength(0);
  });

  it("collapses long unchanged runs and lists the change rows", () => {
    const base = ["A", ...Array.from({ length: 10 }, (_, i) => `U${i}`), "B"].join("\n");
    const target = ["A2", ...Array.from({ length: 10 }, (_, i) => `U${i}`), "B2"].join("\n");
    const diff = sourceDiff(base, target);
    expect(diff.rows.filter((r) => r.kind === "collapsed")).toEqual([{ kind: "collapsed", count: 10 }]);
    expect(diff.changes).toHaveLength(2);
  });

  it("keeps word order and spacing exact", () => {
    const segs = inlineSegs("one two three", "one four three");
    expect(segs.filter((s) => s.kind !== "delete").map((s) => s.text).join("")).toBe("one four three");
    expect(segs.filter((s) => s.kind !== "insert").map((s) => s.text).join("")).toBe("one two three");
  });
});
