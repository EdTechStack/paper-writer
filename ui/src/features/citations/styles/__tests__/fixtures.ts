import type { CitationStyle } from "~/ipc/client";

/** Mirrors `tw_core::citation::styles()` (the one list from Rust). */
export const STYLES: CitationStyle[] = [
  { id: "apa", name: "APA 7th", typst_name: "apa", biblatex: { style: "apa", package: "biblatex-apa" }, kind: "author-date", page_wording: "labelled" },
  { id: "ieee", name: "IEEE", typst_name: "ieee", biblatex: { style: "ieee", package: "biblatex-ieee" }, kind: "numeric", page_wording: "labelled" },
  { id: "chicago-author-date", name: "Chicago author-date", typst_name: "chicago-author-date", biblatex: { style: "chicago-authordate", package: "biblatex-chicago" }, kind: "author-date", page_wording: "bare" },
  { id: "harvard-cite-them-right", name: "Harvard", typst_name: "harvard-cite-them-right", biblatex: null, kind: "author-date", page_wording: "labelled" },
  { id: "chicago-notes", name: "Chicago notes", typst_name: "chicago-notes", biblatex: { style: "chicago-notes", package: "biblatex-chicago" }, kind: "notes", page_wording: "bare" },
  { id: "mla", name: "MLA 9th", typst_name: "mla", biblatex: { style: "mla", package: "biblatex-mla" }, kind: "author-page", page_wording: "bare" },
  { id: "authoryear", name: "Author and year", typst_name: null, biblatex: { style: "authoryear", package: null }, kind: "author-date", page_wording: "bare" },
  { id: "numeric", name: "Numbers", typst_name: null, biblatex: { style: "numeric", package: null }, kind: "numeric", page_wording: "bare" },
  { id: "alphabetic", name: "Letters and year", typst_name: null, biblatex: { style: "alphabetic", package: null }, kind: "label", page_wording: "bare" },
];

export const style = (id: string): CitationStyle => STYLES.find((s) => s.id === id)!;
