import type { OutlineDto, ProjectFile } from "~/ipc/client";
import { quickOpenItems, rankQuickOpen, scoreItem } from "../quickOpenModel";

const FILES: ProjectFile[] = [
  { path: "main.typ", kind: "typ", chapter: false },
  { path: "chapters/01-introduction.typ", kind: "typ", chapter: true },
  { path: "chapters/03-retrieval.typ", kind: "typ", chapter: true },
  { path: "refs.bib", kind: "bib", chapter: false },
  { path: "template.typ", kind: "typ", chapter: false },
  { path: "figures/retrieval-pipeline.png", kind: "image", chapter: false },
];
const OUTLINE = {
  total_words: 0,
  chapters: [
    { file: "chapters/01-introduction.typ", title: "Introduction", number: 1, missing: false },
    { file: "chapters/03-retrieval.typ", title: "Retrieval Strategies", number: 3, missing: false },
    { file: "chapters/07-gone.typ", title: "Gone", number: 7, missing: true },
  ],
} as unknown as OutlineDto;

describe("⌘P Open Quickly", () => {
  const items = quickOpenItems(FILES, OUTLINE);
  it("lists chapters (by title) first, then every other file once", () => {
    expect(items.map((i) => i.title)).toEqual(["Introduction", "Retrieval Strategies", "main.typ", "refs.bib", "template.typ", "retrieval-pipeline.png"]);
    expect(items[1]).toMatchObject({ chapter: 3, dir: "chapters/", path: "chapters/03-retrieval.typ" });
  });
  it("empty query: Chapters then Files in listing order", () => {
    const g = rankQuickOpen(items, "");
    expect(g.map((x) => x.label)).toEqual(["Chapters", "Files"]);
    expect(g[1]!.items.map((i) => i.title)).toEqual(["main.typ", "refs.bib", "template.typ", "retrieval-pipeline.png"]);
  });
  it("fuzzy: chapters keep their group above files; title matches are highlighted", () => {
    const g = rankQuickOpen(items, "retr");
    expect(g.map((x) => x.label)).toEqual(["Chapters", "Files"]);
    expect(g[0]!.items.map((i) => i.title)).toEqual(["Retrieval Strategies"]);
    expect(g[0]!.items[0]!.matches).toEqual([0, 1, 2, 3]);
    expect(g[1]!.items.map((i) => i.title)).toEqual(["retrieval-pipeline.png"]);
    // Every token must match.
    expect(rankQuickOpen(items, "ref bib").flatMap((x) => x.items.map((i) => i.path))).toEqual(["refs.bib"]);
    expect(rankQuickOpen(items, "zzz")).toEqual([]);
  });
  it("falls back to the path when the title doesn't match (03 → chapter 3's file name)", () => {
    expect(scoreItem(items[1]!, "03")).not.toBeNull();
    expect(scoreItem(items[0]!, "03")).toBeNull();
  });
});
