//! typst-syntax helpers (no engine needed, instant): outline/headings, word
//! count, cite + label scan, and AST-precise edits of `main.typ` includes and
//! chapter headings. Issue 4 adds diff markup here.
//!
//! Offsets are **byte** offsets into the given text. Edits are returned as
//! [`Edit`]s against the *original* text, non-overlapping and sorted
//! ascending (apply in reverse order, or with [`apply_edits`]).
//!
//! CONTRACT (Issue 2 lead): signatures are fixed; the syntax slice implements them.

use std::ops::Range;

use typst_syntax::{LinkedNode, SyntaxKind, ast};

pub mod diffmark;
mod placeholders;
pub mod summarize;
mod text;

pub use placeholders::{FIELD_NAME_MAX, Placeholder, placeholders};
pub use text::{escape_markup, escape_markup_blocks, escape_string, plain_text};

/// Replace `range` (bytes, original text) with `text`.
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

/// A markup heading (`= Title <label>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 1 for `=`, 2 for `==`, …
    pub level: u8,
    /// Plain text of the heading body (markup stripped, label excluded).
    pub text: String,
    /// Label attached right after the heading (`ch:retrieval`), if any.
    pub label: Option<String>,
    /// Byte range of the whole heading node.
    pub range: Range<usize>,
    /// Byte range of the heading body (what a rename replaces).
    pub body_range: Range<usize>,
    /// 0-based line of the heading.
    pub line: u32,
}

/// Depth-first pre-order walk over every node.
fn walk<'a>(node: &LinkedNode<'a>, f: &mut impl FnMut(&LinkedNode<'a>) -> bool) {
    if !f(node) {
        return;
    }
    for child in node.children() {
        walk(&child, f);
    }
}

fn line_of(text: &str, offset: usize) -> u32 {
    text.as_bytes()[..offset].iter().filter(|&&b| b == b'\n').count() as u32
}

/// The label directly following `node` on the same line (only spaces between).
fn trailing_label(node: &LinkedNode) -> Option<String> {
    let mut next = node.next_sibling_with_trivia();
    while let Some(n) = next {
        match n.kind() {
            SyntaxKind::Space if !n.leaf_text().contains('\n') => next = n.next_sibling_with_trivia(),
            SyntaxKind::Label => return n.cast::<ast::Label>().map(|l| l.get().to_string()),
            _ => return None,
        }
    }
    None
}

/// All markup headings in a file, in document order.
pub fn headings(text: &str) -> Vec<Heading> {
    headings_of(&typst_syntax::parse(text), text)
}

/// [`headings`] of an already parsed `root` (e.g. an incrementally edited
/// `Source`); `text` must be the text `root` was parsed from.
pub fn headings_of(root: &typst_syntax::SyntaxNode, text: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    walk(&LinkedNode::new(root), &mut |node| {
        if node.kind() != SyntaxKind::Heading {
            return true;
        }
        let Some(h) = node.cast::<ast::Heading>() else { return false };
        let level = h.depth().get().min(u8::MAX as usize) as u8;
        let body = node.children().find(|c| c.kind() == SyntaxKind::Markup);
        let body_range = match &body {
            Some(b) => trim_range(text, b.range()),
            None => node.range().end..node.range().end,
        };
        out.push(Heading {
            level,
            text: body.map(|b| plain_text(b.get())).unwrap_or_default(),
            label: trailing_label(node),
            range: node.range(),
            body_range,
            line: line_of(text, node.offset()),
        });
        // Headings don't nest headings.
        false
    });
    out
}

/// Shrink `range` so it doesn't start or end with whitespace.
fn trim_range(text: &str, range: Range<usize>) -> Range<usize> {
    let s = &text[range.clone()];
    let start = range.start + (s.len() - s.trim_start().len());
    let end = range.end - (s.len() - s.trim_end().len());
    if start >= end { start..start } else { start..end }
}

