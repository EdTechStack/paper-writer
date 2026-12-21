import { readFileSync } from "node:fs";
import { join } from "node:path";

const css = readFileSync(join(process.cwd(), "src", "design", "tokens.css"), "utf8");

function token(name: string): string {
  const match = css.match(new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{3,8})`));
  if (!match) throw new Error(`token --${name} not found`);
  return match[1]!;
}

function luminance(hex: string): number {
  const h = hex.replace("#", "");
  const channels = [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)) as [
    number,
    number,
    number,
  ];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.x contrast ratio. */
function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p) as [number, number];
  return (x + 0.05) / (y + 0.05);
}

describe("colour tokens (Issue 5 §4 contrast)", () => {
  const white = token("c-bg");
  const sidebar = token("c-sidebar");
  const field = token("c-field");

  it("keeps body and secondary text above 4.5:1", () => {
    expect(contrast(token("c-text"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-text-2"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-text-3"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-text-3"), sidebar)).toBeGreaterThanOrEqual(4.5);
  });

  it("has a meta colour that meets 4.5:1 on white and on the sidebar", () => {
    expect(contrast(token("c-text-meta"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-text-meta"), sidebar)).toBeGreaterThanOrEqual(4.5);
  });

  it("documents --c-text-4 as large-only meta (≈3.4:1)", () => {
    expect(contrast(token("c-text-4"), white)).toBeLessThan(4.5);
    expect(contrast(token("c-text-4"), white)).toBeGreaterThan(3);
  });

  it("keeps placeholder text readable inside fields", () => {
    expect(contrast(token("c-placeholder"), field)).toBeGreaterThanOrEqual(4.5);
  });

  it("keeps error and success text above 4.5:1", () => {
    expect(contrast(token("c-danger-text"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-error-text"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-success-text"), white)).toBeGreaterThanOrEqual(4.5);
    expect(contrast(token("c-warning-text"), white)).toBeGreaterThanOrEqual(4.5);
  });

  it("draws the focus ring with the solid accent, not alpha", () => {
    expect(css).toMatch(/--sh-focus:\s*0 0 0 1\.5px #2f6beb,/);
  });
});

describe("media queries", () => {
  it("handles reduced transparency", () => {
    expect(css).toMatch(/@media \(prefers-reduced-transparency: reduce\)/);
    expect(css).toMatch(/--glass-blur: none/);
  });

  it("handles increased contrast", () => {
    expect(css).toMatch(/@media \(prefers-contrast: more\)/);
    expect(css).toMatch(/--c-hairline: #00000033/);
  });

  it("handles reduced motion for CSS transitions", () => {
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)/);
  });
});
