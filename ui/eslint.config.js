import js from "@eslint/js";
import tseslint from "typescript-eslint";
import solid from "eslint-plugin-solid/configs/typescript";

/**
 * UI copy must go through `t()` (ui/src/i18n). This local rule flags literal
 * strings where the user or VoiceOver reads them: JSX text and the props that
 * carry copy (`aria-label`, `title`, `placeholder`, `label`, `alt`, `meta`).
 *
 * It is an error in the directories that are already migrated. An area that
 * finished its catalog adds itself to MIGRATED_DIRS (wave 2: features/**).
 */
const MIGRATED_DIRS = [
  "src/components/**/*.tsx",
  "src/shell/**/*.tsx",
  // Wave 2 area slices migrate their own dirs (issue 5).
  "src/features/write/**/*.tsx",
  "src/features/preview/**/*.tsx",
  "src/features/frontmatter/**/*.tsx",
  "src/features/folder/**/*.tsx",
  "src/features/export/**/*.tsx",
  "src/features/tables/**/*.tsx",
  "src/features/library/**/*.tsx",
  "src/features/reader/**/*.tsx",
  "src/features/reading/**/*.tsx",
  "src/features/notes/**/*.tsx",
  "src/features/citations/**/*.tsx",
  "src/features/research/**/*.tsx",
  "src/features/launch/**/*.tsx",
  "src/features/palette/**/*.tsx",
  "src/features/templates/**/*.tsx",
  "src/features/projects/**/*.tsx",
  "src/features/onboarding/**/*.tsx",
  "src/features/settings/**/*.tsx",
  "src/features/history/**/*.tsx",
  "src/features/sync/**/*.tsx",
];
const COPY_ATTRIBUTES = new Set(["aria-label", "aria-description", "title", "placeholder", "label", "alt", "meta"]);
const LETTERS = /[A-Za-z]/;

const noLiteralString = {
  meta: {
    type: "problem",
    docs: { description: "User-visible strings must go through t() (ui/src/i18n)." },
    messages: { literal: "UI string must use t() from ~/i18n (or a catalog value)." },
    schema: [],
  },
  create(context) {
    const report = (node) => context.report({ node, messageId: "literal" });
    return {
      JSXText(node) {
        if (LETTERS.test(node.value.trim())) report(node);
      },
      JSXAttribute(node) {
        if (node.name.type !== "JSXIdentifier" || !COPY_ATTRIBUTES.has(node.name.name)) return;
        const value = node.value;
        if (!value || value.type !== "Literal" || typeof value.value !== "string") return;
        if (LETTERS.test(value.value)) report(node);
      },
    };
  },
};

export const noLiteralStringRule = noLiteralString;

export default tseslint.config(
  { ignores: ["dist", "src/ipc/bindings.ts", "src/features/write/syntax/pkg"] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  { files: ["src/**/*.{ts,tsx}"], ...solid },
  {
    files: ["src/**/*.{ts,tsx}"],
    rules: {
      // Solid assigns `let el!: HTMLElement` through `ref={el}` at compile time;
      // the core rule can't see that and flags every element ref.
      "no-unassigned-vars": "off",
    },
  },
  {
    // The component gallery is a dev-only specimen book, not product copy.
    files: MIGRATED_DIRS,
    ignores: ["src/components/gallery/**", "**/__tests__/**"],
    plugins: { local: { rules: { "no-literal-string": noLiteralString } } },
    rules: { "local/no-literal-string": "error" },
  },
);
