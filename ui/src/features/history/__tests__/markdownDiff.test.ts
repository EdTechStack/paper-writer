import { describe, expect, it } from "vitest";
import { blockKind, inline, toBlocks, toLines } from "../markdownDiff";

const span = (kind: "equal" | "insert" | "delete", text: string) => ({ kind, text }) as const;

describe("05F markdown diff", () => {
  it("keeps line structure and marks an inserted-only paragraph as NEW", () => {
    const blocks = toBlocks(
      toLines([
        span("equal", "One paragraph.\n\n"),
        span("insert", "The critique tokens are the missing piece.\n\n"),
        span("equal", "Next paragraph."),
      ]),
    );
    expect(blocks).toHaveLength(3);
    expect(blocks[0]!.isNew).toBe(false);
    expect(blocks[1]!.isNew).toBe(true);
    expect(blocks[2]!.isNew).toBe(false);
  });

  it("does not mark an edited paragraph as NEW", () => {
    const blocks = toBlocks(toLines([span("equal", "Lattice-Sequence does "), span("delete", "this"), span("insert", "that"), span("equal", " well.")]));
    expect(blocks).toHaveLength(1);
    expect(blocks[0]!.isNew).toBe(false);
  });

  it("recognises headings, quotes, bullets and tasks", () => {
    expect(blockKind({ segs: [{ kind: "equal", text: "## Why it matters" }] })).toBe("heading");
    expect(blockKind({ segs: [{ kind: "equal", text: "> a quote" }] })).toBe("quote");
    expect(blockKind({ segs: [{ kind: "equal", text: "- a bullet" }] })).toBe("bullet");
    expect(blockKind({ segs: [{ kind: "equal", text: "- [x] done" }] })).toBe("task");
    const [task] = toBlocks(toLines([span("equal", "- [x] Add Table 3.1")]));
    expect(task!.checked).toBe(true);
  });

  it("finds @cites and [[links]] inside a text run", () => {
    const tokens = inline("decide per segment @corrigan2024segmentlevel and [[Tessera reflection tokens]].");
    expect(tokens.find((t) => t.kind === "cite")?.text).toBe("@corrigan2024segmentlevel");
    expect(tokens.find((t) => t.kind === "link")).toMatchObject({ kind: "link", target: "Tessera reflection tokens" });
  });
});
