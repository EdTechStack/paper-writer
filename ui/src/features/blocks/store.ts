/**
 * Reusable blocks: what the UI knows besides Rust (Issue 12 §1, §3).
 *
 * All rules stay in Rust (`blocks_list`, `blocks_check`, `blocks_render`,
 * `blocks_text_markers`). This file holds the reactive list, the pure menu
 * ordering/filtering and the small IPC wrappers the block menu uses.
 */
import { createSignal } from "solid-js";
import {
  call,
  commands,
  type Block,
  type BlockCheck,
  type BlockEntry,
  type BlockImportItem,
  type BlockSyntax,
} from "~/ipc/client";

export type Engine = "typst" | "latex";

export type VisibleBlock = { file: string; block: Block };
export type BadFile = { file: string; name: string | null };

export type BlockList = {
  /** Blocks that can go into this project's documents, in menu order. */
  visible: VisibleBlock[];
  /** Blocks of the other engine, counted for the quiet footer line. */
  hidden: number;
  hiddenEngine: Engine | null;
  damaged: BadFile[];
  newer: BadFile[];
  total: number;
};

/** The short language tag used for matching and saving (`en+de` → `en`). */
export function documentLanguage(raw: string | null | undefined): string {
  const first = (raw ?? "").split("+")[0]?.trim();
  return first || "en";
}

export function syntaxLabel(syntax: BlockSyntax): "Text" | "Typst" | "LaTeX" {
  if (syntax === "typst") return "Typst";
  if (syntax === "latex") return "LaTeX";
  return "Text";
}

/** Language of the block matches the document's language (or one of two). */
function sameLanguage(blockLang: string, docLang: string): boolean {
  const lang = blockLang.trim().toLowerCase();
  const docs = docLang
    .split("+")
    .map((x) => x.trim().toLowerCase())
    .filter(Boolean);
  return docs.some((d) => lang === d || lang.startsWith(`${d}-`));
}

/** Plain blocks work in both engines; markup blocks only in their own. */
function fitsEngine(syntax: BlockSyntax, engine: Engine | null): boolean {
  return syntax === "plain" || engine === null || syntax === engine;
}

function blockOrder(docLang: string) {
  return (a: VisibleBlock, b: VisibleBlock): number => {
    const la = sameLanguage(a.block.language, docLang) ? 0 : 1;
    const lb = sameLanguage(b.block.language, docLang) ? 0 : 1;
    if (la !== lb) return la - lb;
    return a.block.name.localeCompare(b.block.name, undefined, { sensitivity: "base" });
  };
}

function fileStem(file: string): string {
  const name = file.slice(file.lastIndexOf("/") + 1);
  return name.endsWith(".toml") ? name.slice(0, -5) : name;
}

/**
 * Split `blocks_list` into what the menu shows: language first, then by name;
 * other-engine blocks counted; damaged and newer files kept as their own rows.
 */
export function classifyBlocks(entries: readonly BlockEntry[], engine: Engine | null, docLang: string): BlockList {
  const visible: VisibleBlock[] = [];
  const damaged: BadFile[] = [];
  const newer: BadFile[] = [];
  let hiddenTypst = 0;
  let hiddenLatex = 0;
  for (const entry of entries) {
    if (entry.kind === "damaged") {
      damaged.push({ file: entry.file, name: null });
    } else if (entry.kind === "newer") {
      newer.push({ file: entry.file, name: entry.name });
    } else if (fitsEngine(entry.block.syntax, engine)) {
      visible.push({ file: entry.file, block: entry.block });
    } else if (entry.block.syntax === "typst") {
      hiddenTypst += 1;
    } else {
      hiddenLatex += 1;
    }
  }
  visible.sort(blockOrder(docLang));
  const hidden = hiddenTypst + hiddenLatex;
  return {
    visible,
    hidden,
    hiddenEngine: hidden === 0 ? null : hiddenTypst >= hiddenLatex && hiddenTypst > 0 ? "typst" : "latex",
    damaged,
    newer,
    total: entries.length,
  };
}

/** Search by name and text: every word must appear (case-insensitive). */
export function filterBlocks(list: readonly VisibleBlock[], query: string): VisibleBlock[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [...list];
  return list.filter(({ block }) => {
    const haystack = `${block.name}\n${block.text}`.toLowerCase();
    return words.every((w) => haystack.includes(w));
  });
}

