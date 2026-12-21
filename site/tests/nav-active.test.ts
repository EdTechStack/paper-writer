import { describe, expect, it } from "vitest";
import { isCurrentNav, navPage } from "~/components/nav/active";

describe("nav current page", () => {
  it("marks Roadmap only on /roadmap/", () => {
    expect(isCurrentNav("/paper-writer/roadmap/", "/paper-writer/", "roadmap")).toBe(true);
    expect(isCurrentNav("/paper-writer/roadmap/", "/paper-writer/", "docs")).toBe(false);
    expect(navPage("/paper-writer/roadmap/", "/paper-writer/")).toBe("roadmap");
    expect(isCurrentNav("/paper-writer/roadmap-other/", "/paper-writer/", "roadmap")).toBe(false);
  });

  it("marks Docs on /docs/ and every docs page", () => {
    expect(isCurrentNav("/paper-writer/docs/", "/paper-writer/", "docs")).toBe(true);
    expect(isCurrentNav("/paper-writer/docs/getting-started/", "/paper-writer/", "docs")).toBe(true);
    expect(navPage("/paper-writer/docs/getting-started/", "/paper-writer/")).toBe("docs");
    expect(isCurrentNav("/paper-writer/docs/getting-started/", "/paper-writer/", "roadmap")).toBe(false);
  });

  it("keeps the landing and fine print pages unmarked", () => {
    expect(navPage("/paper-writer/", "/paper-writer/")).toBe("landing");
    expect(navPage("/paper-writer/impressum/", "/paper-writer/")).toBe("plain");
    expect(isCurrentNav("/paper-writer/", "/paper-writer/", "roadmap")).toBe(false);
    expect(isCurrentNav("/paper-writer/", "/paper-writer/", "docs")).toBe(false);
  });
});
