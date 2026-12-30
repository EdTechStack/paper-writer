import { LATEX_TEMPLATES, TEMPLATES, TYPST_BLANK } from "~/features/projects/__tests__/fixtures";
import {
  galleryCards,
  galleryOrder,
  gallerySubtitle,
  matchesEngine,
  matchesFilter,
  shortCredit,
  templateMeta,
} from "../model";

describe("templates gallery model", () => {
  it("orders university templates, then LaTeX, then built-ins (Paper 00D)", () => {
    expect(galleryOrder(TEMPLATES).map((t) => t.name)).toEqual([
      "Uni Münster: Master's Thesis",
      "Uni Münster: Bachelor's Thesis",
      "Uni Münster: Exposé",
      "ACL Paper",
      "Plain Report",
    ]);
  });
  it("orders Blank Typst after Plain Report and labels its card", () => {
    const list = [...TEMPLATES, TYPST_BLANK];
    expect(galleryOrder(list).map((t) => t.name)).toEqual([
      "Uni Münster: Master's Thesis",
      "Uni Münster: Bachelor's Thesis",
      "Uni Münster: Exposé",
      "ACL Paper",
      "Plain Report",
      "Blank Typst",
    ]);
    expect(templateMeta(TYPST_BLANK)).toBe("Typst · One page, start from scratch");
    expect(TYPST_BLANK.badge).toBe("Built-in");
    expect(list.filter((t) => matchesFilter(t, "papers")).map((t) => t.id)).toContain("typst-blank");
    expect(list.filter((t) => matchesFilter(t, "theses")).map((t) => t.id)).toContain("typst-blank");
  });
  it("filters All | Theses | Papers", () => {
    expect(TEMPLATES.filter((t) => matchesFilter(t, "theses")).map((t) => t.variant ?? t.id)).toEqual([
      "master",
      "bachelor",
      "expose",
      "plain-report",
    ]);
    expect(TEMPLATES.filter((t) => matchesFilter(t, "papers")).map((t) => t.id)).toEqual(["plain-report", "acl-paper"]);
  });
  it("formats meta, subtitle and credit", () => {
    expect(templateMeta(TEMPLATES[0]!)).toBe("Typst · Master’s thesis");
    expect(templateMeta(TEMPLATES[3]!)).toBe("Typst · Report");
    expect(templateMeta(TEMPLATES[4]!)).toBe("Conference paper · two columns");
    expect(templateMeta(LATEX_TEMPLATES[0]!)).toBe("Bachelor, master or exposé");
    expect(templateMeta(LATEX_TEMPLATES[3]!)).toBe("Article · start from scratch");
    expect(templateMeta({ ...LATEX_TEMPLATES[0]!, id: "uni-stuttgart-thesis", badge: "Imported" })).toBe(
      "Thesis · from your Mac",
    );
    expect(gallerySubtitle(TEMPLATES, "University of Münster")).toBe("5 templates · 3 from your university");
    expect(gallerySubtitle(TEMPLATES, null)).toBe("5 templates");
    expect(gallerySubtitle([...TEMPLATES, ...LATEX_TEMPLATES], null, "latex", 4)).toBe("LaTeX · 4 of 9 templates");
    expect(shortCredit("Florian Bohlken · MIT · github.com/Flibbo/uni-ms-tt")).toBe("by Florian Bohlken · MIT");
  });
  it("shows one LaTeX Thesis card though the backend has a variant per kind", () => {
    const variants = [
      LATEX_TEMPLATES[0]!,
      { ...LATEX_TEMPLATES[0]!, variant: "bachelor", kinds: ["bachelors-thesis" as const] },
      { ...LATEX_TEMPLATES[0]!, variant: "expose", kinds: ["expose" as const] },
      LATEX_TEMPLATES[1]!,
    ];
    expect(galleryCards(variants).map((t) => `${t.id}:${t.variant ?? ""}`)).toEqual([
      "latex-thesis:",
      "acl-paper:",
    ]);
  });
  it("filters by engine", () => {
    const all = [...TEMPLATES, ...LATEX_TEMPLATES];
    expect(all.filter((t) => matchesEngine(t, "latex")).map((t) => t.id)).toEqual([
      "acl-paper",
      "latex-thesis",
      "acl-paper",
      "ieee-conference",
      "latex-blank",
    ]);
    expect(all.filter((t) => matchesEngine(t, "typst")).every((t) => t.engine === "typst")).toBe(true);
    expect(all.filter((t) => matchesEngine(t, "any"))).toHaveLength(all.length);
  });
});
