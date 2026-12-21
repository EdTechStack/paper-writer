/**
 * Folder pane model (Issue 2b §B4, Paper 03F): pure helpers for the project
 * tree (visible rows, keyboard moves, expansion persistence, paths) and the
 * file viewer (`twfile://` URLs, figure snippets).
 */
import type { FileNode } from "~/ipc/client";

// ── Tree ─────────────────────────────────────────────────────────────────────

/** Folders first, then files, by name (case-insensitive), like `files_tree`. */
export function sortNodes(nodes: readonly FileNode[]): FileNode[] {
  return [...nodes]
    .sort((a, b) => {
      if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
      const x = a.name.toLowerCase();
      const y = b.name.toLowerCase();
      return x < y ? -1 : x > y ? 1 : a.name < b.name ? -1 : a.name > b.name ? 1 : 0;
    })
    .map((n) => (n.is_dir ? { ...n, children: sortNodes(n.children) } : n));
}

export type VisibleRow = { node: FileNode; depth: number; parent: string | null };

/** Rows in display order: children of expanded folders only. */
export function visibleRows(nodes: readonly FileNode[], expanded: ReadonlySet<string>): VisibleRow[] {
  const out: VisibleRow[] = [];
  const walk = (list: readonly FileNode[], depth: number, parent: string | null) => {
    for (const node of list) {
      out.push({ node, depth, parent });
      if (node.is_dir && expanded.has(node.path)) walk(node.children, depth + 1, node.path);
    }
  };
  walk(nodes, 0, null);
  return out;
}

export function findNode(nodes: readonly FileNode[], path: string): FileNode | null {
  for (const n of nodes) {
    if (n.path === path) return n;
    if (n.is_dir && path.startsWith(`${n.path}/`)) {
      const hit = findNode(n.children, path);
      if (hit) return hit;
    }
  }
  return null;
}

/** `chapters/03.typ` → `chapters`; root entries → `""`. */
export function parentOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export function joinPath(dir: string, name: string): string {
  return dir ? `${dir}/${name}` : name;
}

/** Every ancestor folder of `path` (outermost first). */
export function ancestors(path: string): string[] {
  const parts = path.split("/");
  const out: string[] = [];
  for (let i = 1; i < parts.length; i++) out.push(parts.slice(0, i).join("/"));
  return out;
}

export type TreeKey = "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End";

export type TreeMove = { select?: string; expand?: string; collapse?: string };

/**
 * Finder/Xcode tree keys: ↑↓ move, → expands a collapsed folder (or steps into
 * an expanded one), ← collapses an expanded folder (or goes to the parent).
 */
export function treeKey(rows: readonly VisibleRow[], expanded: ReadonlySet<string>, selected: string | null, key: TreeKey): TreeMove {
  if (!rows.length) return {};
  const i = selected ? rows.findIndex((r) => r.node.path === selected) : -1;
  const at = (j: number) => rows[Math.max(0, Math.min(rows.length - 1, j))]!.node.path;
  if (key === "Home") return { select: at(0) };
  if (key === "End") return { select: at(rows.length - 1) };
  if (i < 0) return { select: key === "ArrowUp" ? at(rows.length - 1) : at(0) };
  const row = rows[i]!;
  switch (key) {
    case "ArrowDown":
      return { select: at(i + 1) };
    case "ArrowUp":
      return { select: at(i - 1) };
    case "ArrowRight":
      if (!row.node.is_dir) return {};
      if (!expanded.has(row.node.path)) return { expand: row.node.path };
      return row.node.children.length ? { select: row.node.children[0]!.path } : {};
    case "ArrowLeft":
      if (row.node.is_dir && expanded.has(row.node.path)) return { collapse: row.node.path };
      return row.parent ? { select: row.parent } : {};
  }
}

/** Folder a "New file"/"New folder"/drop on `path` goes into (a folder itself, or a file's parent). */
export function targetDir(nodes: readonly FileNode[], path: string | null): string {
  if (!path) return "";
  const n = findNode(nodes, path);
  return n?.is_dir ? n.path : parentOf(path);
}

/** Every folder path in the tree. */
export function folderPaths(nodes: readonly FileNode[]): Set<string> {
  const out = new Set<string>();
  const walk = (list: readonly FileNode[]) => {
    for (const n of list) {
      if (!n.is_dir) continue;
      out.add(n.path);
      walk(n.children);
    }
  };
  walk(nodes);
  return out;
}

// ── Expansion (per project, persisted) ──────────────────────────────────────

/** 03F: `chapters/` open, everything else collapsed. */
export const DEFAULT_EXPANDED: readonly string[] = ["chapters"];

const storageKey = (projectId: string) => `tw:folder-expanded:${projectId}`;
const memory = new Map<string, string[]>();

