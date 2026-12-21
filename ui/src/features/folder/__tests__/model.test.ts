import {
  dropDir,
  figureSnippet,
  fileUrl,
  isImportable,
  loadExpanded,
  resetExpansionMemory,
  saveExpanded,
  sortNodes,
  stemRange,
  targetDir,
  tildify,
  treeKey,
  untitledName,
  validateName,
  viewerKind,
  visibleRows,
} from "../model";
import { demoTree } from "./fixtures";

const paths = (rows: { node: { path: string } }[]) => rows.map((r) => r.node.path);

describe("folder model", () => {
  it("sorts folders first, then files, case-insensitively, recursively", () => {
    const sorted = sortNodes(demoTree());
    expect(sorted.map((n) => n.name)).toEqual([
      "chapters",
      "figures",
      "notes",
      "dictionary.txt",
      "main.typ",
      "refs.bib",
      "template.typ",
      "thesis.toml",
    ]);
    expect(sorted[0]!.children.map((n) => n.name)).toEqual(["01-introduction.typ", "02-background.typ", "03-retrieval.typ"]);
  });

  it("lists only the children of expanded folders", () => {
    const tree = sortNodes(demoTree());
    const rows = visibleRows(tree, new Set(["chapters", "notes"]));
    expect(paths(rows).slice(0, 6)).toEqual([
      "chapters",
      "chapters/01-introduction.typ",
      "chapters/02-background.typ",
      "chapters/03-retrieval.typ",
      "figures",
      "notes",
    ]);
    expect(rows.find((r) => r.node.path === "notes/drafts")).toMatchObject({ depth: 1, parent: "notes" });
    expect(paths(rows)).not.toContain("notes/drafts/idea.md");
  });

  it("moves through the tree like Finder", () => {
    const tree = sortNodes(demoTree());
    const exp = new Set(["chapters"]);
    const rows = visibleRows(tree, exp);
    expect(treeKey(rows, exp, null, "ArrowDown")).toEqual({ select: "chapters" });
    expect(treeKey(rows, exp, "chapters", "ArrowDown")).toEqual({ select: "chapters/01-introduction.typ" });
    expect(treeKey(rows, exp, "chapters", "ArrowUp")).toEqual({ select: "chapters" });
    expect(treeKey(rows, exp, "chapters", "ArrowRight")).toEqual({ select: "chapters/01-introduction.typ" });
    expect(treeKey(rows, exp, "chapters", "ArrowLeft")).toEqual({ collapse: "chapters" });
    expect(treeKey(rows, exp, "chapters/02-background.typ", "ArrowLeft")).toEqual({ select: "chapters" });
    expect(treeKey(rows, exp, "figures", "ArrowRight")).toEqual({ expand: "figures" });
    expect(treeKey(rows, exp, "main.typ", "ArrowRight")).toEqual({});
    expect(treeKey(rows, exp, "main.typ", "End")).toEqual({ select: "thesis.toml" });
  });

  it("picks the folder for new items and drops", () => {
    const tree = sortNodes(demoTree());
    expect(targetDir(tree, "chapters/02-background.typ")).toBe("chapters");
    expect(targetDir(tree, "notes")).toBe("notes");
    expect(targetDir(tree, "refs.bib")).toBe("");
    expect(targetDir(tree, null)).toBe("");
    expect(dropDir(tree, null)).toBe("figures");
    expect(dropDir(tree, "refs.bib")).toBe("figures");
    expect(dropDir(tree, "notes/drafts")).toBe("notes/drafts");
    expect(dropDir(tree, "figures/arch.png")).toBe("figures");
  });

  it("names, validation and rename selection", () => {
    const tree = sortNodes(demoTree());
    expect(untitledName(tree, false)).toBe("untitled.typ");
    expect(untitledName([...tree, { ...tree[3]!, name: "untitled.typ" }], false)).toBe("untitled 2.typ");
    expect(untitledName(tree, true)).toBe("untitled folder");
    expect(validateName(" ")).toBe("Enter a name.");
    expect(validateName("a/b")).toMatch(/can't contain/);
    expect(validateName(".hidden")).toMatch(/hidden/);
    expect(validateName("appendix.typ")).toBeNull();
    expect(stemRange("refs.bib", false)).toEqual([0, 4]);
    expect(stemRange("my.folder", true)).toEqual([0, 9]);
  });

  it("formats paths, URLs and snippets", () => {
    expect(tildify("/tmp/lena/Thesis/rag", "/tmp/lena")).toBe("~/Thesis/rag");
    expect(tildify("/tmp/lena/Thesis/rag", "/tmp/lena/")).toBe("~/Thesis/rag");
    expect(tildify("/tmp/x", "/tmp/lena")).toBe("/tmp/x");
    expect(fileUrl("P1", "figures/my plot.png", false)).toBe("twfile://P1/figures/my%20plot.png");
    expect(fileUrl("P1", "figures/a.png", true)).toBe("http://twfile.localhost/P1/figures/a.png");
    expect(figureSnippet("figures/a.png")).toBe('#figure(image("/figures/a.png"), caption: [])');
    expect(isImportable("/tmp/x/Plot.PNG")).toBe(true);
    expect(isImportable("/tmp/x/notes.docx")).toBe(false);
    expect(viewerKind("figures/a.svg")).toBe("image");
    expect(viewerKind("papers/x.pdf")).toBe("pdf");
    expect(viewerKind("data.xlsx")).toBe("other");
  });

  it("persists expansion per project, defaulting to chapters/", () => {
    resetExpansionMemory();
    localStorage.clear();
    expect([...loadExpanded("p9")]).toEqual(["chapters"]);
    saveExpanded("p9", new Set(["figures"]));
    expect([...loadExpanded("p9")]).toEqual(["figures"]);
    resetExpansionMemory();
    expect([...loadExpanded("p9")]).toEqual(["figures"]);
    expect([...loadExpanded("p10")]).toEqual(["chapters"]);
  });
});
