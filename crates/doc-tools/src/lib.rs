//! One language seam for source understanding (Issue 6 §2.2).
//!
//! Callers pass a [`Lang`] (usually via [`Lang::of_path`]) and get the same
//! neutral types whatever the engine. LaTeX ones are empty while
//! `latex-tools` only has its contract stubs; once it lands this file needs no
//! further change.

use std::ops::Range;

pub use typst_tools::{diffmark, summarize};

/// Source language of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Typst,
    Latex,
}

impl Lang {
    /// `.typ` → Typst; `.tex`, `.sty`, `.cls` → LaTeX.
    pub fn of_path(path: &str) -> Option<Lang> {
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "typ" => Some(Lang::Typst),
            "tex" | "sty" | "cls" => Some(Lang::Latex),
            _ => None,
        }
    }

    /// Files that hold prose (`.typ`, `.tex`); `.sty`/`.cls` are LaTeX code.
    pub fn is_prose_path(path: &str) -> bool {
        matches!(Lang::of_path(path), Some(Lang::Typst | Lang::Latex))
            && !matches!(path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).as_deref(), Some("sty" | "cls"))
    }

    /// File extension of a new document in this language.
    pub fn extension(self) -> &'static str {
        match self {
            Lang::Typst => "typ",
            Lang::Latex => "tex",
        }
    }
}

/// Insert an include command. `Include` = `\include` (page break) / `#include`;
/// `Input` = `\input` (no page break, LaTeX only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncludeKind {
    Include,
    Input,
}

/// Replace `range` (bytes, original text) with `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

impl From<typst_tools::Edit> for Edit {
    fn from(e: typst_tools::Edit) -> Self {
        Edit { range: e.range, text: e.text }
    }
}

impl From<latex_tools::Edit> for Edit {
    fn from(e: latex_tools::Edit) -> Self {
        Edit { range: e.range, text: e.text }
    }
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

/// A section heading, `\part`/`\chapter`/… mapped to levels like Typst's `=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    /// Plain text of the heading body (markup/commands stripped).
    pub text: String,
    /// Label attached to the heading, if any.
    pub label: Option<String>,
    /// Byte range of the whole heading.
    pub range: Range<usize>,
    /// 0-based line of the heading.
    pub line: u32,
    /// `\section*` (always `false` for Typst).
    pub starred: bool,
}

/// A citation-like reference. Callers tell citations and labels apart by keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    /// Byte range of the key text only (what a rename replaces).
    pub key_range: Range<usize>,
    /// 1-based line of the citation.
    pub line: u32,
    /// Byte range of the page text in the citation supplement / optional argument
    /// (`p. 4` in `@key[p. 4]` or `\cite[p. 4]{key}`), trimmed.
    pub page_range: Option<Range<usize>>,
}

/// A cross-reference (`@key`, `\ref{key}`, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub key: String,
    /// Byte range of the key text.
    pub range: Range<usize>,
}

/// A label definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelDef {
    pub name: String,
    pub range: Range<usize>,
}

/// A `\include{…}` / `\input{…}` (LaTeX) or `#include "…"` (Typst).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include {
    /// Path as written (without an optional extension).
    pub path: String,
    /// Byte range of the whole line (incl. trailing newline).
    pub range: Range<usize>,
}

fn line_of(text: &str, offset: usize) -> u32 {
    text.as_bytes()[..offset.min(text.len())].iter().filter(|&&b| b == b'\n').count() as u32
}

/// Level of the document's top sectioning command: Typst `=` and LaTeX
/// `\chapter` are 1, article-like LaTeX classes (`\section` at the top) are 2.
pub fn top_heading_level(lang: Lang, main_text: &str) -> u8 {
    match lang {
        Lang::Typst => 1,
        Lang::Latex => latex_top_level(main_text),
    }
}

fn latex_top_level(main_text: &str) -> u8 {
    let Some(at) = main_text.find("\\documentclass") else { return 1 };
    let rest = &main_text[at + "\\documentclass".len()..];
    let Some(open) = rest.find('{') else { return 1 };
    let Some(close) = rest[open + 1..].find('}') else { return 1 };
    let class = rest[open + 1..open + 1 + close].trim();
    // Classes without a chapter level; `\section` is the top heading there.
    const ARTICLE_CLASSES: &[&str] =
        &["article", "scrartcl", "amsart", "extarticle", "revtex4", "revtex4-1", "revtex4-2"];
    if ARTICLE_CLASSES.contains(&class) { 2 } else { 1 }
}