export function loadExpanded(projectId: string): Set<string> {
  const mem = memory.get(projectId);
  if (mem) return new Set(mem);
  try {
    const raw = globalThis.localStorage?.getItem(storageKey(projectId));
    const parsed: unknown = raw ? JSON.parse(raw) : null;
    if (Array.isArray(parsed) && parsed.every((x) => typeof x === "string")) return new Set(parsed as string[]);
  } catch {
    // Corrupt or unavailable storage: fall back to the default.
  }
  return new Set(DEFAULT_EXPANDED);
}

export function saveExpanded(projectId: string, expanded: ReadonlySet<string>) {
  const list = [...expanded].sort();
  memory.set(projectId, list);
  try {
    globalThis.localStorage?.setItem(storageKey(projectId), JSON.stringify(list));
  } catch {
    // Storage full/unavailable: the in-memory copy still survives pane switches.
  }
}

/** Test hook. */
export function resetExpansionMemory() {
  memory.clear();
}

// ── Names ────────────────────────────────────────────────────────────────────

/** Inline rename/new-item validation; `null` = fine. */
export function validateName(name: string): string | null {
  const n = name.trim();
  if (!n) return "Enter a name.";
  if (n.includes("/") || n.includes("\\")) return "Names can't contain “/”.";
  if (n === "." || n === "..") return "Choose another name.";
  if (n.startsWith(".")) return "Names starting with “.” are hidden.";
  return null;
}

/** First free `untitled.typ`, `untitled 2.typ`, … / `untitled folder`, `untitled folder 2`, … in `dir`. */
export function untitledName(siblings: readonly FileNode[], isDir: boolean): string {
  const taken = new Set(siblings.map((s) => s.name.toLowerCase()));
  const make = (n: number) => (isDir ? (n === 1 ? "untitled folder" : `untitled folder ${n}`) : n === 1 ? "untitled.typ" : `untitled ${n}.typ`);
  let n = 1;
  while (taken.has(make(n).toLowerCase())) n++;
  return make(n);
}

/** Select the stem of `name` (Finder rename: the extension stays unselected). */
export function stemRange(name: string, isDir: boolean): [number, number] {
  const dot = isDir ? -1 : name.lastIndexOf(".");
  return [0, dot > 0 ? dot : name.length];
}

/** `/tmp/lena/Thesis/x` → `~/Thesis/x`. */
export function tildify(path: string, home: string | null | undefined): string {
  if (!home) return path;
  const h = home.replace(/\/+$/, "");
  return path === h ? "~" : path.startsWith(`${h}/`) ? `~${path.slice(h.length)}` : path;
}

// ── Drops from Finder ────────────────────────────────────────────────────────

export const IMPORT_EXTENSIONS: readonly string[] = ["png", "jpg", "jpeg", "gif", "svg", "pdf", "webp"];

export function extensionOf(path: string): string {
  const name = baseName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

export function isImportable(path: string): boolean {
  return IMPORT_EXTENSIONS.includes(extensionOf(path));
}

/** Where a drop lands: the folder row under the pointer, a file row's folder, or `figures/`. */
export function dropDir(nodes: readonly FileNode[], hoveredPath: string | null): string {
  if (!hoveredPath) return "figures";
  return targetDir(nodes, hoveredPath) || "figures";
}

// ── Viewer ───────────────────────────────────────────────────────────────────

export type ViewerKind = "image" | "pdf" | "other";

const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "gif", "svg", "webp", "bmp", "tif", "tiff", "heic"];

export function viewerKind(path: string): ViewerKind {
  const ext = extensionOf(path);
  if (ext === "pdf") return "pdf";
  return IMAGE_EXTENSIONS.includes(ext) ? "image" : "other";
}

/** Typst can place PNG/JPEG/GIF/SVG/WebP/PDF as figures. */
export function canInsertAsFigure(path: string): boolean {
  return IMPORT_EXTENSIONS.includes(extensionOf(path));
}

/** `twfile://<project>/<path>` (WebView2: `http://twfile.localhost/<project>/<path>`). */
export function fileUrl(projectId: string, path: string, windows = isWindows()): string {
  const rel = path.split("/").map(encodeURIComponent).join("/");
  return windows ? `http://twfile.localhost/${projectId}/${rel}` : `twfile://${projectId}/${rel}`;
}

function isWindows(): boolean {
  return typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);
}

/** Same snippet as `doc_add_figure` (project-absolute path, so it works from any chapter). */
export function figureSnippet(path: string): string {
  return `#figure(image("/${path}"), caption: [])`;
}

/** "PNG image", "PDF document", "DOCX file". */
export function kindLabel(path: string): string {
  const ext = extensionOf(path);
  if (!ext) return "File";
  if (ext === "pdf") return "PDF document";
  if (IMAGE_EXTENSIONS.includes(ext)) return `${ext.toUpperCase()} image`;
  return `${ext.toUpperCase()} file`;
}
