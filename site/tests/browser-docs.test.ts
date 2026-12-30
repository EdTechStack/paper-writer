import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const root = new URL("../../", import.meta.url);
const read = (path: string) => readFileSync(new URL(path, root), "utf8");

describe("browser extension facts", () => {
  it("the user guide explains setup, websites, privacy and cleanup", () => {
    const guide = read("docs/user/browser.md");
    expect(guide).toContain("# Save papers from your browser");
    expect(guide).toContain("## Set up Chrome or Edge");
    expect(guide).toContain("## Set up Search (macOS only)");
    expect(guide).toContain("## Which websites work?");
    expect(guide).toContain("Chrome");
    expect(guide).toContain("Edge");
    expect(guide).toContain("Search");
    expect(guide).toContain("Brave");
    expect(guide).toContain("Snap");
    expect(guide).toContain("Flatpak");
    expect(guide).toContain("Safari");
    expect(guide).toContain("BibTeX");
    expect(guide).not.toMatch(/\bEntry\b/);
    expect(guide).toContain("open the PDF in the browser");
    expect(guide).toContain("reads the page only while the panel is open");
    expect(guide).toContain("hands papers only to the Paper Writer app on this computer");
    expect(guide).toContain("NativeMessagingHosts");
  });

  it("the privacy page and changelog state the same extension facts", () => {
    const privacy = read("site/src/pages/privacy/index.astro");
    expect(privacy).toContain("The browser extension");
    expect(privacy).toContain("reads the page only while its panel is");
    expect(privacy).toContain("hands papers only to the Paper Writer app on this computer");
    const changelog = read("CHANGELOG.md");
    expect(changelog).toContain("Save papers from your browser");
    expect(changelog).toContain("Chrome, Edge and Search");
    expect(changelog).toContain("BibTeX");
  });
});
