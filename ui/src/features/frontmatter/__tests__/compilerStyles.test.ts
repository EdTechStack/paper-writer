import { readFileSync } from "node:fs";
import { join } from "node:path";

const css = readFileSync(join(process.cwd(), "src", "features", "frontmatter", "CompilerSection.module.css"), "utf8");

describe("04A-tex Compiler + shell-escape alert styles", () => {
  it("uses design tokens instead of raw colours", () => {
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b/i);
  });

  it("takes the alert surface and shadow from the Paper side frame", () => {
    expect(css).toMatch(/background:\s*var\(--c-alert-bg\)/);
    expect(css).toMatch(/box-shadow:\s*var\(--sh-alert\)/);
  });
});