/// Words of prose (markup text only: skips code, math, raw, comments, labels,
/// refs/cites, URLs). Same rule as the engine's body word count.
pub fn count_words(text: &str) -> u32 {
    let root = typst_syntax::parse(text);
    let mut prose = String::with_capacity(text.len() / 2);
    text::collect_prose(&root, &mut prose);
    prose.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as u32
}

/// `@key` references / citations (also `#cite(<key>)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub key: String,
    /// Byte range of `@key` (including the `@`) or of `<key>` inside `#cite`.
    pub range: Range<usize>,
}

pub fn references(text: &str) -> Vec<Reference> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    walk(&LinkedNode::new(&root), &mut |node| {
        match node.kind() {
            SyntaxKind::Ref => {
                if let (Some(r), Some(marker)) =
                    (node.cast::<ast::Ref>(), node.children().find(|c| c.kind() == SyntaxKind::RefMarker))
                {
                    out.push(Reference { key: r.target().to_string(), range: marker.range() });
                }
                // The supplement `[…]` may contain more refs.
                true
            }
            SyntaxKind::FuncCall => {
                let callee = node.children().next();
                let is_cite = callee
                    .as_ref()
                    .is_some_and(|c| c.kind() == SyntaxKind::Ident && matches!(c.leaf_text().as_str(), "cite" | "ref"));
                if is_cite && let Some(args) = node.children().find(|c| c.kind() == SyntaxKind::Args) {
                    for arg in args.children() {
                        if arg.kind() == SyntaxKind::Label
                            && let Some(l) = arg.cast::<ast::Label>()
                        {
                            out.push(Reference { key: l.get().to_string(), range: arg.range() });
                        }
                    }
                }
                true
            }
            _ => true,
        }
    });
    out
}

/// A citation-like reference found by [`scan_citations`]. Label refs (`@fig:x`) look the
/// same as citations; callers tell them apart by the keys they know (library, refs.bib,
/// [`labels`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub key: String,
    /// Byte range of the key text only (without `@`, `<>` or quotes): what a rename replaces.
    pub key_range: Range<usize>,
    /// 1-based line of the citation.
    pub line: u32,
    pub form: CiteForm,
    /// Byte range of the page text (`p. 4` in `@key[p. 4]`, the supplement of
    /// `#cite(…, supplement: [p. 4])`), trimmed; `None` when there is no supplement.
    pub page_range: Option<Range<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiteForm {
    /// `@key` / `@key[…]`.
    At,
    /// `#cite(<key>)`.
    Label,
    /// `#cite(label("key"))`.
    LabelCall,
}

/// Every `@key`, `@key[…]`, `#cite(<key>)` and `#cite(label("key"))` of a file with
/// line numbers (fast syntax scan, no engine), in source order.
pub fn scan_citations(text: &str) -> Vec<Citation> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    let mut lines = LineIndex::new(text);
    walk(&LinkedNode::new(&root), &mut |node| {
        match node.kind() {
            SyntaxKind::Ref => {
                if let (Some(r), Some(marker)) =
                    (node.cast::<ast::Ref>(), node.children().find(|c| c.kind() == SyntaxKind::RefMarker))
                {
                    let key = r.target().to_string();
                    let range = marker.range();
                    let page_range = node
                        .children()
                        .find(|c| c.kind() == SyntaxKind::ContentBlock)
                        .and_then(|block| content_text_range(text, block.range()));
                    // `@key`: the key follows the `@`.
                    let start = range.start + 1;
                    out.push(Citation {
                        key_range: start..start + key.len(),
                        line: lines.line(range.start),
                        key,
                        form: CiteForm::At,
                        page_range,
                    });
                }
                true
            }
            SyntaxKind::FuncCall => {
                let is_cite = node
                    .children()
                    .next()
                    .is_some_and(|c| c.kind() == SyntaxKind::Ident && matches!(c.leaf_text().as_str(), "cite" | "ref"));
                if is_cite && let Some(args) = node.children().find(|c| c.kind() == SyntaxKind::Args) {
                    let callee = node.children().next().map(|c| c.leaf_text().to_string()).unwrap_or_default();
                    let supplement = (callee == "cite").then(|| supplement_range(text, &args)).flatten();
                    for arg in args.children() {
                        if let Some(mut c) = cite_arg(&arg, &mut lines) {
                            c.page_range = supplement.clone();
                            out.push(c);
                        }
                    }
                }
                true
            }
            _ => true,
        }
    });
    out
}