/** First line the menu shows: the first paragraph, laid on one line. */
export function summaryLine(text: string): string {
  const para = text
    .replace(/\r\n?/g, "\n")
    .replace(/^\s*\n/, "")
    .split(/\n\s*\n/)[0] ?? "";
  return para.replace(/\s+/g, " ").trim();
}

export type LineSegment = { kind: "text"; text: string } | { kind: "field"; name: string };

/**
 * First line split at the block's fields (names come from Rust) so the menu
 * draws each field as an amber chip. Not a marker scanner: only the field
 * names reported by `blocks_list` are looked up.
 */
export function lineSegments(block: Block): LineSegment[] {
  const line = summaryLine(block.text);
  const names = (block.fields ?? []).map((f) => f.name.trim()).filter(Boolean);
  const out: LineSegment[] = [];
  let rest = line;
  while (rest) {
    let best = -1;
    let bestMarker = "";
    let bestName = "";
    for (const name of names) {
      const marker = `⟦${name}⟧`;
      const at = rest.indexOf(marker);
      if (at < 0) continue;
      if (best < 0 || at < best) {
        best = at;
        bestMarker = marker;
        bestName = name;
      }
    }
    if (best < 0) {
      out.push({ kind: "text", text: rest });
      break;
    }
    if (best > 0) out.push({ kind: "text", text: rest.slice(0, best) });
    out.push({ kind: "field", name: bestName });
    rest = rest.slice(best + bestMarker.length);
  }
  return out;
}

/** Name of a damaged or newer file as a plain row title. */
export function badFileTitle(entry: BadFile): string {
  return entry.name?.trim() || fileStem(entry.file);
}

export function hiddenEngineLabel(engine: Engine): string {
  return engine === "typst" ? "Typst" : "LaTeX";
}

// ── Reactive list (one per app; tests can reset) ─────────────────────────────

const [entries, setEntries] = createSignal<BlockEntry[]>([]);
export { entries as blockEntries };

/** Re-read `<data>/blocks/` (also when the menu opens, so copied files appear). */
export async function refreshBlocks(): Promise<BlockEntry[] | null> {
  const r = await call(commands.blocksList());
  if (!r.ok) return null;
  setEntries(r.data);
  return r.data;
}

export function setBlocksForTests(list: BlockEntry[]): void {
  setEntries(list);
}

// ── IPC wrappers ─────────────────────────────────────────────────────────────

export async function checkSelection(projectId: string, file: string, from: number, to: number): Promise<BlockCheck | null> {
  const r = await call(commands.blocksCheck({ project_id: projectId, file, from, to }));
  return r.ok ? r.data : null;
}

export async function duplicateBlock(block: Block): Promise<Block | null> {
  const r = await call(
    commands.blocksSave({
      draft: {
        name: block.name,
        syntax: block.syntax,
        language: block.language,
        text: block.text,
        fields: block.fields ?? [],
      },
      on_clash: "keep-both",
    }),
  );
  if (!r.ok || r.data.kind !== "saved") return null;
  await refreshBlocks();
  return r.data.block;
}

export async function deleteBlock(block: Block) {
  const r = await call(commands.blocksDelete(block.id));
  if (!r.ok) return null;
  await refreshBlocks();
  return r.data;
}

export async function undoDeleteBlock(token: string): Promise<Block | null> {
  const r = await call(commands.blocksUndoDelete(token));
  if (!r.ok) return null;
  await refreshBlocks();
  return r.data;
}

export async function revealBlock(file: string): Promise<boolean> {
  const r = await call(commands.blocksReveal(file));
  return r.ok;
}

export async function importBlockFiles(paths: string[]): Promise<BlockImportItem[] | null> {
  const r = await call(commands.blocksImport(paths));
  if (!r.ok) return null;
  await refreshBlocks();
  return r.data;
}

/** Toast wording for one import batch (the menu decides how to show it). */
export type ImportSummary = {
  imported: number;
  duplicate: boolean;
  newer: boolean;
  failed: boolean;
};

export function summarizeImport(items: readonly BlockImportItem[]): ImportSummary {
  const out: ImportSummary = { imported: 0, duplicate: false, newer: false, failed: false };
  for (const item of items) {
    if (item.outcome.kind === "imported") out.imported += 1;
    else if (item.outcome.kind === "duplicate") out.duplicate = true;
    else if (item.outcome.kind === "newer") out.newer = true;
    else out.failed = true;
  }
  return out;
}
