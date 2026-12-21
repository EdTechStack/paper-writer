/** 03E deep link: the typo it swaps must match the demo scenario in the fixtures. */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { DEMO_TYPO } from "../screens";

describe("03E deep link", () => {
  it("swaps the compile-error scenario's cite-key typo", () => {
    const seed = readFileSync(join(process.cwd(), "..", "fixtures/demo/seed.rs"), "utf8");
    expect(seed).toContain(`"Tessera @${DEMO_TYPO.good}\\n"`);
    expect(seed).toContain(`"Tessera @${DEMO_TYPO.bad}\\n"`);
  });
});