/// `<key>` or `label("key")` as an argument of `cite`.
fn cite_arg(arg: &LinkedNode, lines: &mut LineIndex) -> Option<Citation> {
    if arg.kind() == SyntaxKind::Label {
        let key = arg.cast::<ast::Label>()?.get().to_string();
        let r = arg.range();
        return Some(Citation {
            key_range: r.start + 1..r.start + 1 + key.len(),
            line: lines.line(r.start),
            key,
            form: CiteForm::Label,
            page_range: None,
        });
    }
    if arg.kind() != SyntaxKind::FuncCall
        || !arg.children().next().is_some_and(|c| c.kind() == SyntaxKind::Ident && c.leaf_text().as_str() == "label")
    {
        return None;
    }
    let inner = arg.children().find(|c| c.kind() == SyntaxKind::Args)?;
    let s = inner.children().find(|c| c.kind() == SyntaxKind::Str)?;
    let key = s.cast::<ast::Str>()?.get().to_string();
    let r = s.range();
    // Only plain string literals (no escapes) map 1:1 to source bytes.
    (r.len() == key.len() + 2).then(|| Citation {
        key_range: r.start + 1..r.end - 1,
        line: lines.line(r.start),
        key,
        form: CiteForm::LabelCall,
        page_range: None,
    })
}

/// Text inside a `[…]` content block, trimmed (byte range in `text`).
fn content_text_range(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let inner = range.start + 1..range.end.saturating_sub(1);
    if inner.start > inner.end || inner.end > text.len() {
        return None;
    }
    let slice = &text[inner.clone()];
    let lead = slice.len() - slice.trim_start().len();
    let trail = slice.len() - slice.trim_end().len();
    let start = inner.start + lead;
    let end = inner.end.saturating_sub(trail);
    (start < end).then_some(start..end)
}

/// The `supplement: [ … ]` argument of `#cite(…)`.
fn supplement_range(text: &str, args: &LinkedNode) -> Option<Range<usize>> {
    for arg in args.children() {
        if arg.kind() != SyntaxKind::Named {
            continue;
        }
        let is_supplement =
            arg.children().find(|c| c.kind() == SyntaxKind::Ident).is_some_and(|c| c.leaf_text() == "supplement");
        if !is_supplement {
            continue;
        }
        let block = arg.children().find(|c| c.kind() == SyntaxKind::ContentBlock)?;
        return content_text_range(text, block.range());
    }
    None
}

/// Edits that rename every citation of `old` to `new` (AST-aware: `@old` in prose and
/// supplements, `#cite(<old>)`, `#cite(label("old"))`; never text in strings, raw
/// blocks or comments). `@old[p. 4]` keeps its supplement.
pub fn rename_citations(text: &str, old: &str, new: &str) -> Vec<Edit> {
    if old == new {
        return Vec::new();
    }
    scan_citations(text)
        .into_iter()
        .filter(|c| c.key == old)
        .map(|c| match c.form {
            // `escape_string` adds the quotes: replace the whole literal.
            CiteForm::LabelCall => Edit { range: c.key_range.start - 1..c.key_range.end + 1, text: escape_string(new) },
            // `@key` cannot end in `.`/`:` (Typst stops the ref there): write `#cite(<key>)`.
            CiteForm::At if new.ends_with(['.', ':']) => {
                Edit { range: c.key_range.start - 1..c.key_range.end, text: format!("#cite(<{new}>)") }
            }
            _ => Edit { range: c.key_range, text: new.to_string() },
        })
        .collect()
}

/// Byte offset → 1-based line, for (mostly) increasing offsets.
struct LineIndex<'a> {
    text: &'a str,
    pos: usize,
    line: u32,
}

