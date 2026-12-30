//! LaTeX source understanding (Issue 6 §2.1). Same API shape as `typst-tools`
//! so `doc-tools` can dispatch by language. Never fails: broken input yields
//! best-effort results. Byte ranges always index the input text.
//!
//! The parser is a lossless tokenizer plus a light tree; no GPL/AGPL code.

use std::ops::Range;

mod analysis;
pub mod detect;
pub mod ide;
pub mod parts;
mod placeholders;
pub mod preamble;
mod syntax;
pub mod text;
pub mod token;

pub use placeholders::{FIELD_NAME_MAX, Placeholder, decode_marker_name, marker_allowed, placeholders};
pub use text::{escape_text, plain_text, plain_to_tex, tex_to_plain};
pub use token::{NodeKind, SyntaxNode, SyntaxTree, Token, TokenKind, parse, tokenize};

#[cfg(test)]
mod tests;

/// Replace `range` with `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

/// Apply non-overlapping edits (any order) to `text`.
pub fn apply_edits(text: &str, edits: &[Edit]) -> String {
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    let mut out = text.to_string();
    for e in sorted {
        out.replace_range(e.range.clone(), &e.text);
    }
    out
}

/// `\part` = 0, `\chapter` = 1, `\section` = 2, … (article classes have no chapters;
/// callers normalise levels per document).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    /// Plain text of the title argument (commands stripped).
    pub text: String,
    /// `\label{…}` directly after the heading, if any.
    pub label: Option<String>,
    /// Byte range of the whole heading command incl. its arguments.
    pub range: Range<usize>,
    /// `true` for starred forms (`\section*`).
    pub starred: bool,
}

/// One key inside a cite command (`\autocite[p.~4]{a,b}` yields two).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    /// Byte range of the key text only: what a rename replaces.
    pub key_range: Range<usize>,
    /// 1-based line of the key.
    pub line: u32,
    /// Command name without backslash (`autocite`, `citep*`, `cite`).
    pub command: String,
    /// Byte range of the page text (the postnote optional argument, trimmed);
    /// `None` when the command has no optional argument.
    pub page_range: Option<Range<usize>>,
}

/// `\ref`, `\eqref`, `\autoref`, `\cref`/`\Cref`, `\pageref` (one per key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub key: String,
    /// Byte range of the key text.
    pub range: Range<usize>,
    pub command: String,
}

/// `\label{name}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelDef {
    pub name: String,
    /// Byte range of the whole `\label{…}`.
    pub range: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncludeKind {
    Include,
    Input,
}

/// `\include{chapters/x}` / `\input{chapters/x.tex}` in the main file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include {
    /// Argument as written (`chapters/03-retrieval`, extension optional).
    pub path: String,
    /// Byte range of the whole line (incl. trailing newline).
    pub range: Range<usize>,
    pub kind: IncludeKind,
}

/// Magic comments at the top of a file (`% !TEX root = …`, `% !TEX program = …`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MagicComments {
    pub root: Option<String>,
    pub program: Option<String>,
}

pub fn headings(text: &str) -> Vec<Heading> {
    analysis::headings(text)
}

/// Prose words per §2.3 (body only; see the rule table in this crate).
pub fn count_words(text: &str) -> u32 {
    analysis::count_words(text)
}

/// Every cite command of LaTeX, natbib and biblatex incl. starred and `[pre][post]` forms.
pub fn scan_citations(text: &str) -> Vec<Citation> {
    analysis::scan_citations(text)
}

pub fn rename_citations(text: &str, old: &str, new: &str) -> Vec<Edit> {
    analysis::rename_citations(text, old, new)
}

pub fn labels(text: &str) -> Vec<LabelDef> {
    analysis::labels(text)
}

pub fn references(text: &str) -> Vec<Reference> {
    analysis::references(text)
}

pub fn includes(main: &str) -> Vec<Include> {
    analysis::includes(main)
}

/// Insert `\include{path}` after the include of `after` (or after the last include).
pub fn add_include(main: &str, path: &str, after: Option<&str>) -> Vec<Edit> {
    analysis::add_include(main, path, after, None)
}

/// Insert using an explicit command style; without one the kind comes from the
/// anchor include (or the last include), so a project that uses `\input` never
/// gains a page-breaking `\include`.
pub fn add_include_as(main: &str, path: &str, after: Option<&str>, kind: IncludeKind) -> Vec<Edit> {
    analysis::add_include(main, path, after, Some(kind))
}

/// Kind of the last include command in `main` (`\include` or `\input`).
pub fn include_kind(main: &str) -> Option<IncludeKind> {
    analysis::includes(main).last().map(|i| i.kind)
}

pub fn remove_include(main: &str, path: &str) -> Vec<Edit> {
    analysis::remove_include(main, path)
}

pub fn rename_include(main: &str, from: &str, to: &str) -> Vec<Edit> {
    analysis::rename_include(main, from, to)
}

pub fn reorder_includes(main: &str, order: &[&str]) -> Vec<Edit> {
    analysis::reorder_includes(main, order)
}

/// Replace the title argument of the first `\chapter`/`\section`.
pub fn rename_first_heading(text: &str, title: &str) -> Vec<Edit> {
    analysis::rename_first_heading(text, title)
}

/// Byte ranges of checkable prose (spell check, §2.4).
pub fn prose_runs(text: &str) -> Vec<Range<usize>> {
    analysis::prose_runs(text)
}

/// `true` when the file has `\documentclass` + `\begin{document}`.
pub fn is_main_file(text: &str) -> bool {
    analysis::is_main_file(text)
}

/// Paths (relative to the project root) of files that look like main files.
pub fn main_file_candidates<'a>(files: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    analysis::main_file_candidates(files)
}

pub fn magic_comments(text: &str) -> MagicComments {
    analysis::magic_comments(text)
}

/// Package names of every `\usepackage{…}` / `\RequirePackage{…}` (comma lists split).
pub fn packages(text: &str) -> Vec<String> {
    analysis::packages(text)
}

/// Commands the user defined (`\newcommand`, `\renewcommand`, `\DeclareMathOperator`, `\def`).
pub fn defined_commands(text: &str) -> Vec<LabelDef> {
    analysis::defined_commands(text)
}
