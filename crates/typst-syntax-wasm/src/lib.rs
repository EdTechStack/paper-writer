//! wasm-bindgen wrapper around typst-syntax for editor highlighting (Issue 2 §2.1).
//!
//! [`Tree`] keeps an incrementally reparsed `Source`; the editor asks for
//! highlights of the visible range only. All offsets here are **bytes** (UTF-8);
//! the TS wrapper (`ui/src/features/write/syntax/`) converts to UTF-16 using
//! [`Tree::utf16_to_byte`] / [`Tree::byte_to_utf16`].
//!
//! Host builds compile the plain Rust API (tested natively); the wasm-bindgen
//! exports live in `bindings` and only exist on `wasm32`.

use std::ops::Range;

use typst_syntax::{LinkedNode, Side, Source, SyntaxKind, Tag};

#[cfg(target_arch = "wasm32")]
mod bindings;

/// Highlight tag ids (`Tag as u32`, i.e. the index in [`Tag::LIST`]). The TS
/// side mirrors this list in `tags.ts`.
pub fn tag_id(tag: Tag) -> u32 {
    tag as u32
}

/// An incrementally maintained syntax tree.
pub struct Tree {
    source: Source,
}

impl Tree {
    pub fn new(text: &str) -> Self {
        Self { source: Source::detached(text) }
    }

    pub fn text(&self) -> &str {
        self.source.text()
    }

    pub fn len(&self) -> usize {
        self.source.text().len()
    }

    pub fn is_empty(&self) -> bool {
        self.source.text().is_empty()
    }

    fn clamp(&self, b: usize) -> usize {
        self.source.text().floor_char_boundary(b.min(self.len()))
    }

    /// Replace `from..to` (bytes) with `insert`; reparses incrementally.
    /// Returns the byte range of the new text that was reparsed.
    pub fn edit(&mut self, from: usize, to: usize, insert: &str) -> Range<usize> {
        let from = self.clamp(from);
        let to = self.clamp(to).max(from);
        self.source.edit(from..to, insert)
    }

    /// Replace the whole text (diffs internally, keeps unchanged subtrees).
    pub fn replace(&mut self, text: &str) {
        self.source.replace(text);
    }

    pub fn utf16_to_byte(&self, utf16: usize) -> usize {
        let lines = self.source.lines();
        lines.utf16_to_byte(utf16.min(lines.len_utf16())).unwrap_or(self.len())
    }

    pub fn byte_to_utf16(&self, byte: usize) -> usize {
        let lines = self.source.lines();
        lines.byte_to_utf16(self.clamp(byte)).unwrap_or_else(|| lines.len_utf16())
    }

    /// True when a caret at `byte` sits in prose (Issue 11 §4): markup text
    /// that is not code, raw, math, a comment, string, heading, label, ref or
    /// the value of a named argument (`title: […]`). A content block of a
    /// function call (`#footnote[…]`) is prose.
    pub fn prose_at(&self, byte: usize) -> bool {
        let root = LinkedNode::new(self.source.root());
        let byte = byte.min(self.len());
        // The leaf just before the caret; at the very start the root is markup.
        let Some(mut node) = (if byte == 0 { None } else { root.leaf_at(byte, Side::Before) }) else {
            return true;
        };
        let mut in_content = false;
        loop {
            let kind = node.kind();
            if matches!(
                kind,
                SyntaxKind::LineComment
                    | SyntaxKind::BlockComment
                    | SyntaxKind::Raw
                    | SyntaxKind::Equation
                    | SyntaxKind::Math
                    | SyntaxKind::MathText
                    | SyntaxKind::MathIdent
                    | SyntaxKind::MathFieldAccess
                    | SyntaxKind::MathShorthand
                    | SyntaxKind::MathAlignPoint
                    | SyntaxKind::MathCall
                    | SyntaxKind::MathArgs
                    | SyntaxKind::MathDelimited
                    | SyntaxKind::MathAttach
                    | SyntaxKind::MathPrimes
                    | SyntaxKind::MathFrac
                    | SyntaxKind::MathRoot
                    | SyntaxKind::Str
                    | SyntaxKind::Label
                    | SyntaxKind::Ref
                    | SyntaxKind::RefMarker
                    | SyntaxKind::Heading
                    | SyntaxKind::HeadingMarker
                    | SyntaxKind::Named
            ) {
                return false;
            }
            if kind == SyntaxKind::ContentBlock {
                in_content = true;
            } else if !in_content
                && matches!(
                    kind,
                    SyntaxKind::CodeBlock
                        | SyntaxKind::FuncCall
                        | SyntaxKind::Args
                        | SyntaxKind::Spread
                        | SyntaxKind::Closure
                        | SyntaxKind::Params
                        | SyntaxKind::LetBinding
                        | SyntaxKind::SetRule
                        | SyntaxKind::ShowRule
                        | SyntaxKind::Contextual
                        | SyntaxKind::Conditional
                        | SyntaxKind::WhileLoop
                        | SyntaxKind::ForLoop
                        | SyntaxKind::ModuleImport
                        | SyntaxKind::ImportItems
                        | SyntaxKind::ImportItemPath
                        | SyntaxKind::RenamedImportItem
                        | SyntaxKind::ModuleInclude
                        | SyntaxKind::LoopBreak
                        | SyntaxKind::LoopContinue
                        | SyntaxKind::FuncReturn
                        | SyntaxKind::Ident
                        | SyntaxKind::Bool
                        | SyntaxKind::Int
                        | SyntaxKind::Float
                        | SyntaxKind::Numeric
                        | SyntaxKind::Parenthesized
                        | SyntaxKind::Array
                        | SyntaxKind::Dict
                        | SyntaxKind::Keyed
                        | SyntaxKind::Unary
                        | SyntaxKind::Binary
                        | SyntaxKind::FieldAccess
                        | SyntaxKind::Hash
                        | SyntaxKind::Code
                )
            {
                return false;
            }
            match node.parent() {
                Some(p) => node = p.clone(),
                None => break,
            }
        }
        true
    }

