import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { platforms } from "~/data/platforms";
import { product } from "~/data/product";
import { downloadItems, downloadSpecs } from "./content";

const repo = (p: string) => readFileSync(new URL(`../../../../${p}`, import.meta.url), "utf8");

describe("downloads links map data to rendered strings", () => {
  it("keeps the six icon-row items in design order with their labels and notes", () => {
    const items = downloadItems();
    expect(items.map((i) => [i.id, i.label, i.note, i.tone])).toEqual([
      ["mac", "Mac", "Download \u203A", "link"],
      ["windows", "Windows", "Download \u203A", "link"],
      ["linux", "Linux", "Download \u203A", "link"],
      ["source", "Source code", "GitHub \u203A", "link"],
      ["templates", "Templates", "Browse \u203A", "link"],
      ["guide", "User guide", "Read \u203A", "link"],
    ]);
  });

  it("wires hrefs from product and platform data", () => {
    const byId = Object.fromEntries(downloadItems().map((i) => [i.id, i]));
    expect(byId.mac!.href).toBe(platforms.mac.href);
    expect(byId.mac!.href).toBe(product.macDownloadUrl);
    expect(byId.windows!.href).toBe(platforms.windows.href);
    expect(byId.linux!.href).toBe(platforms.linux.href);
    expect(byId.source!.href).toBe(product.repoUrl);
    expect(byId.templates!.href).toBe("/paper-writer/docs/templates/");
    expect(byId.guide!.href).toBe("/paper-writer/docs/");
  });
});

describe("downloads specs map product data to rendered strings", () => {
  it("renders the four spec columns from product.ts", () => {
    expect(downloadSpecs().map((s) => s.value)).toEqual([
      "macOS 14, Windows 11 or Linux",
      "Apple silicon, x64 and ARM64",
      "From 15 MB, updates itself",
      "MIT or Apache 2.0",
    ]);
  });
});

describe("release workflow provides the stable DMG asset name", () => {
  const workflow = repo(".github/workflows/release-app.yml");

  it("copies the built DMG to PaperWriter-mac.dmg and checks it exists", () => {
    expect(workflow).toContain('cp "$dmg" "artifacts/PaperWriter-mac.dmg"');
    expect(workflow).toContain('test -f "artifacts/PaperWriter-mac.dmg"');
  });

  it("includes the stable name in SHA256SUMS and the release upload", () => {
    // One list and one upload for every file of the release, on every system.
    expect(workflow).toMatch(/cd artifacts\n\s+sha256sum -- \* > \.\.\/SHA256SUMS/);
    expect(workflow).toMatch(/--notes-file notes\.md \\\n\s+artifacts\/\*\n/);
    expect(product.macDownloadUrl.endsWith("/PaperWriter-mac.dmg")).toBe(true);
  });
});
