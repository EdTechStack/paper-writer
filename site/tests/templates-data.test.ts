import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { templateNames } from "~/data/templates";

const repo = (p: string) => new URL(`../../${p}`, import.meta.url);
const read = (p: string) => readFileSync(repo(p), "utf8");

/** Typst 0.15 built-in bibliography styles used by the strip (mla alias + vancouver). */
const TYPST_BUILTIN_CSL = ["mla", "vancouver"];

describe("templates strip data", () => {
  it("keeps the designed order and verified names", () => {
    expect(templateNames.map((t) => t.name)).toEqual([
      "typst",
      "ACL",
      "APA 7th",
      "Chicago",
      "Universität Münster",
      "IEEE",
      "MLA",
      "Vancouver",
      "LaTeX",
    ]);
    expect(new Set(templateNames.map((t) => t.name)).size).toBe(templateNames.length);
  });

  it("every source exists in the app", () => {
    const citations = read("ui/src/features/settings/panes/Citations.tsx");
    const styleBlock = citations.slice(citations.indexOf("export const STYLES"), citations.indexOf("] as const;", citations.indexOf("export const STYLES")));
    const styleValues = [...styleBlock.matchAll(/value:\s*"([^"]+)"/g)].map((m) => m[1]);
    const frontmatter = read("crates/app/src/services/frontmatter.rs");
    const labels = [...frontmatter.matchAll(/^\s*"([a-z0-9-]+)"\s*=>\s*"/gm)].map((m) => m[1]);

    for (const t of templateNames) {
      const [kind, id] = t.source.split(":");
      if (kind === "template") {
        const rootTpl = repo(`templates/${id}/template.toml`);
        const adapterTpl = repo(`templates/${id}/adapter/template.toml`);
        expect(existsSync(rootTpl) || existsSync(adapterTpl), `${t.name} → ${t.source}`).toBe(true);
      } else if (kind === "csl") {
        const known = styleValues.includes(id!) || labels.includes(id!) || TYPST_BUILTIN_CSL.includes(id!);
        expect(known, `${t.name} → ${t.source}`).toBe(true);
      } else if (kind === "engine") {
        expect(["typst", "latex"], `${t.name} → ${t.source}`).toContain(id);
      } else {
        throw new Error(`Unknown source kind for ${t.name}: ${t.source}`);
      }
    }
  });

  it("carries the designed face values from templates.jsx", () => {
    const byName = Object.fromEntries(templateNames.map((t) => [t.name, t]));
    expect(byName["Chicago"]).toMatchObject({ font: "serif-italic", size: 36, weight: 400, letterSpacing: "-0.01em", lineHeight: 44 });
    expect(byName["ACL"]).toMatchObject({ font: "serif", size: 36, weight: 700, letterSpacing: "0.04em", lineHeight: 44 });
    expect(byName["IEEE"]).toMatchObject({ font: "sans", size: 28, weight: 860, letterSpacing: "0.06em", lineHeight: 34 });
    expect(byName["MLA"]).toMatchObject({ font: "sans", size: 26, weight: 900, letterSpacing: "0.04em", lineHeight: 32 });
    expect(byName["Vancouver"]).toMatchObject({ font: "sans", size: 29, weight: 300, letterSpacing: "-0.02em", lineHeight: 36 });
    expect(byName["LaTeX"]).toMatchObject({ font: "serif", size: 32, weight: 400, lineHeight: 40 });
  });
});
