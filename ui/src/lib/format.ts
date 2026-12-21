import type { EngineKind, ProjectCounts, ProjectKind } from "~/ipc/client";

/** Display names for project kinds (00B pills, 00E rows, sidebar header). */
export const KIND_LABEL: Record<ProjectKind, string> = {
  "masters-thesis": "Master’s Thesis",
  "bachelors-thesis": "Bachelor’s Thesis",
  "phd-dissertation": "PhD Dissertation",
  paper: "Paper",
  "seminar-report": "Seminar Paper / Report",
  expose: "Exposé",
};

export const ENGINE_LABEL: Record<EngineKind, string> = { typst: "Typst", latex: "LaTeX" };

/** "3 theses · 4 papers & reports" (00B toolbar subtitle). */
export function projectsSubtitle(c: ProjectCounts | null | undefined): string {
  if (!c) return "";
  const theses = `${c.theses} ${c.theses === 1 ? "thesis" : "theses"}`;
  const papers = `${c.papers_reports} ${c.papers_reports === 1 ? "paper or report" : "papers & reports"}`;
  return `${theses} · ${papers}`;
}

/** Thousands separator as in the design ("1,412"). */
export function formatCount(n: number | null | undefined): string {
  return n == null ? "" : n.toLocaleString("en-US");
}
