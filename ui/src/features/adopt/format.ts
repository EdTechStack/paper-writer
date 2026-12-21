/**
 * Pure formatting for the Set up LaTeX project sheet (00N-tex): compiler /
 * bibliography hints, labels and the "4 chapters · refs.bib with 86 references"
 * summary. No Solid/DOM so it is unit-tested directly.
 */
import type { AdoptDetection, BibTool, CompilerReason, LatexCompiler, ProjectKind } from "~/ipc/client";
import { KIND_LABEL } from "~/lib/format";

/** Every kind the sheet offers (owner answer: not only the thesis kinds). */
export const ALL_KINDS: readonly ProjectKind[] = [
  "masters-thesis",
  "bachelors-thesis",
  "phd-dissertation",
  "paper",
  "seminar-report",
  "expose",
];

export const COMPILER_LABEL: Record<LatexCompiler, string> = {
  pdflatex: "pdfLaTeX",
  xelatex: "XeLaTeX",
  lualatex: "LuaLaTeX",
};

export const COMPILERS: readonly LatexCompiler[] = ["pdflatex", "xelatex", "lualatex"];

export const BIB_LABEL: Record<BibTool, string> = {
  biber: "Biber",
  bibtex: "BibTeX",
  none: "None",
};

export const BIB_TOOLS: readonly BibTool[] = ["biber", "bibtex", "none"];

/** Compiler select hint, exactly as in the side frames. */
export function compilerHint(reason: CompilerReason): string {
  if (reason === "magic-comment") return "Detected from % !TEX program";
  if (reason === "fontspec") return "Detected from fontspec";
  return "Default for imported projects";
}

/** Bibliography select hint. */
export function bibHint(tool: BibTool): string {
  if (tool === "biber") return "Detected from biblatex";
  if (tool === "bibtex") return "Detected from \\bibliography";
  return "No bibliography found";
}

/** The green summary line under the build rows. */
export function adoptSummary(d: Pick<AdoptDetection, "chapters" | "bib_files" | "bib_entries">): string {
  const n = d.chapters.length;
  const chapters = `${n} ${n === 1 ? "chapter" : "chapters"}`;
  if (d.bib_entries <= 0) return `${chapters} · no references to add`;
  const file = d.bib_files[0] ?? "refs.bib";
  const refs = `${d.bib_entries} ${d.bib_entries === 1 ? "reference" : "references"}`;
  return `${chapters} · ${file} with ${refs} will be added to your Library`;
}

/** Main-file select options: only the default pick has a known chapter count. */
export function mainFileOptions(d: Pick<AdoptDetection, "main_candidates" | "main" | "chapters">) {
  return d.main_candidates.map((path) => ({
    value: path,
    label: path,
    trailing: path === d.main ? `${d.chapters.length} ${d.chapters.length === 1 ? "chapter" : "chapters"}` : undefined,
  }));
}

export function kindLabel(kind: ProjectKind): string {
  return KIND_LABEL[kind];
}
