/**
 * Guard: feature code must ask the command map instead of comparing `e.key`
 * with a letter, a digit or a sign. A small allowlist names fixed keys and why.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const ROOT = join(process.cwd(), "src/features");

/** Fixed standard/system keys that stay as they are, with the reason each comparison stays. */
const ALLOWED: Array<{ file: string; literal: string; reason: string }> = [
  { file: "reader/HighlightsView.tsx", literal: "c", reason: "fixed ⌘C copies a focused highlight as a quote" },
  { file: "blocks/fields.tsx", literal: " ", reason: "fixed Space opens a field chip" },
  { file: "citations/styles/CitationStylePicker.tsx", literal: " ", reason: "fixed Space picks a style" },
  { file: "reader/selection.ts", literal: "c", reason: "fixed ⌘C copies a selected area highlight" },
  { file: "research/quotePaste.ts", literal: "v", reason: "fixed ⇧⌘V pastes plain text (edit.paste-plain)" },
  { file: "write/intel/diagnostics/ProblemList.tsx", literal: " ", reason: "fixed Space opens a problem" },
  { file: "folder/FolderPane.tsx", literal: " ", reason: "fixed Space opens the focused file / Quick Look" },
  { file: "library/LibraryView.tsx", literal: " ", reason: "fixed Space toggles selection / Quick Look" },
  { file: "about/AcknowledgementsPanel.tsx", literal: "f", reason: "fixed ⌘F focuses the info window search field" },
  { file: "notes/NotesList.tsx", literal: " ", reason: "fixed Space activates a note card" },
  { file: "notes/PaperHighlights.tsx", literal: " ", reason: "fixed Space activates a highlight row" },
  { file: "notes/NoteCards.tsx", literal: " ", reason: "fixed Space activates a note card" },
  { file: "citations/CitationsView.tsx", literal: " ", reason: "fixed Space toggles row selection" },
  { file: "citations/CitationsView.tsx", literal: "a", reason: "fixed ⌘A selects all rows (edit.select-all)" },
  { file: "preview/PreviewPane.tsx", literal: "a", reason: "fixed ⌘A selects the current page's text" },
];

function files(dir: string): string[] {
  const out: string[] = [];
  for (const name of readdirSync(dir)) {
    if (name === "__tests__" || name === "node_modules") continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) out.push(...files(p));
    else if (/\.(ts|tsx)$/.test(name) && !/\.test\./.test(name)) out.push(p);
  }
  return out;
}

const PATTERNS = [
  /\.key\s*(?:===?|!==?)\s*(["'])(.*?)\1/g,
  /\.key\.toLowerCase\(\)\s*(?:===?|!==?)\s*(["'])(.*?)\1/g,
  /\.key\.toUpperCase\(\)\s*(?:===?|!==?)\s*(["'])(.*?)\1/g,
];

describe("features do not compare e.key with a letter, digit or sign outside the allowlist", () => {
  it("every comparison is a mapped command or listed fixed key with a reason", () => {
    const allowed = new Set(ALLOWED.map((a) => `${a.file}\u0000${a.literal}`));
    const bad: string[] = [];
    for (const path of files(ROOT)) {
      const rel = relative(ROOT, path).replaceAll("\\", "/");
      const src = readFileSync(path, "utf8");
      for (const pattern of PATTERNS) {
        for (const m of src.matchAll(pattern)) {
          const literal = m[2]!;
          if (literal.length !== 1) continue;
          if (allowed.has(`${rel}\u0000${literal}`)) continue;
          const line = src.slice(0, m.index).split("\n").length;
          bad.push(`${rel}:${line} compares .key with "${literal}" — use matchCommand/editorKeys or allowlist it with a reason`);
        }
      }
    }
    expect(bad, bad.join("\n")).toEqual([]);
  });

  it("every allowlist entry has a reason", () => {
    for (const a of ALLOWED) expect(a.reason.trim().length, `${a.file} ${a.literal}`).toBeGreaterThan(0);
  });
});
