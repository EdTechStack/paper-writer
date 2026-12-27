/** Pure model for the 00D templates gallery (unit-tested). */
import type { ProjectKind, TemplateInfo } from "~/ipc/client";
import { ENGINE_LABEL } from "~/lib/format";
import { KIND_SENTENCE } from "~/features/projects/format";
import { computer } from "~/lib/platform";

export type TemplateFilter = "all" | "theses" | "papers";
export type TemplateEngineFilter = "any" | "typst" | "latex";

const THESIS_KINDS: readonly ProjectKind[] = ["masters-thesis", "bachelors-thesis", "phd-dissertation", "expose"];

export function matchesFilter(t: TemplateInfo, f: TemplateFilter): boolean {
  if (f === "all") return true;
  // Multi-purpose templates (Plain Report) belong to both tabs.
  const thesis = t.kinds.some((k) => THESIS_KINDS.includes(k));
  const paper = t.kinds.some((k) => !THESIS_KINDS.includes(k));
  return f === "theses" ? thesis : paper;
}

/** Engine filter section in the 00D menu (Any engine / Typst / LaTeX). */
export function matchesEngine(t: TemplateInfo, engine: TemplateEngineFilter): boolean {
  return engine === "any" || t.engine === engine;
}

/**
 * The LaTeX Thesis is one gallery card ("Bachelor, master or exposé"), though
 * the backend offers a variant per kind; the New Project sheet still selects
 * the variant by kind.
 */
export function galleryCards(list: readonly TemplateInfo[]): TemplateInfo[] {
  const seen = new Set<string>();
  return list.flatMap((t) => {
    if (t.engine !== "latex" || t.id !== "latex-thesis") return [t];
    if (seen.has(t.id)) return [];
    seen.add(t.id);
    // The card stands for all thesis variants: show the family name.
    return [{ ...t, name: t.short_name }];
  });
}

/** Gallery order (Paper 00D): university templates, then LaTeX entries, then built-ins. */
export function galleryOrder(list: readonly TemplateInfo[]): TemplateInfo[] {
  const rank = (t: TemplateInfo) => (t.universities.length > 0 ? 0 : t.engine === "latex" || t.coming_soon ? 1 : 2);
  return list
    .map((t, i) => ({ t, i }))
    .sort((a, b) => rank(a.t) - rank(b.t) || a.i - b.i)
    .map((x) => x.t);
}

/** Card meta copy: descriptive for the LaTeX gallery (00D-tex), kind-based for Typst. */
export function templateMeta(t: TemplateInfo): string {
  if (t.id === "typst-blank") return "Typst · One page, start from scratch";
  if (t.engine === "latex") {
    if (t.badge === "Imported") return `Thesis · from your ${computer}`;
    if (t.id === "latex-thesis") return "Bachelor, master or exposé";
    if (t.id === "latex-blank") return "Article · start from scratch";
    if (t.id === "acl-paper" || t.id === "ieee-conference") return "Conference paper · two columns";
  }
  const engine = ENGINE_LABEL[t.engine];
  if (t.kinds.length !== 1) return `${engine} · Report`;
  const kind = t.kinds[0]!;
  if (kind === "paper" && t.engine === "latex") return `${engine} · Conference paper`;
  return `${engine} · ${KIND_SENTENCE[kind]}`;
}

/** "5 templates · 2 from your university" · "LaTeX · 4 of 7 templates" (toolbar subtitle). */
export function gallerySubtitle(
  list: readonly TemplateInfo[],
  university: string | null | undefined,
  engine: TemplateEngineFilter = "any",
  shown?: number,
): string {
  const n = list.length;
  if (engine !== "any") {
    const amount = shown ?? list.filter((t) => t.engine === engine).length;
    return `${ENGINE_LABEL[engine]} · ${amount} of ${n} ${n === 1 ? "template" : "templates"}`;
  }
  const u = university?.toLowerCase();
  const ours = u ? list.filter((t) => t.universities.some((x) => x.toLowerCase() === u)).length : 0;
  const base = `${n} ${n === 1 ? "template" : "templates"}`;
  return ours > 0 ? `${base} · ${ours} from your university` : base;
}

/** "by Florian Bohlken · MIT" from the manifest credit "Florian Bohlken · MIT · github.com/…". */
export function shortCredit(credit: string | null): string | null {
  if (!credit) return null;
  const parts = credit.split(" · ").filter((p) => !/^(https?:\/\/|github\.com|www\.)/.test(p));
  return `by ${parts.slice(0, 2).join(" · ")}`;
}
