import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";

/**
 * WebKitGTK 2.52 drops a `text-decoration` shorthand that carries a thickness
 * (or colour/style) and paints no line. Use the longhands instead; a lone
 * `underline` / `line-through` is fine.
 */
const SRC = resolve(process.cwd(), "src");
const SELF = "textDecoration.test.ts";

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory()
      ? files(path)
      : /\.(css|ts|tsx)$/.test(name) && name !== SELF
        ? [path]
        : [];
  });
}

const ALLOWED = new Set(["underline", "line-through", "none"]);

describe("text-decoration shorthand", () => {
  it("never carries more than the line (WebKitGTK paints nothing then)", () => {
    const bad: string[] = [];
    for (const file of files(SRC)) {
      const text = readFileSync(file, "utf8");
      const where = relative(SRC, file);
      for (const m of text.matchAll(/text-decoration\s*:\s*([^;}\n]+)/g)) {
        const value = m[1]!.trim();
        if (!ALLOWED.has(value)) bad.push(`${where}: text-decoration: ${value}`);
      }
      for (const m of text.matchAll(/textDecoration\s*:\s*["']([^"']+)["']/g)) {
        const value = m[1]!.trim();
        if (!ALLOWED.has(value)) bad.push(`${where}: textDecoration: ${value}`);
      }
    }
    expect(bad).toEqual([]);
  });
});
