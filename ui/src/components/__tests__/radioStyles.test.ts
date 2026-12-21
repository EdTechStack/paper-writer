import { readFileSync } from "node:fs";
import { join } from "node:path";

const css = readFileSync(join(process.cwd(), "src", "components", "Radio.module.css"), "utf8");

function rule(selector: string): string {
  const start = css.indexOf(`${selector} {`);
  expect(start, `${selector} missing`).toBeGreaterThanOrEqual(0);
  return css.slice(start, css.indexOf("}", start));
}

describe("00C radio rows", () => {
  it("keeps the radio on the title line when a row grows an install block", () => {
    const row = rule(".row");
    expect(row).toMatch(/align-items:\s*flex-start/);
    expect(row).toMatch(/padding-block:\s*12px/);
  });
});
