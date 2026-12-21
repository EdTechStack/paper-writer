import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative } from "node:path";

const SRC = join(process.cwd(), "src");
const GHOST = ["Ge", "ist"].join("");
const MONO = ["--f-", "mono"].join("");

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return walk(path);
    return [".css", ".ts", ".tsx"].includes(extname(path)) ? [path] : [];
  });
}

describe("type: one UI font", () => {
  it(`has no ${GHOST} font and no ${MONO} token`, () => {
    const hits = walk(SRC)
      .map((path) => relative(SRC, path))
      .filter((path) => {
        const text = readFileSync(join(SRC, path), "utf8");
        return text.includes(GHOST) || text.includes(MONO);
      });
    expect(hits).toEqual([]);
  });
});