impl<'a> LineIndex<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, pos: 0, line: 1 }
    }

    fn line(&mut self, offset: usize) -> u32 {
        let offset = offset.min(self.text.len());
        if offset < self.pos {
            self.pos = 0;
            self.line = 1;
        }
        self.line += self.text.as_bytes()[self.pos..offset].iter().filter(|&&b| b == b'\n').count() as u32;
        self.pos = offset;
        self.line
    }
}

/// `<label>` definitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelDef {
    pub name: String,
    pub range: Range<usize>,
}

pub fn labels(text: &str) -> Vec<LabelDef> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    walk(&LinkedNode::new(&root), &mut |node| {
        // In markup a label attaches to the preceding element (a definition);
        // in code `<x>` is a label *value* (e.g. `cite(<x>)`).
        if node.kind() == SyntaxKind::Label
            && node.parent_kind() == Some(SyntaxKind::Markup)
            && let Some(l) = node.cast::<ast::Label>()
        {
            out.push(LabelDef { name: l.get().to_string(), range: node.range() });
        }
        true
    });
    out
}

/// `#include "path"` statements of the entry file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include {
    /// The string literal's value (`chapters/03-retrieval.typ`).
    pub path: String,
    /// Byte range of the whole `#include "…"` line (incl. trailing newline).
    pub range: Range<usize>,
}

/// An include with the extra ranges the edit functions need.
struct IncludeSite {
    path: String,
    /// Whole line incl. indentation and trailing newline (when the line holds
    /// only this include, optionally followed by a comment).
    line: Range<usize>,
    /// What moves on reorder: `#include "…"` plus a trailing same-line comment,
    /// without indentation and newline.
    item: Range<usize>,
    /// The string literal (with quotes).
    literal: Range<usize>,
}

fn include_sites(main: &str) -> Vec<IncludeSite> {
    let root = typst_syntax::parse(main);
    let mut out = Vec::new();
    walk(&LinkedNode::new(&root), &mut |node| {
        if node.kind() != SyntaxKind::ModuleInclude {
            return true;
        }
        let Some(inc) = node.cast::<ast::ModuleInclude>() else { return false };
        let ast::Expr::Str(s) = inc.source() else { return false };
        let Some(literal) = node.children().find(|c| c.kind() == SyntaxKind::Str).map(|c| c.range()) else {
            return false;
        };
        // Include the `#` that embeds the expression in markup.
        let start = match node.prev_sibling_with_trivia() {
            Some(prev) if prev.kind() == SyntaxKind::Hash => prev.offset(),
            _ => node.offset(),
        };
        let end = node.range().end;
        let line_start = main[..start].rfind('\n').map_or(0, |i| i + 1);
        let only_ws_before = main[line_start..start].trim().is_empty();
        let rest_end = main[end..].find('\n').map_or(main.len(), |i| end + i);
        let rest = main[end..rest_end].trim();
        let rest_ok = rest.is_empty() || (rest.starts_with("//") && !rest[2..].contains("*/"));
        let (line, item) = if only_ws_before && rest_ok {
            let item_end = if rest.is_empty() { end } else { end + main[end..rest_end].trim_end().len() };
            let line_end = if rest_end < main.len() { rest_end + 1 } else { rest_end };
            (line_start..line_end, start..item_end)
        } else {
            (start..end, start..end)
        };
        out.push(IncludeSite { path: s.get().to_string(), line, item, literal });
        false
    });
    out
}

pub fn includes(main: &str) -> Vec<Include> {
    include_sites(main).into_iter().map(|s| Include { path: s.path, range: s.line }).collect()
}

fn include_stmt(path: &str) -> String {
    format!("#include {}", escape_string(path))
}