/// All headings in document order.
pub fn headings(lang: Lang, text: &str) -> Vec<Heading> {
    match lang {
        Lang::Typst => typst_tools::headings(text)
            .into_iter()
            .map(|h| Heading {
                level: h.level,
                text: h.text,
                label: h.label,
                range: h.range,
                line: h.line,
                starred: false,
            })
            .collect(),
        Lang::Latex => latex_tools::headings(text)
            .into_iter()
            .map(|h| Heading {
                level: h.level,
                text: h.text,
                label: h.label,
                line: line_of(text, h.range.start),
                range: h.range,
                starred: h.starred,
            })
            .collect(),
    }
}

/// Prose word count.
pub fn count_words(lang: Lang, text: &str) -> u32 {
    match lang {
        Lang::Typst => typst_tools::count_words(text),
        Lang::Latex => latex_tools::count_words(text),
    }
}

/// Every citation in source order.
pub fn scan_citations(lang: Lang, text: &str) -> Vec<Citation> {
    match lang {
        Lang::Typst => typst_tools::scan_citations(text)
            .into_iter()
            .map(|c| Citation { key: c.key, key_range: c.key_range, line: c.line, page_range: c.page_range })
            .collect(),
        Lang::Latex => latex_tools::scan_citations(text)
            .into_iter()
            .map(|c| Citation { key: c.key, key_range: c.key_range, line: c.line, page_range: c.page_range })
            .collect(),
    }
}

/// Edits that rename every citation of `old` to `new`.
pub fn rename_citations(lang: Lang, text: &str, old: &str, new: &str) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::rename_citations(text, old, new).into_iter().map(Edit::from).collect(),
        Lang::Latex => latex_tools::rename_citations(text, old, new).into_iter().map(Edit::from).collect(),
    }
}

/// Label definitions.
pub fn labels(lang: Lang, text: &str) -> Vec<LabelDef> {
    match lang {
        Lang::Typst => {
            typst_tools::labels(text).into_iter().map(|l| LabelDef { name: l.name, range: l.range }).collect()
        }
        Lang::Latex => {
            latex_tools::labels(text).into_iter().map(|l| LabelDef { name: l.name, range: l.range }).collect()
        }
    }
}

/// Cross-references.
pub fn references(lang: Lang, text: &str) -> Vec<Reference> {
    match lang {
        Lang::Typst => {
            typst_tools::references(text).into_iter().map(|r| Reference { key: r.key, range: r.range }).collect()
        }
        Lang::Latex => {
            latex_tools::references(text).into_iter().map(|r| Reference { key: r.key, range: r.range }).collect()
        }
    }
}

/// Includes of the entry file, in document order.
pub fn includes(lang: Lang, main: &str) -> Vec<Include> {
    match lang {
        Lang::Typst => {
            typst_tools::includes(main).into_iter().map(|i| Include { path: i.path, range: i.range }).collect()
        }
        Lang::Latex => {
            latex_tools::includes(main).into_iter().map(|i| Include { path: i.path, range: i.range }).collect()
        }
    }
}

/// Insert an include after `after` (or after the last include).
pub fn add_include(lang: Lang, main: &str, path: &str, after: Option<&str>, kind: IncludeKind) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::add_include(main, path, after).into_iter().map(Edit::from).collect(),
        Lang::Latex => {
            let kind = match kind {
                IncludeKind::Include => latex_tools::IncludeKind::Include,
                IncludeKind::Input => latex_tools::IncludeKind::Input,
            };
            latex_tools::add_include_as(main, path, after, kind).into_iter().map(Edit::from).collect()
        }
    }
}

/// Command style of the last include in `main` (what a new chapter should copy).
pub fn include_kind(lang: Lang, main: &str) -> Option<IncludeKind> {
    match lang {
        Lang::Typst => (!typst_tools::includes(main).is_empty()).then_some(IncludeKind::Include),
        Lang::Latex => latex_tools::include_kind(main).map(|k| match k {
            latex_tools::IncludeKind::Include => IncludeKind::Include,
            latex_tools::IncludeKind::Input => IncludeKind::Input,
        }),
    }
}

pub fn remove_include(lang: Lang, main: &str, path: &str) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::remove_include(main, path).into_iter().map(Edit::from).collect(),
        Lang::Latex => latex_tools::remove_include(main, path).into_iter().map(Edit::from).collect(),
    }
}

pub fn rename_include(lang: Lang, main: &str, from: &str, to: &str) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::rename_include(main, from, to).into_iter().map(Edit::from).collect(),
        Lang::Latex => latex_tools::rename_include(main, from, to).into_iter().map(Edit::from).collect(),
    }
}

/// Reorder includes to `order` (unlisted paths keep their relative order at the end).
pub fn reorder_includes(lang: Lang, main: &str, order: &[&str]) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::reorder_includes(main, order).into_iter().map(Edit::from).collect(),
        Lang::Latex => latex_tools::reorder_includes(main, order).into_iter().map(Edit::from).collect(),
    }
}

