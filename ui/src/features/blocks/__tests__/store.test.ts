import { describe, expect, it } from "vitest";
import type { Block, BlockEntry, BlockImportItem } from "~/ipc/client";
import {
  badFileTitle,
  classifyBlocks,
  documentLanguage,
  filterBlocks,
  hiddenEngineLabel,
  lineSegments,
  summarizeImport,
  summaryLine,
  syntaxLabel,
} from "../store";

function block(over: Partial<Block> & Pick<Block, "id" | "name">): Block {
  return {
    syntax: "plain",
    language: "en",
    text: "First line of the block.",
    fields: [],
    created: "2026-11-05T10:00:00Z",
    updated: "2026-11-05T10:00:00Z",
    ...over,
  };
}

function entry(b: Block, file = `${b.id}.toml`): BlockEntry {
  return { kind: "block", file, block: b };
}

describe("block menu ordering and filtering", () => {
  it("puts the document language first, then sorts by name", () => {
    const entries: BlockEntry[] = [
      entry(block({ id: "1", name: "Zebra", language: "en" })),
      entry(block({ id: "2", name: "Alpha", language: "de" })),
      entry(block({ id: "3", name: "Beta", language: "en-GB" })),
      entry(block({ id: "4", name: "Carbon", language: "fr" })),
    ];
    expect(classifyBlocks(entries, "typst", "en").visible.map((v) => v.block.name)).toEqual([
      "Beta",
      "Zebra",
      "Alpha",
      "Carbon",
    ]);
    expect(classifyBlocks(entries, "typst", "de").visible.map((v) => v.block.name)).toEqual([
      "Alpha",
      "Beta",
      "Carbon",
      "Zebra",
    ]);
    expect(classifyBlocks(entries, "typst", "en+de").visible.map((v) => v.block.name)).toEqual([
      "Alpha",
      "Beta",
      "Zebra",
      "Carbon",
    ]);
  });

  it("hides markup blocks of the other engine and counts them", () => {
    const entries: BlockEntry[] = [
      entry(block({ id: "1", name: "Plain" })),
      entry(block({ id: "2", name: "Typst only", syntax: "typst" })),
      entry(block({ id: "3", name: "Tex one", syntax: "latex" })),
      entry(block({ id: "4", name: "Tex two", syntax: "latex" })),
      entry(block({ id: "5", name: "Tex three", syntax: "latex" })),
    ];
    const typst = classifyBlocks(entries, "typst", "en");
    expect(typst.visible.map((v) => v.block.name)).toEqual(["Plain", "Typst only"]);
    expect(typst.hidden).toBe(3);
    expect(typst.hiddenEngine).toBe("latex");
    expect(hiddenEngineLabel(typst.hiddenEngine!)).toBe("LaTeX");
    const latex = classifyBlocks(entries, "latex", "en");
    expect(latex.visible.map((v) => v.block.name)).toEqual(["Plain", "Tex one", "Tex three", "Tex two"]);
    expect(latex.hidden).toBe(1);
    expect(latex.hiddenEngine).toBe("typst");
  });

  it("keeps damaged and newer files as their own rows", () => {
    const entries: BlockEntry[] = [
      entry(block({ id: "1", name: "Good" })),
      { kind: "damaged", file: "cover-letter-opening.toml", reason: "bad toml" },
      { kind: "newer", file: "reply.toml", schema: 2, name: "Reply to reviewers" },
      { kind: "newer", file: "no-name.toml", schema: 2, name: null },
    ];
    const list = classifyBlocks(entries, "typst", "en");
    expect(list.visible.map((v) => v.block.name)).toEqual(["Good"]);
    expect(list.damaged.map(badFileTitle)).toEqual(["cover-letter-opening"]);
    expect(list.newer.map(badFileTitle)).toEqual(["Reply to reviewers", "no-name"]);
    expect(list.total).toBe(4);
  });

  it("searches name and text, every word must match", () => {
    const list = classifyBlocks(
      [
        entry(block({ id: "1", name: "Author bio", text: "Lena Hoffmann is a master’s student." })),
        entry(block({ id: "2", name: "Declaration", text: "I hereby declare that this thesis is my own work." })),
        entry(block({ id: "3", name: "Certificate", text: "This is to certify that Name served as Designation." })),
      ],
      "typst",
      "en",
    ).visible;
    expect(filterBlocks(list, "").length).toBe(3);
    expect(filterBlocks(list, "master").map((v) => v.block.name)).toEqual(["Author bio"]);
    expect(filterBlocks(list, "thesis own").map((v) => v.block.name)).toEqual(["Declaration"]);
    expect(filterBlocks(list, "ethics")).toEqual([]);
  });

  it("opens 200 blocks (sort + filter) in well under 100 ms", () => {
    const entries: BlockEntry[] = Array.from({ length: 200 }, (_, i) =>
      entry(block({ id: `${i}`, name: `Block ${String(i).padStart(3, "0")}`, language: i % 3 ? "en" : "de", text: `Text number ${i}` })),
    );
    const t0 = performance.now();
    const list = classifyBlocks(entries, "typst", "en");
    const shown = filterBlocks(list.visible, "block 1");
    const elapsed = performance.now() - t0;
    expect(list.visible.length).toBe(200);
    expect(shown.length).toBeGreaterThan(0);
    expect(elapsed).toBeLessThan(100);
  });
});

describe("first-line preview", () => {
  it("joins the first paragraph onto one line and labels syntax", () => {
    expect(summaryLine("First line.\nSecond line.\n\nSecond paragraph.")).toBe("First line. Second line.");
    expect(summaryLine("\n\n  Hello   world  ")).toBe("Hello world");
    expect(syntaxLabel("plain")).toBe("Text");
    expect(syntaxLabel("typst")).toBe("Typst");
    expect(syntaxLabel("latex")).toBe("LaTeX");
    expect(documentLanguage("en+de")).toBe("en");
    expect(documentLanguage("de")).toBe("de");
  });

  it("splits the first line at the block's fields", () => {
    const cert = block({
      id: "c",
      name: "Certificate",
      text: "This is to certify that ⟦Name⟧ served as ⟦Designation⟧ at our school.",
      fields: [{ name: "Name" }, { name: "Designation", default: "Assistant Teacher" }],
    });
    expect(lineSegments(cert)).toEqual([
      { kind: "text", text: "This is to certify that " },
      { kind: "field", name: "Name" },
      { kind: "text", text: " served as " },
      { kind: "field", name: "Designation" },
      { kind: "text", text: " at our school." },
    ]);
  });

  it("shows an escaped field name as its plain name and leaves other markers as text", () => {
    const latex = block({
      id: "l",
      name: "Staff",
      text: String.raw`Staff ⟦employee\_id⟧ of ⟦Other⟧.`,
      fields: [{ name: "employee_id" }],
    });
    expect(lineSegments(latex)).toEqual([
      { kind: "text", text: "Staff " },
      { kind: "field", name: "employee_id" },
      { kind: "text", text: " of ⟦Other⟧." },
    ]);
  });

  it("summarizes import outcomes", () => {
    const outcomes: BlockImportItem[] = [
      { source: "a", outcome: { kind: "imported", file: "a.toml", block: block({ id: "9", name: "A" }) } },
      { source: "b", outcome: { kind: "damaged", reason: "x" } },
      { source: "c", outcome: { kind: "duplicate", existing_file: "c.toml", existing_name: "C" } },
    ];
    expect(summarizeImport(outcomes)).toEqual({ imported: 1, duplicate: true, newer: false, failed: true });
  });
});