/// Indentation (leading spaces/tabs) of the line containing `offset`.
fn indent_at(text: &str, offset: usize) -> &str {
    let ls = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[ls..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Insert `#include "path"` after the include of `after` (or after the last
/// include when `None` / not found; before `#bibliography` if there is no include).
pub fn add_include(main: &str, path: &str, after: Option<&str>) -> Vec<Edit> {
    let sites = include_sites(main);
    let anchor = after.and_then(|a| sites.iter().find(|s| s.path == a)).or(sites.last());
    if let Some(site) = anchor {
        let indent = indent_at(main, site.item.start);
        let stmt = include_stmt(path);
        let at = site.line.end;
        let text = if main[..at].ends_with('\n') { format!("{indent}{stmt}\n") } else { format!("\n{indent}{stmt}") };
        return vec![Edit { range: at..at, text }];
    }
    let stmt = include_stmt(path);
    if let Some(bib) = bibliography_start(main) {
        let line_start = main[..bib].rfind('\n').map_or(0, |i| i + 1);
        if main[line_start..bib].trim().is_empty() {
            let indent = &main[line_start..bib];
            return vec![Edit { range: line_start..line_start, text: format!("{indent}{stmt}\n\n") }];
        }
        return vec![Edit { range: bib..bib, text: format!("{stmt} ") }];
    }
    // Append at the end of the file.
    let at = main.len();
    let text = if main.is_empty() || main.ends_with('\n') { format!("{stmt}\n") } else { format!("\n{stmt}\n") };
    vec![Edit { range: at..at, text }]
}

/// Offset of the `#` of the first markup-level `#bibliography(…)` call.
fn bibliography_start(main: &str) -> Option<usize> {
    let root = typst_syntax::parse(main);
    let mut found = None;
    walk(&LinkedNode::new(&root), &mut |node| {
        if found.is_some() {
            return false;
        }
        if node.kind() == SyntaxKind::FuncCall
            && node.children().next().is_some_and(|c| c.kind() == SyntaxKind::Ident && c.leaf_text() == "bibliography")
        {
            found = Some(match node.prev_sibling_with_trivia() {
                Some(prev) if prev.kind() == SyntaxKind::Hash => prev.offset(),
                _ => node.offset(),
            });
            return false;
        }
        true
    });
    found
}

pub fn remove_include(main: &str, path: &str) -> Vec<Edit> {
    include_sites(main)
        .into_iter()
        .filter(|s| s.path == path)
        .map(|s| Edit { range: s.line, text: String::new() })
        .collect()
}

pub fn rename_include(main: &str, from: &str, to: &str) -> Vec<Edit> {
    include_sites(main)
        .into_iter()
        .filter(|s| s.path == from)
        .map(|s| Edit { range: s.literal, text: escape_string(to) })
        .collect()
}

/// Reorder the include lines to `order` (paths not listed keep their relative order at the end).
pub fn reorder_includes(main: &str, order: &[&str]) -> Vec<Edit> {
    let sites = include_sites(main);
    let mut remaining: Vec<usize> = (0..sites.len()).collect();
    let mut wanted: Vec<usize> = Vec::with_capacity(sites.len());
    for p in order {
        if let Some(pos) = remaining.iter().position(|&i| sites[i].path == *p) {
            wanted.push(remaining.remove(pos));
        }
    }
    wanted.extend(remaining);
    sites
        .iter()
        .zip(wanted)
        .filter(|(slot, src)| main[slot.item.clone()] != main[sites[*src].item.clone()])
        .map(|(slot, src)| Edit { range: slot.item.clone(), text: main[sites[src].item.clone()].to_string() })
        .collect()
}

/// Replace the body of the first level-1 heading (keeps label and formatting).
pub fn rename_first_heading(text: &str, title: &str, level: u8) -> Vec<Edit> {
    let Some(h) = headings(text).into_iter().find(|h| h.level == level) else {
        return Vec::new();
    };
    let mut new = escape_markup(title.trim());
    // `= <label>` has no space after the marker; keep one between marker and body.
    if h.body_range.is_empty() && !text[..h.body_range.start].ends_with(' ') {
        new.insert(0, ' ');
    }
    if text[h.body_range.clone()] == new {
        return Vec::new();
    }
    vec![Edit { range: h.body_range, text: new }]
}

#[cfg(test)]
mod tests;
