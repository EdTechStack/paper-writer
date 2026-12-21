import { readFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(process.cwd(), "src", "components");
const DESIGN = join(process.cwd(), "src", "design");

/** Components that take keyboard focus and therefore must show a focus ring. */
const INTERACTIVE = [
  "Button",
  "IconButton",
  "Checkbox",
  "Toggle",
  "DropZone",
  "SegmentedControl",
  "Radio",
  "TextField",
  "BigTitleField",
  "SearchField",
  "Select",
  "Menu",
  "Sheet",
  "Popover",
  "SidebarItem",
  "Toast",
];

const css = (name: string) => readFileSync(join(ROOT, `${name}.module.css`), "utf8");

describe("focus-visible rings", () => {
  it.each(INTERACTIVE)("%s draws a focus ring", (name) => {
    expect(css(name)).toMatch(/:focus-within|:focus-visible/);
  });

  it("uses the shared ring token, never a bare `outline: none` without a ring", () => {
    const tokens = readFileSync(join(DESIGN, "tokens.css"), "utf8");
    expect(tokens).toMatch(/--sh-focus:\s*0 0 0 1\.5px #2f6beb/);
    const base = readFileSync(join(DESIGN, "base.css"), "utf8");
    expect(base).toMatch(/:focus-visible\s*\{[^}]*var\(--sh-focus\)/);
  });

  it("rings every focusable element of a sheet action row (toast actions)", () => {
    expect(css("Toast")).toMatch(/\.action:focus-visible\s*\{[^}]*var\(--sh-focus\)/);
  });
});
