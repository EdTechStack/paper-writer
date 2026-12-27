import { describe, expect, it } from "vitest";
import { cslError, buildGroups, changeWording, plainWords, shortStyleName, stylesForEngine } from "../model";
import { STYLES, style } from "./fixtures";

describe("citation style picker model", () => {
  it("offers only the styles the engine can print", () => {
    const typst = stylesForEngine(STYLES, "typst").map((s) => s.id);
    expect(typst).toEqual(["apa", "ieee", "chicago-author-date", "harvard-cite-them-right", "chicago-notes", "mla"]);
    const latex = stylesForEngine(STYLES, "latex").map((s) => s.id);
    expect(latex).toEqual(["apa", "ieee", "chicago-author-date", "chicago-notes", "mla", "authoryear", "numeric", "alphabetic"]);
    expect(latex).not.toContain("harvard-cite-them-right");
  });

  it("groups rows like 18A and 18B", () => {
    const typst = buildGroups({ engine: "typst", styles: STYLES, current: "apa", hintStyle: "ieee" });
    expect(typst.map((g) => [g.key, g.rows.map((r) => r.id)])).toEqual([
      ["names", ["apa", "harvard-cite-them-right", "chicago-author-date", "mla"]],
      ["numbers", ["ieee"]],
      ["footnotes", ["chicago-notes"]],
    ]);
    const latex = buildGroups({ engine: "latex", styles: STYLES, current: "authoryear" });
    expect(latex.map((g) => [g.key, g.rows.map((r) => r.id)])).toEqual([
      ["names", ["apa", "chicago-author-date", "mla", "authoryear"]],
      ["numbers", ["ieee", "numeric", "alphabetic"]],
      ["footnotes", ["chicago-notes"]],
    ]);
  });

  it("row examples and the page come from the generated JSON", () => {
    const groups = buildGroups({ engine: "typst", styles: STYLES, current: "apa" });
    const rows = groups.flatMap((g) => g.rows);
    expect(rows.find((r) => r.id === "apa")!.example.map((p) => p.text).join("")).toBe("(Khan, 2018, p. 4)");
    expect(rows.find((r) => r.id === "chicago-notes")!.example.map((p) => p.text).join("")).toBe("pattern1");
    expect(rows.find((r) => r.id === "chicago-notes")!.example.at(-1)!.sup).toBe(true);
    expect(rows.find((r) => r.id === "apa")!.page!.text.map((p) => p.text).join("")).toBe(
      "Text citations look like this (Khan, 2018, p. 4).",
    );
    expect(rows.find((r) => r.id === "apa")!.page!.references).toHaveLength(2);
    expect(rows.find((r) => r.id === "chicago-notes")!.page!.footnotes).toHaveLength(3);
  });

  it("marks the hint, template default and unknown current style", () => {
    const hint = buildGroups({ engine: "typst", styles: STYLES, current: "apa", hintStyle: "ieee" })
      .flatMap((g) => g.rows)
      .find((r) => r.id === "ieee")!;
    expect(hint.badge?.tone).toBe("hint");
    expect(hint.badge?.text).toBe("Often used in Computer Science");

    const none = buildGroups({ engine: "typst", styles: STYLES, current: null, templateDefault: "apa" })
      .flatMap((g) => g.rows);
    expect(none.every((r) => !r.checked)).toBe(true);
    expect(none.find((r) => r.id === "apa")!.badge).toEqual({ tone: "default", text: "Template default" });

    const unknown = buildGroups({
      engine: "typst",
      styles: STYLES,
      current: "styles/uni-bonn.csl",
      currentStyle: { id: "styles/uni-bonn.csl", name: "uni-bonn", kind: "author-date" },
    });
    expect(unknown[0]!.key).toBe("own");
    expect(unknown[0]!.rows[0]!.id).toBe("styles/uni-bonn.csl");
    expect(unknown[0]!.rows[0]!.checked).toBe(true);
  });

  it("locks every row for a template (18C) and adds ACL on top of its group", () => {
    const groups = buildGroups({
      engine: "latex",
      styles: STYLES,
      current: "acl",
      currentStyle: { id: "acl", name: "ACL", kind: "author-date" },
      locked: true,
    });
    const rows = groups.flatMap((g) => g.rows);
    expect(groups[0]!.key).toBe("names");
    expect(rows[0]!.id).toBe("acl");
    expect(rows[0]!.lockedCurrent).toBe(true);
    expect(rows[0]!.badge?.text).toBe("Set by the template");
    expect(rows.every((r) => r.disabled)).toBe(true);
    expect(rows.find((r) => r.id === "ieee")!.checked).toBe(false);
  });

  it("footer change line uses plain words, pages and package", () => {
    const ieee = changeWording(style("apa"), style("ieee"), "typst");
    expect(ieee.lead).toBe("If you choose IEEE: names become numbers. The list is sorted by first use.");
    expect(ieee.detail).toBe("Your page numbers stay as they are. You can undo it.");

    const chicago = changeWording(style("apa"), style("chicago-author-date"), "typst");
    expect(chicago.lead).toBe("If you choose Chicago: the list at the end is laid out the Chicago way.");
    expect(chicago.detail).toBe("Your page numbers are adjusted. You can undo it.");

    const back = changeWording(style("ieee"), style("apa"), "typst");
    expect(back.lead).toBe("If you choose APA: numbers become names. The list is sorted by author.");

    const latex = changeWording(style("authoryear"), style("apa"), "latex");
    expect(latex.lead).toBe("If you choose APA: the list at the end is laid out the APA way.");
    expect(latex.detail).toBe("A small package is installed first. You can undo it.");
  });

  it("plain words and short names", () => {
    expect(plainWords("author-date")).toBe("Name, year and page.");
    expect(plainWords("notes")).toBe("The source is at the bottom of the page.");
    expect(shortStyleName("APA 7")).toBe("APA");
    expect(shortStyleName("MLA 9")).toBe("MLA");
    expect(shortStyleName("Chicago notes")).toBe("Chicago");
    expect(shortStyleName("Author and year")).toBe("Author and year");
  });

  it("turns a bad .csl error into a plain card", () => {
    expect(
      cslError(
        { kind: "Invalid", message: "This is a dependent CSL style. Choose an independent style file", detail: null },
        "uni-bonn-old.csl",
      ).body,
    ).toBe("“uni-bonn-old.csl” only points to another style. Ask for the full style file, then add it again.");
    expect(cslError({ kind: "Invalid", message: "This is not a CSL style", detail: null }, "x.csl").body).toBe(
      "This is not a style file.",
    );
    expect(cslError({ kind: "Invalid", message: "broken", detail: "damaged near line 41" }, "x.csl").body).toBe(
      "The file is damaged near line 41.",
    );
    expect(cslError({ kind: "Invalid", message: "The style file is larger than 1 MB", detail: null }, "x.csl").body).toBe(
      "The file is larger than 1 MB.",
    );
  });
});
