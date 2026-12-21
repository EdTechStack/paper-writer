import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { product } from "~/data/product";
import { platforms } from "~/data/platforms";

const repo = (p: string) => readFileSync(new URL(`../../${p}`, import.meta.url), "utf8");

describe("product facts match the app", () => {
  it("name, macOS minimum and repo come from the app sources", () => {
    const conf = JSON.parse(repo("crates/app/tauri.conf.json"));
    expect(product.name).toBe(conf.productName);
    expect(product.macosMinimum).toBe(conf.bundle.macOS.minimumSystemVersion);
    const rs = repo("crates/core/src/product.rs");
    expect(rs).toContain(`pub const REPO: &str = "${product.repo}";`);
    expect(rs).toContain(`pub const REPO_URL: &str = "${product.repoUrl}";`);
  });

  it("never claims notarization", () => {
    expect(JSON.stringify({ product, platforms }).toLowerCase()).not.toContain("notari");
  });

  it("the Mac download is the stable latest-release asset", () => {
    expect(platforms.mac.href).toBe(product.macDownloadUrl);
    expect(product.macDownloadUrl).toMatch(/\/releases\/latest\/download\/PaperWriter-mac\.dmg$/);
  });
});
