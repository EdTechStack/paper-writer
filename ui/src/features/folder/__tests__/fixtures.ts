import type { FileNode, FileNodeKind } from "~/ipc/client";

const file = (path: string, kind: FileNodeKind, detail: string | null = null): FileNode => ({
  name: path.slice(path.lastIndexOf("/") + 1),
  path,
  is_dir: false,
  kind,
  detail,
  children: [],
});
const folder = (path: string, children: FileNode[]): FileNode => ({
  name: path.slice(path.lastIndexOf("/") + 1),
  path,
  is_dir: true,
  kind: "folder",
  detail: String(children.length),
  children,
});

/** The demo project as in 03F (deliberately unsorted: the UI sorts defensively). */
export function demoTree(): FileNode[] {
  return [
    file("main.typ", "typ"),
    folder("figures", [file("figures/arch.png", "image"), file("figures/results.pdf", "pdf")]),
    file("refs.bib", "bib", "17 references"),
    folder("chapters", [
      file("chapters/03-retrieval.typ", "typ", "Retrieval Strategies"),
      file("chapters/01-introduction.typ", "typ", "Introduction"),
      file("chapters/02-background.typ", "typ", "Background"),
    ]),
    file("template.typ", "typ", "Document Settings"),
    folder("notes", [folder("notes/drafts", [file("notes/drafts/idea.md", "text")])]),
    file("thesis.toml", "toml"),
    file("dictionary.txt", "text", "Spelling"),
  ];
}
