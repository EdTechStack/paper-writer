/**
 * Generated citation examples (Issue 11 §7). `cargo xtask citation-examples`
 * writes `examples.json` from the real engines; the picker reads only this file,
 * so it works before any engine or network is there.
 */
import raw from "./examples.json";

export type ExamplePart = {
  text: string;
  /** Coloured + underlined part; never colour alone. */
  part?: "who" | "year" | "page" | "title";
  italic?: boolean;
  sup?: boolean;
};

export type ReferenceExample = { label?: string; parts: ExamplePart[] };

export type PageExamples = {
  text: ExamplePart[];
  multi: ExamplePart[];
  quote: ExamplePart[];
  references: ReferenceExample[];
  footnotes?: ExamplePart[][];
};

export type StyleExamples = {
  single: ExamplePart[];
  multi: ExamplePart[];
  quote: ExamplePart[];
  list: ExamplePart[];
  row?: ExamplePart[];
  page?: PageExamples;
};

export type ExampleEngine = "typst" | "latex";

const DATA = raw as unknown as Record<string, Record<string, StyleExamples>>;

/** Examples of one engine + style (`undefined` when the engine has none). */
export function examplesFor(engine: ExampleEngine, id: string): StyleExamples | undefined {
  return DATA[engine]?.[id];
}

/** Plain text of a run of example parts. */
export function exampleText(parts: readonly ExamplePart[] | undefined): string {
  return (parts ?? []).map((p) => p.text).join("").trim();
}

/** One-line example for a style row. */
export function rowExample(engine: ExampleEngine, id: string): ExamplePart[] {
  const ex = examplesFor(engine, id);
  return ex?.row ?? ex?.single ?? [];
}

/** The sample page; falls back to the single/multi/list output when an engine lacks a page block. */
export function pageExample(engine: ExampleEngine, id: string): PageExamples | undefined {
  const ex = examplesFor(engine, id);
  if (!ex) return undefined;
  if (ex.page) return ex.page;
  return undefined;
}