    /// `[start, end, tag]*` (bytes) for every highlighted node intersecting
    /// `from..to`, in pre-order: an outer node (heading, strong, raw, …) comes
    /// before the nodes nested in it, so spans may nest but never cross.
    pub fn highlight(&self, from: usize, to: usize) -> Vec<u32> {
        let mut out = Vec::new();
        let root = LinkedNode::new(self.source.root());
        highlight_rec(&root, from..to.max(from), false, &mut out);
        out
    }

    /// `[from, to]*` (bytes) foldable ranges, sorted by `from`: heading
    /// sections (from the end of the heading line to the end of its section)
    /// and multi-line blocks (`[…]`, `{…}`, `(…)`, raw blocks, block comments),
    /// from after the opening to before the closing delimiter.
    pub fn fold_ranges(&self) -> Vec<u32> {
        let text = self.text();
        let mut ranges: Vec<(usize, usize)> = Vec::new();

        let hs = typst_tools::headings_of(self.source.root(), text);
        for (i, h) in hs.iter().enumerate() {
            let from = line_end(text, h.range.end);
            let section_end =
                hs[i + 1..].iter().find(|n| n.level <= h.level).map_or(text.len(), |n| line_start(text, n.range.start));
            let to = from + text[from..section_end.max(from)].trim_end().len();
            if to > from {
                ranges.push((from, to));
            }
        }

        let root = LinkedNode::new(self.source.root());
        block_folds(&root, text, &mut ranges);
        ranges.sort_unstable();
        ranges.dedup();
        ranges.into_iter().flat_map(|(a, b)| [a as u32, b as u32]).collect()
    }

    /// Markup headings as JSON: `[{"level":1,"text":"…","label":"…"|null,
    /// "start":0,"end":12,"bodyStart":2,"bodyEnd":12,"line":0}, …]` (bytes).
    pub fn outline_json(&self) -> String {
        let text = self.text();
        let mut out = String::from("[");
        for (i, h) in typst_tools::headings_of(self.source.root(), text).iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"level\":{},\"text\":{},\"label\":{},\"start\":{},\"end\":{},\"bodyStart\":{},\"bodyEnd\":{},\"line\":{}}}",
                h.level,
                json_str(&h.text),
                h.label.as_deref().map_or_else(|| "null".to_string(), json_str),
                h.range.start,
                h.range.end,
                h.body_range.start,
                h.body_range.end,
                h.line,
            ));
        }
        out.push(']');
        out
    }
}

/// Math renders in the text color: inside an equation only the `$`
/// delimiters are tagged (overview §7.1).
fn highlight_rec(node: &LinkedNode, win: Range<usize>, in_math: bool, out: &mut Vec<u32>) {
    let r = node.range();
    // Touching the window counts (zero-length windows still see their node).
    if r.end < win.start || r.start > win.end {
        return;
    }
    if !r.is_empty()
        && let Some(tag) = typst_syntax::highlight(node)
        && (!in_math || tag == Tag::MathDelimiter)
    {
        out.extend([r.start as u32, r.end as u32, tag_id(tag)]);
    }
    let in_math = in_math || node.kind() == SyntaxKind::Equation;
    for child in node.children() {
        highlight_rec(&child, win.clone(), in_math, out);
    }
}

fn block_folds(node: &LinkedNode, text: &str, out: &mut Vec<(usize, usize)>) {
    let r = node.range();
    let multiline = || text[r.clone()].contains('\n');
    match node.kind() {
        SyntaxKind::ContentBlock
        | SyntaxKind::CodeBlock
        | SyntaxKind::Args
        | SyntaxKind::Array
        | SyntaxKind::Dict
        | SyntaxKind::Params
        | SyntaxKind::Parenthesized => {
            let closed = node.children().next_back().is_some_and(|c| {
                matches!(c.kind(), SyntaxKind::RightBracket | SyntaxKind::RightBrace | SyntaxKind::RightParen)
            });
            let opens = node.children().next().is_some_and(|c| {
                matches!(c.kind(), SyntaxKind::LeftBracket | SyntaxKind::LeftBrace | SyntaxKind::LeftParen)
            });
            if closed && opens && multiline() {
                out.push((r.start + 1, r.end - 1));
            }
        }
        SyntaxKind::Raw if multiline() => {
            let delim = node.children().next_back().filter(|c| c.kind() == SyntaxKind::RawDelim).map_or(0, |c| c.len());
            let from = line_end(text, r.start);
            if r.end - delim > from {
                out.push((from, r.end - delim));
            }
            return;
        }
        SyntaxKind::BlockComment if multiline() && r.len() >= 4 => {
            out.push((r.start + 2, r.end - 2));
            return;
        }
        _ => {}
    }
    for child in node.children() {
        block_folds(&child, text, out);
    }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests;
