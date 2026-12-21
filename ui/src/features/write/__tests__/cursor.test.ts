/**
 * Issue 4b finding 1: over Typst text the pointer is the I-beam, everywhere else
 * (gutters, chrome, page margins) it stays the arrow. jsdom does not apply CSS
 * modules, so guard the owning declarations at their source: the app-wide
 * `body { cursor: default }` would otherwise hide the browser's text cursor in
 * CodeMirror and the preview's text layer.
 */
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8");

/** The declaration block of the first rule whose selector ends with `.name`. */
function rule(css: string, selector: string): string {
  const at = css.indexOf(selector);
  expect(at, `missing selector ${selector}`).toBeGreaterThan(-1);
  const open = css.indexOf("{", at);
  return css.slice(open, css.indexOf("}", open));
}

describe("text cursor", () => {
  const editor = read("../TypstEditor.module.css");
  const preview = read("../../preview/PreviewPane.module.css");

  it("shows the I-beam over the editor content, not over the gutters", () => {
    expect(rule(editor, ":global(.cm-content)")).toContain("cursor: text");
    expect(rule(editor, ":global(.cm-gutters)")).not.toContain("cursor: text");
  });

  it("shows the I-beam over preview text, not over page margins", () => {
    expect(rule(preview, ".textLayer > span")).toContain("cursor: text");
    expect(rule(preview, ".textLayer {")).toContain("cursor: default");
  });
});