/// Replace the body of the first heading at the document's top level
/// (`level` 1 = `=`, 2 = `==`; LaTeX keeps its own sectioning rule).
pub fn rename_first_heading(lang: Lang, text: &str, title: &str, level: u8) -> Vec<Edit> {
    match lang {
        Lang::Typst => typst_tools::rename_first_heading(text, title, level).into_iter().map(Edit::from).collect(),
        Lang::Latex => latex_tools::rename_first_heading(text, title).into_iter().map(Edit::from).collect(),
    }
}

/// Readable text of a fragment (commands/markup stripped, accents decoded).
pub fn plain_text(lang: Lang, text: &str) -> String {
    match lang {
        Lang::Typst => typst_tools::plain_text(&typst_syntax::parse(text)),
        Lang::Latex => latex_tools::plain_text(text),
    }
}

/// Escape user text for the language's markup. A Typst fragment keeps its
/// spaces; several paragraphs use the block rule (line starts escaped too).
pub fn escape_text(lang: Lang, text: &str) -> String {
    match lang {
        Lang::Typst if text.contains(['\n', '\r']) => typst_tools::escape_markup_blocks(text),
        Lang::Typst => typst_tools::escape_markup(text),
        Lang::Latex => latex_tools::escape_text(text),
    }
}

/// Escape a whole plain block (paragraphs and line starts preserved), for the
/// blocks feature.
pub fn escape_block_text(lang: Lang, text: &str) -> String {
    match lang {
        Lang::Typst => typst_tools::escape_markup_blocks(text),
        Lang::Latex => latex_tools::escape_text(text),
    }
}

/// Escape a field name that sits inside `⟦…⟧` in markup of `lang`. The
/// engine's `placeholders` scanner reads the plain name back.
pub fn escape_marker_name(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Typst => typst_tools::escape_markup(name),
        Lang::Latex => latex_tools::escape_text(name),
    }
}

/// One `⟦Name⟧` field marker outside math, code, raw and verbatim text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    pub name: String,
    /// Byte range of the whole marker, brackets included.
    pub range: Range<usize>,
}

/// Every field marker of `text` (Issue 12 §3). One implementation per engine:
/// Typst reads its syntax tree, LaTeX tracks math/verbatim tokens.
pub fn placeholders(lang: Lang, text: &str) -> Vec<Placeholder> {
    match lang {
        Lang::Typst => {
            typst_tools::placeholders(text).into_iter().map(|p| Placeholder { name: p.name, range: p.range }).collect()
        }
        Lang::Latex => {
            latex_tools::placeholders(text).into_iter().map(|p| Placeholder { name: p.name, range: p.range }).collect()
        }
    }
}

/// Byte ranges of checkable prose (spell check).
pub fn prose_runs(lang: Lang, text: &str) -> Vec<Range<usize>> {
    match lang {
        Lang::Typst => typst_prose_runs(text),
        Lang::Latex => latex_tools::prose_runs(text),
    }
}

/// Typst prose leaves joined into runs (the LaTeX side lives in `latex-tools`).
fn typst_prose_runs(text: &str) -> Vec<Range<usize>> {
    use typst_syntax::{SyntaxKind, SyntaxNode};

    fn push(runs: &mut Vec<Range<usize>>, r: Range<usize>) {
        match runs.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => runs.push(r),
        }
    }

    fn collect(node: &SyntaxNode, offset: usize, runs: &mut Vec<Range<usize>>) {
        let end = offset + node.len();
        match node.kind() {
            SyntaxKind::Text => push(runs, offset..end),
            SyntaxKind::SmartQuote if node.leaf_text() == "'" => {
                if runs.last().is_some_and(|r| r.end == offset) {
                    push(runs, offset..end);
                }
            }
            SyntaxKind::Markup
            | SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem
            | SyntaxKind::ContentBlock
            | SyntaxKind::FuncCall
            | SyntaxKind::Args
            | SyntaxKind::Named
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Parenthesized
            | SyntaxKind::Code
            | SyntaxKind::CodeBlock
            | SyntaxKind::Conditional
            | SyntaxKind::ForLoop
            | SyntaxKind::WhileLoop
            | SyntaxKind::Contextual
            | SyntaxKind::ShowRule
            | SyntaxKind::SetRule
            | SyntaxKind::LetBinding => {
                let mut o = offset;
                for c in node.children() {
                    collect(c, o, runs);
                    o += c.len();
                }
            }
            _ => {}
        }
    }

    let root = typst_syntax::parse(text);
    let mut runs = Vec::new();
    collect(&root, 0, &mut runs);
    runs
}

#[cfg(test)]
mod tests;
