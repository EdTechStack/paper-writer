import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { allDocs, docsNav, editUrl, extraCardsFor, feedbackUrl, neighbors } from "~/components/docs/nav";

const docsDir = new URL("../../../../docs/user/", import.meta.url);
const files = readdirSync(docsDir).filter((name) => name.endsWith(".md")).map((name) => name.replace(/\.md$/, ""));

describe("docs nav matches docs/user", () => {
  it("every page except index is in the nav exactly once", () => {
    const slugs = allDocs().map((item) => item.slug);
    const pages = files.filter((slug) => slug !== "index");
    expect(new Set(slugs).size).toBe(slugs.length);
    expect([...slugs].sort()).toEqual([...pages].sort());
  });

  it("nav never names a missing page", () => {
    for (const item of allDocs()) expect(files).toContain(item.slug);
  });

  it("keeps the design groups and order", () => {
    expect(docsNav.map((group) => group.label)).toEqual(["Get started", "Writing", "Research", "Share and submit", "Help"]);
    expect(docsNav[0]!.items.map((item) => item.title)).toEqual(["Getting started", "Creating a project", "Your own shortcuts", "Settings", "Templates", "FAQ"]);
    expect(docsNav[4]!.items.map((item) => item.title)).toEqual(["Troubleshooting", "Keyring on Linux", "Report a bug"]);
  });

  it("neighbors follow the flattened nav order", () => {
    expect(neighbors("getting-started").next?.slug).toBe("typst-basics");
    expect(neighbors("faq").prev?.slug).toBe("templates");
    expect(neighbors("faq").next?.slug).toBe("typst-basics");
    expect(neighbors("report-a-bug").next).toBeUndefined();
  });

  it("builds edit and feedback links", () => {
    expect(editUrl("faq")).toBe("https://github.com/EdTechStack/paper-writer/edit/main/docs/user/faq.md");
    const yes = feedbackUrl("Getting started with Paper Writer", "getting-started", "Yes");
    expect(yes.startsWith("https://github.com/EdTechStack/paper-writer/discussions/new?")).toBe(true);
    expect(new URL(yes).searchParams.get("category")).toBe("general");
    expect(decodeURIComponent(yes.replace(/\+/g, " "))).toContain("Was this page helpful? Yes");
    expect(decodeURIComponent(yes.replace(/\+/g, " "))).toContain("/paper-writer/docs/getting-started/");
  });

  it("gets the Overleaf extra card", () => {
    expect(extraCardsFor("getting-started")[0]?.slug).toBe("overleaf");
  });
});
