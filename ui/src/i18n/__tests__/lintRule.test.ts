import { Linter } from "eslint";
import { parser as tsParser } from "typescript-eslint";
// @ts-expect-error — eslint.config.js is plain JavaScript without declarations.
import config, { noLiteralStringRule } from "../../../eslint.config.js";

const findBlock = () =>
  (config as Array<Record<string, unknown>>).find((block) => {
    const rules = block.rules as Record<string, unknown> | undefined;
    return rules?.["local/no-literal-string"] !== undefined;
  }) as { files: string[]; ignores: string[]; rules: Record<string, string> };

function lint(code: string) {
  const linter = new Linter({ configType: "flat" });
  // The rule object comes from the plain-JS config, so the flat config array is
  // cast; the behaviour (what is reported) is what these tests pin.
  const rules = [
    {
      files: ["**/*.tsx"],
      plugins: { local: { rules: { "no-literal-string": noLiteralStringRule } } },
      languageOptions: { parser: tsParser, parserOptions: { ecmaVersion: 2022, sourceType: "module", ecmaFeatures: { jsx: true } } },
      rules: { "local/no-literal-string": "error" },
    },
  ] as unknown as Linter.Config[];
  return linter.verify(code, rules, { filename: "component.tsx" });
}

describe("no-literal-string lint rule", () => {
  it("is an error for components, shell and the migrated area dirs (not for tests or the gallery)", () => {
    const block = findBlock();
    expect(block.files).toEqual(
      expect.arrayContaining([
        "src/components/**/*.tsx",
        "src/shell/**/*.tsx",
        "src/features/write/**/*.tsx",
        "src/features/library/**/*.tsx",
        "src/features/reader/**/*.tsx",
        "src/features/reading/**/*.tsx",
        "src/features/notes/**/*.tsx",
        "src/features/citations/**/*.tsx",
        "src/features/research/**/*.tsx",
        "src/features/projects/**/*.tsx",
        "src/features/onboarding/**/*.tsx",
        "src/features/settings/**/*.tsx",
        "src/features/history/**/*.tsx",
        "src/features/sync/**/*.tsx",
      ]),
    );
    expect(block.rules["local/no-literal-string"]).toBe("error");
    expect(block.ignores).toContain("src/components/gallery/**");
    expect(block.ignores).toContain("**/__tests__/**");
  });

  it("reports literal JSX text and copy attributes", () => {
    expect(lint("const a = <div>Hello</div>;").map((m) => m.ruleId)).toEqual(["local/no-literal-string"]);
    expect(lint('const a = <button aria-label="Close" />;').map((m) => m.ruleId)).toEqual(["local/no-literal-string"]);
    expect(lint('const a = <input placeholder="Search" />;').map((m) => m.ruleId)).toEqual(["local/no-literal-string"]);
  });

  it("accepts t(), expressions and non-copy attributes", () => {
    expect(lint('const a = <div>{t("shell.nav.library")}</div>;')).toEqual([]);
    expect(lint('const a = <div class="row" role="button" />;')).toEqual([]);
    expect(lint("const a = <div>{props.children}</div>;")).toEqual([]);
    expect(lint("const a = <span>·</span>;")).toEqual([]);
  });
});
