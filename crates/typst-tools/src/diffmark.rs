//! Diff markup for the rendered diff and the Supervisor review export (Issue 4 §2.3).
//!
//! [`mark`] rebuilds the **target** source of one file with its changes against
//! the base wrapped in the helpers of [`TW_DIFF_TYP`]:
//! - inserted words `#tw-ins[…]`, deleted words re-inserted as `#tw-del[…]` (plain
//!   text, so a deleted citation or label can't break the build),
//! - new or changed tables/figures/equations/code `#tw-changed[…]`,
//! - removed ones `#tw-removed-block("Table removed: …")`.
//!
//! Every wrapper carries a `<tw-change-N>` label (document order, numbering starts at
//! `first`) so the engine can report where it ended up (`MarkerKind::Change`).
//!
//! Robustness rules: blocks are matched with an LCS on their normalized text, words
//! are diffed only inside markup; function calls, strings, math and raw text are
//! atoms (never split); `#let`/`#set`/`#show`/`#import` are never wrapped (scoping);
//! anything structurally unusual marks the whole block instead.

use std::ops::Range;

use similar::{Algorithm, DiffOp, capture_diff_slices};
use typst_syntax::{LinkedNode, SyntaxKind, ast};

use crate::text::escape_markup;

/// Helper module defining `tw-ins`, `tw-del`, `tw-changed`, `tw-removed-block`.
pub const TW_DIFF_TYP: &str = include_str!("tw-diff.typ");
/// Where the helper lives in the diff World (project-root relative).
pub const TW_DIFF_PATH: &str = "tw-diff.typ";
/// Prepended to every marked file that has changes.
pub const IMPORT_LINE: &str = "#import \"/tw-diff.typ\": tw-ins, tw-del, tw-changed, tw-removed-block\n";
/// Label prefix of the change markers (`<tw-change-3>`).
pub const CHANGE_LABEL: &str = "tw-change-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Insert,
    Delete,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Number in the `<tw-change-N>` label.
    pub n: u32,
    pub kind: ChangeKind,
    /// 1-based line in the **target** source where the change starts.
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    /// Target source with marks (unchanged target when there are no changes).
    pub source: String,
    pub changes: Vec<Change>,
}

/// Mark the changes of `target` against `base` (empty `base` = new file: everything
/// is inserted). Change numbers start at `first`.
pub fn mark(base: &str, target: &str, first: u32) -> Marked {
    if base == target {
        return Marked { source: target.to_string(), changes: Vec::new() };
    }
    let base_root = typst_syntax::parse(base);
    let target_root = typst_syntax::parse(target);
    let old = blocks(&LinkedNode::new(&base_root), base);
    let new = blocks(&LinkedNode::new(&target_root), target);

    let old_keys: Vec<String> = old.iter().map(Block::key).collect();
    let new_keys: Vec<String> = new.iter().map(Block::key).collect();
    let mut edits: Vec<MarkEdit> = Vec::new();
    let mut pending_removed: Vec<usize> = Vec::new();

    let flush_removed = |pending: &mut Vec<usize>, at: usize, edits: &mut Vec<MarkEdit>| {
        if pending.is_empty() {
            return;
        }
        let mut parts = Vec::new();
        let at_end = at >= target.len();
        if at_end {
            parts.push(Part::Lit(if target.ends_with('\n') { "\n".into() } else { "\n\n".into() }));
        }
        for &i in pending.iter() {
            if let Some(p) = removed_part(&old[i], base) {
                parts.push(p);
                parts.push(Part::Lit("\n\n".into()));
            }
        }
        pending.clear();
        if parts.iter().any(|p| matches!(p, Part::Mark { .. })) {
            edits.push(MarkEdit { range: at..at, parts });
        }
    };

    for op in capture_diff_slices(Algorithm::Myers, &old_keys, &new_keys) {
        match op {
            DiffOp::Equal { new_index, len, .. } => {
                if len > 0 {
                    flush_removed(&mut pending_removed, new[new_index].range.start, &mut edits);
                }
            }
            DiffOp::Delete { old_index, old_len, .. } => {
                pending_removed.extend(old_index..old_index + old_len);
            }
            DiffOp::Insert { new_index, new_len, .. } => {
                for nb in &new[new_index..new_index + new_len] {
                    flush_removed(&mut pending_removed, nb.range.start, &mut edits);
                    edits.extend(changed_block(None, nb, base, target));
                }
            }
            DiffOp::Replace { old_index, old_len, new_index, new_len } => {
                let olds: Vec<usize> = (old_index..old_index + old_len).collect();
                let mut next_old = 0;
                for nb in &new[new_index..new_index + new_len] {
                    // Pair with the first compatible, similar old block (in order).
                    let found = olds[next_old..]
                        .iter()
                        .position(|&oi| old[oi].pairs_with(nb, base, target))
                        .map(|p| next_old + p);
                    match found {
                        Some(p) => {
                            pending_removed.extend(olds[next_old..p].iter().copied());
                            flush_removed(&mut pending_removed, nb.range.start, &mut edits);
                            edits.extend(changed_block(Some(&old[olds[p]]), nb, base, target));
                            next_old = p + 1;
                        }
                        None => {
                            flush_removed(&mut pending_removed, nb.range.start, &mut edits);
                            edits.extend(changed_block(None, nb, base, target));
                        }
                    }
                }
                pending_removed.extend(olds[next_old..].iter().copied());
            }
        }
    }
    flush_removed(&mut pending_removed, target.len(), &mut edits);
    render(target, edits, first)
}

/// Number marks in document order and apply. One number per **change block** (one
/// paragraph/heading/list item/table): a replaced phrase is one change even though it
/// renders as a deletion and an insertion, so "Change k of n" navigates between changed
/// blocks, not between the two halves of every replacement.
fn render(target: &str, mut edits: Vec<MarkEdit>, first: u32) -> Marked {
    edits.sort_by_key(|e| (e.range.start, e.range.end));
    let mut out = String::with_capacity(target.len() + edits.len() * 48 + IMPORT_LINE.len());
    let mut changes = Vec::new();
    let mut n = first;
    let mut pos = 0;
    for e in &edits {
        if e.range.start < pos {
            // Overlap (shouldn't happen): keep the earlier edit.
            continue;
        }
        out.push_str(&target[pos..e.range.start]);
        let line = 1 + target[..e.range.start].matches('\n').count() as u32;
        // Only changes that actually have a mark consume a number.
        let mut mark = None;
        for part in &e.parts {
            match part {
                Part::Lit(s) => out.push_str(s),
                Part::Mark { kind, content } => {
                    // The label sits on a metadata *inside* the wrapper: a label after
                    // the call could merge with a following label (`= Title <ch:x>`
                    // hoists trailing labels onto the heading).
                    let anchor = format!("#metadata({n})<{CHANGE_LABEL}{n}>");
                    let call = match kind {
                        ChangeKind::Insert => format!("#tw-ins[{anchor}{content}]"),
                        ChangeKind::Delete => format!("#tw-del[{anchor}{content}]"),
                        ChangeKind::Changed => {
                            // List/enum/term items and headings need to start a line.
                            let nl = if content.starts_with(['-', '+', '/', '='])
                                || content.starts_with(|c: char| c.is_ascii_digit())
                            {
                                "\n"
                            } else {
                                ""
                            };
                            format!("#tw-changed[{anchor}{nl}{content}]")
                        }
                        ChangeKind::Removed => format!("#tw-removed-block({content})<{CHANGE_LABEL}{n}>"),
                    };
                    out.push_str(&call);
                    // A block with both a deletion and an insertion is "changed".
                    mark = Some(match (mark, kind) {
                        (None, k) => *k,
                        (Some(ChangeKind::Delete), ChangeKind::Insert)
                        | (Some(ChangeKind::Insert), ChangeKind::Delete) => ChangeKind::Changed,
                        (Some(existing), _) => existing,
                    });
                }
            }
        }
        if let Some(kind) = mark {
            changes.push(Change { n, kind, line });
            n += 1;
        }
        pos = e.range.end;
    }
    out.push_str(&target[pos..]);
    if changes.is_empty() {
        return Marked { source: target.to_string(), changes };
    }
    out.insert_str(0, IMPORT_LINE);
    Marked { source: out, changes }
}

#[derive(Debug, Clone)]
enum Part {
    Lit(String),
    /// `content`: markup for ins/del/changed, a string literal for removed.
    Mark {
        kind: ChangeKind,
        content: String,
    },
}

#[derive(Debug, Clone)]
struct MarkEdit {
    range: Range<usize>,
    parts: Vec<Part>,
}

// ---------------------------------------------------------------------------------
// Blocks

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Para,
    Heading(usize),
    ListItem,
    EnumItem,
    TermItem,
    /// Visible code (`#figure(…)`, `#table(…)`, `#image(…)`, …).
    Code,
    /// Display equation on its own line(s).
    Math,
    /// Raw block on its own line(s).
    Raw,
    /// Invisible or scoping: comments, `#let`, `#set`, `#show`, `#import`, `#include`.
    Silent,
}

#[derive(Debug, Clone)]
struct Block {
    kind: BlockKind,
    /// Whole block incl. a trailing same-line label.
    range: Range<usize>,
    /// Markup body (paragraph: the whole block; heading/list items: the body).
    body: Option<Range<usize>>,
    norm: String,
}

impl Block {
    fn key(&self) -> String {
        format!("{:?}\u{1}{}", self.kind, self.norm)
    }

    /// Can `self` (base) be shown as a modification of `other` (target)?
    fn pairs_with(&self, other: &Block, _base: &str, _target: &str) -> bool {
        let same_kind = match (self.kind, other.kind) {
            (BlockKind::Heading(_), BlockKind::Heading(_)) => true,
            (a, b) => a == b,
        };
        if !same_kind || self.kind == BlockKind::Silent {
            return false;
        }
        match self.kind {
            // A figure/table/equation stays "the same block" when its label or callee matches.
            BlockKind::Code | BlockKind::Math | BlockKind::Raw => {
                let (a, b) = (block_label(&self.norm), block_label(&other.norm));
                if a.is_some() || b.is_some() {
                    return a == b;
                }
                callee(&self.norm) == callee(&other.norm) && similarity(&self.norm, &other.norm) >= 0.3
            }
            _ => similarity(&self.norm, &other.norm) >= 0.3,
        }
    }
}

fn similarity(a: &str, b: &str) -> f32 {
    similar::TextDiff::configure().algorithm(Algorithm::Myers).diff_words(a, b).ratio()
}

/// Trailing `<label>` of a normalized block.
fn block_label(norm: &str) -> Option<&str> {
    let t = norm.trim_end();
    if !t.ends_with('>') {
        return None;
    }
    let start = t.rfind('<')?;
    Some(&t[start..])
}

/// `#figure(` → `figure`.
fn callee(norm: &str) -> &str {
    let s = norm.trim_start_matches('#');
    let end = s.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.')).unwrap_or(s.len());
    &s[..end]
}

fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Is `range` alone on its line(s)? (Only whitespace before; whitespace or a line
/// comment after.)
fn alone_on_line(text: &str, range: &Range<usize>) -> bool {
    let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..range.start];
    let line_end = text[range.end..].find('\n').map_or(text.len(), |i| range.end + i);
    let after = text[range.end..line_end].trim();
    before.trim().is_empty() && (after.is_empty() || after.starts_with("//"))
}

/// Extend `end` over `<space><label>` on the same line.
fn with_trailing_label(kids: &[LinkedNode], mut i: usize, mut end: usize) -> (usize, usize) {
    // i = index of the last node of the block.
    let mut j = i + 1;
    if j < kids.len() && kids[j].kind() == SyntaxKind::Space && !kids[j].leaf_text().contains('\n') {
        j += 1;
    }
    if j < kids.len() && kids[j].kind() == SyntaxKind::Label {
        end = kids[j].range().end;
        i = j;
    }
    (i, end)
}

/// Split a file's top-level markup into blocks.
fn blocks(root: &LinkedNode, text: &str) -> Vec<Block> {
    let kids: Vec<LinkedNode> = root.children().collect();
    let mut out = Vec::new();
    let mut para: Option<Range<usize>> = None;
    let flush = |para: &mut Option<Range<usize>>, out: &mut Vec<Block>| {
        if let Some(r) = para.take() {
            out.push(Block {
                kind: BlockKind::Para,
                body: Some(r.clone()),
                norm: normalize(&text[r.clone()]),
                range: r,
            });
        }
    };
    let push = |out: &mut Vec<Block>, kind: BlockKind, range: Range<usize>, body: Option<Range<usize>>| {
        out.push(Block { kind, norm: normalize(&text[range.clone()]), range, body });
    };
    let mut i = 0;
    while i < kids.len() {
        let k = &kids[i];
        match k.kind() {
            SyntaxKind::Parbreak => flush(&mut para, &mut out),
            SyntaxKind::Space => {}
            SyntaxKind::LineComment | SyntaxKind::BlockComment if alone_on_line(text, &k.range()) => {
                flush(&mut para, &mut out);
                push(&mut out, BlockKind::Silent, k.range(), None);
            }
            SyntaxKind::Heading | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem => {
                flush(&mut para, &mut out);
                let kind = match k.kind() {
                    SyntaxKind::Heading => BlockKind::Heading(k.cast::<ast::Heading>().map_or(1, |h| h.depth().get())),
                    SyntaxKind::ListItem => BlockKind::ListItem,
                    SyntaxKind::EnumItem => BlockKind::EnumItem,
                    _ => BlockKind::TermItem,
                };
                let body = k.children().rfind(|c| c.kind() == SyntaxKind::Markup).map(|b| b.range());
                let (ni, end) = with_trailing_label(&kids, i, k.range().end);
                push(&mut out, kind, k.range().start..end, body);
                i = ni;
            }
            SyntaxKind::Hash if i + 1 < kids.len() => {
                let expr = &kids[i + 1];
                let range = k.offset()..expr.range().end;
                let (ni, end) = with_trailing_label(&kids, i + 1, range.end);
                let full = range.start..end;
                if alone_on_line(text, &full) {
                    flush(&mut para, &mut out);
                    let kind = if is_silent(expr.kind()) { BlockKind::Silent } else { BlockKind::Code };
                    push(&mut out, kind, full, None);
                } else {
                    para = Some(para.map_or(full.clone(), |p| p.start..end));
                }
                i = ni;
            }
            SyntaxKind::Equation | SyntaxKind::Raw => {
                let is_block = match k.kind() {
                    SyntaxKind::Equation => k.cast::<ast::Equation>().is_some_and(|e| e.block()),
                    _ => k.cast::<ast::Raw>().is_some_and(|r| r.block()),
                };
                let (ni, end) = with_trailing_label(&kids, i, k.range().end);
                let full = k.offset()..end;
                if is_block && alone_on_line(text, &full) {
                    flush(&mut para, &mut out);
                    let kind = if k.kind() == SyntaxKind::Equation { BlockKind::Math } else { BlockKind::Raw };
                    push(&mut out, kind, full, None);
                } else {
                    para = Some(para.map_or(full.clone(), |p| p.start..end));
                }
                i = ni;
            }
            _ => {
                let r = k.range();
                para = Some(para.map_or(r.clone(), |p| p.start..r.end));
            }
        }
        i += 1;
    }
    flush(&mut para, &mut out);
    out
}

fn is_silent(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::LetBinding
            | SyntaxKind::SetRule
            | SyntaxKind::ShowRule
            | SyntaxKind::ModuleImport
            | SyntaxKind::ModuleInclude
            | SyntaxKind::Conditional
            | SyntaxKind::ForLoop
            | SyntaxKind::WhileLoop
            | SyntaxKind::Contextual
    )
}

// ---------------------------------------------------------------------------------
// Changed / inserted / removed blocks

/// Marks for a target block that is new (`old == None`) or a modification of `old`.
fn changed_block(old: Option<&Block>, new: &Block, base: &str, target: &str) -> Vec<MarkEdit> {
    match new.kind {
        BlockKind::Silent => Vec::new(),
        BlockKind::Code | BlockKind::Math | BlockKind::Raw => vec![wrap_changed(new, target)],
        BlockKind::TermItem => vec![wrap_changed(new, target)],
        BlockKind::Para | BlockKind::Heading(_) | BlockKind::ListItem | BlockKind::EnumItem => {
            let Some(new_body) = new.body.clone() else { return vec![wrap_changed(new, target)] };
            let new_toks = tokens_in(target, &new_body);
            let old_toks = match old.and_then(|o| o.body.clone()) {
                Some(ob) => tokens_in(base, &ob),
                None => Some(Vec::new()),
            };
            match (old_toks, new_toks) {
                (Some(o), Some(n)) => vec![word_diff(&o, &n, base, target, new_body)],
                // Nested structure (sub-lists, paragraph breaks): mark the whole block.
                _ => vec![wrap_changed(new, target)],
            }
        }
    }
}

fn wrap_changed(block: &Block, target: &str) -> MarkEdit {
    let mut content = target[block.range.clone()].to_string();
    // A trailing line comment would swallow the closing bracket.
    if content.lines().last().is_some_and(|l| l.contains("//")) {
        content.push('\n');
    }
    MarkEdit { range: block.range.clone(), parts: vec![Part::Mark { kind: ChangeKind::Changed, content }] }
}

/// What a removed base block leaves behind in the target.
fn removed_part(block: &Block, base: &str) -> Option<Part> {
    let src = &base[block.range.clone()];
    match block.kind {
        BlockKind::Silent => None,
        BlockKind::Para | BlockKind::ListItem | BlockKind::EnumItem | BlockKind::TermItem | BlockKind::Heading(_) => {
            let body = block.body.clone().unwrap_or(block.range.clone());
            let toks = tokens_in(base, &body).unwrap_or_default();
            let mut plain = deleted_plain(&toks);
            if plain.is_empty() {
                plain = escape_markup(&normalize(&crate::plain_text(&typst_syntax::parse(&base[body]))));
            }
            if plain.is_empty() {
                return None;
            }
            let content = if matches!(block.kind, BlockKind::Heading(_)) {
                format!("*{plain}*")
            } else {
                guard_line_start(&plain)
            };
            Some(Part::Mark { kind: ChangeKind::Delete, content })
        }
        BlockKind::Code | BlockKind::Math | BlockKind::Raw => {
            Some(Part::Mark { kind: ChangeKind::Removed, content: crate::escape_string(&describe_removed(block, src)) })
        }
    }
}

/// "Table removed: Retrieval granularity by model." / "Equation removed" / …
fn describe_removed(block: &Block, src: &str) -> String {
    let what = match block.kind {
        BlockKind::Math => "Equation",
        BlockKind::Raw => "Code",
        _ => {
            let c = callee(src.trim_start());
            if c == "figure" {
                if src.contains("table(") {
                    "Table"
                } else if src.contains("raw(") || src.contains("```") {
                    "Listing"
                } else {
                    "Figure"
                }
            } else if c == "table" {
                "Table"
            } else if c == "image" {
                "Image"
            } else {
                "Block"
            }
        }
    };
    let caption = caption_of(src).map(|c| truncate(&c, 60));
    match caption {
        Some(c) if !c.is_empty() => format!("{what} removed: {c}"),
        _ => format!("{what} removed"),
    }
}

/// Plain text of the `caption: […]` argument of a figure.
pub(crate) fn caption_of(src: &str) -> Option<String> {
    let root = typst_syntax::parse(src);
    let mut found = None;
    walk(&LinkedNode::new(&root), &mut |n| {
        if found.is_some() {
            return false;
        }
        if n.kind() == SyntaxKind::Named
            && let Some(named) = n.cast::<ast::Named>()
            && named.name().as_str() == "caption"
        {
            let mut s = String::new();
            for c in n.children() {
                if c.kind() == SyntaxKind::ContentBlock {
                    s = crate::plain_text(c.get());
                } else if c.kind() == SyntaxKind::Str
                    && let Some(st) = c.cast::<ast::Str>()
                {
                    s = st.get().to_string();
                }
            }
            found = Some(s);
            return false;
        }
        true
    });
    found
}

fn walk<'a>(node: &LinkedNode<'a>, f: &mut impl FnMut(&LinkedNode<'a>) -> bool) {
    if !f(node) {
        return;
    }
    for child in node.children() {
        walk(&child, f);
    }
}

/// Shorten to `max` chars at a word boundary with "…".
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    if let Some(i) = out.rfind(' ')
        && i > max / 2
    {
        out.truncate(i);
    }
    out.trim_end_matches([' ', ',', ';', ':', '.']).to_string() + "…"
}

// ---------------------------------------------------------------------------------
// Tokens and the word diff

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokKind {
    Word,
    Space,
    /// Punctuation, quotes, escapes, shorthands.
    Punct,
    /// A whole node (strong, emph, ref, inline math/raw, code); may be wrapped.
    Atom,
    /// Must stay outside any wrapper (`#let`, labels after a space, line breaks,
    /// comments).
    Fixed,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    range: Range<usize>,
    /// Comparison key.
    norm: String,
    /// Plain text for deleted runs (already escaped markup).
    plain: String,
}

/// Tokens of the markup in `range` of `text` (re-parsed as markup); `None` when the
/// range holds block structure (paragraph breaks, nested list items, headings).
fn tokens_in(text: &str, range: &Range<usize>) -> Option<Vec<Tok>> {
    let src = &text[range.clone()];
    let root = typst_syntax::parse(src);
    let linked = LinkedNode::new(&root);
    let mut out: Vec<Tok> = Vec::new();
    let kids: Vec<LinkedNode> = linked.children().collect();
    let mut i = 0;
    while i < kids.len() {
        let k = &kids[i];
        let r = (range.start + k.range().start)..(range.start + k.range().end);
        match k.kind() {
            SyntaxKind::Text => split_text(k.leaf_text(), r.start, &mut out),
            SyntaxKind::Space => {
                if k.leaf_text().contains("\n\n") || k.leaf_text().matches('\n').count() > 1 {
                    return None;
                }
                out.push(Tok { kind: TokKind::Space, range: r, norm: " ".into(), plain: " ".into() });
            }
            SyntaxKind::Parbreak
            | SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem => return None,
            SyntaxKind::Label => {
                // Directly after an element: it belongs to it.
                match out.last_mut() {
                    Some(prev) if prev.range.end == r.start && prev.kind != TokKind::Space => {
                        prev.range.end = r.end;
                        prev.norm.push_str(k.leaf_text());
                        if prev.kind != TokKind::Fixed {
                            prev.kind = TokKind::Atom;
                        }
                    }
                    _ => out.push(Tok {
                        kind: TokKind::Fixed,
                        range: r,
                        norm: k.leaf_text().to_string(),
                        plain: String::new(),
                    }),
                }
            }
            SyntaxKind::Linebreak | SyntaxKind::LineComment | SyntaxKind::BlockComment => {
                out.push(Tok { kind: TokKind::Fixed, range: r, norm: k.leaf_text().to_string(), plain: " ".into() })
            }
            SyntaxKind::Hash if i + 1 < kids.len() => {
                let expr = &kids[i + 1];
                let full = r.start..(range.start + expr.range().end);
                let norm = text[full.clone()].to_string();
                let kind = if is_silent(expr.kind()) { TokKind::Fixed } else { TokKind::Atom };
                let plain = code_plain(&norm);
                out.push(Tok { kind, range: full, norm: normalize(&norm), plain });
                i += 1;
            }
            SyntaxKind::Escape | SyntaxKind::Shorthand | SyntaxKind::SmartQuote => {
                let src = k.leaf_text().to_string();
                let plain = match k.kind() {
                    SyntaxKind::Escape => src.clone(),
                    SyntaxKind::Shorthand => {
                        k.cast::<ast::Shorthand>().map_or(src.clone(), |s| escape_markup(&s.get().to_string()))
                    }
                    _ => src.clone(),
                };
                out.push(Tok { kind: TokKind::Punct, range: r, norm: src, plain });
            }
            SyntaxKind::Ref => {
                let key = k.cast::<ast::Ref>().map(|x| x.target().to_string()).unwrap_or_default();
                let norm = normalize(&text[r.clone()]);
                out.push(Tok { kind: TokKind::Atom, range: r, norm, plain: escape_markup(&format!("@{key}")) });
            }
            _ => {
                let src = text[r.clone()].to_string();
                let plain = escape_markup(&normalize(&crate::plain_text(k.get())));
                out.push(Tok { kind: TokKind::Atom, range: r, norm: normalize(&src), plain });
            }
        }
        i += 1;
    }
    Some(out)
}

/// Plain text of an inline code expression in a deleted run (citations stay readable).
fn code_plain(src: &str) -> String {
    let refs = crate::references(src);
    if refs.is_empty() {
        return String::new();
    }
    escape_markup(&refs.iter().map(|r| format!("@{}", r.key)).collect::<Vec<_>>().join(" "))
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// Split a markup `Text` leaf into words (letters/digits with inner `-`/`'`), spaces
/// and single punctuation characters.
fn split_text(s: &str, offset: usize, out: &mut Vec<Tok>) {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (start, c) = chars[i];
        let mut j = i + 1;
        let kind = if is_word_char(c) {
            while j < chars.len() {
                let cj = chars[j].1;
                let joiner = matches!(cj, '-' | '\'' | '’' | '.')
                    && j + 1 < chars.len()
                    && is_word_char(chars[j + 1].1)
                    && !(cj == '.' && !chars[j - 1].1.is_ascii_digit());
                if is_word_char(cj) || joiner {
                    j += 1;
                } else {
                    break;
                }
            }
            TokKind::Word
        } else if c.is_whitespace() {
            while j < chars.len() && chars[j].1.is_whitespace() {
                j += 1;
            }
            TokKind::Space
        } else {
            TokKind::Punct
        };
        let end = if j < chars.len() { chars[j].0 } else { s.len() };
        let src = &s[start..end];
        let (norm, plain) = match kind {
            TokKind::Space => (" ".to_string(), " ".to_string()),
            _ => (src.to_string(), escape_markup(src)),
        };
        out.push(Tok { kind, range: (offset + start)..(offset + end), norm, plain });
        i = j;
    }
}

#[derive(Debug, Clone)]
enum Seg {
    Equal(Range<usize>),
    /// Old token range, new token range.
    Change(Range<usize>, Range<usize>),
}

/// Word diff of one markup body: unchanged tokens verbatim, inserted runs wrapped,
/// deleted runs re-inserted as plain text before them.
fn word_diff(old: &[Tok], new: &[Tok], _base: &str, target: &str, body: Range<usize>) -> MarkEdit {
    let ok: Vec<&str> = old.iter().map(|t| t.norm.as_str()).collect();
    let nk: Vec<&str> = new.iter().map(|t| t.norm.as_str()).collect();
    let mut segs: Vec<Seg> = Vec::new();
    let push_change = |segs: &mut Vec<Seg>, o: Range<usize>, n: Range<usize>| {
        if let Some(Seg::Change(po, pn)) = segs.last_mut() {
            po.end = o.end.max(po.end);
            pn.end = n.end.max(pn.end);
            if po.start > o.start {
                po.start = o.start;
            }
            return;
        }
        segs.push(Seg::Change(o, n));
    };
    for op in capture_diff_slices(Algorithm::Myers, &ok, &nk) {
        match op {
            DiffOp::Equal { new_index, len, .. } => segs.push(Seg::Equal(new_index..new_index + len)),
            DiffOp::Delete { old_index, old_len, new_index } => {
                push_change(&mut segs, old_index..old_index + old_len, new_index..new_index)
            }
            DiffOp::Insert { old_index, new_index, new_len } => {
                push_change(&mut segs, old_index..old_index, new_index..new_index + new_len)
            }
            DiffOp::Replace { old_index, old_len, new_index, new_len } => {
                push_change(&mut segs, old_index..old_index + old_len, new_index..new_index + new_len)
            }
        }
    }
    let segs = absorb_small_equals(segs, old, new);

    let mut parts = Vec::new();
    let mut pos = body.start;
    for seg in segs {
        let Seg::Change(o, n) = seg else { continue };
        // Text before this change (unchanged).
        // A pure deletion goes where the next new token starts.
        let n_start = if n.start < new.len() { new[n.start].range.start } else { body.end };
        if n_start > pos {
            parts.push(Part::Lit(target[pos..n_start].to_string()));
            pos = n_start;
        }
        // Deleted words.
        let plain = deleted_plain(&old[o.clone()]);
        let deleted = !plain.is_empty();
        let inserted_has_words = new[n.clone()].iter().any(|t| t.kind != TokKind::Space);
        if deleted {
            // A deletion between a word and punctuation ("query[ and never again],")
            // keeps its leading space.
            let joined = pos > body.start && !target[..pos].ends_with(char::is_whitespace);
            if joined && old[o.start].kind == TokKind::Space {
                parts.push(Part::Lit(" ".into()));
            }
            // Keep a space between the struck and the inserted text.
            parts.push(Part::Mark { kind: ChangeKind::Delete, content: guard_line_start(&plain) });
            let before_insert = inserted_has_words && !new[n.start].norm.starts_with(' ');
            let before_word = !inserted_has_words
                && n.start < new.len()
                && new[n.start].kind != TokKind::Space
                && n.start > 0
                && new[n.start - 1].kind == TokKind::Space;
            if before_insert || before_word {
                parts.push(Part::Lit(" ".into()));
            }
        }
        // Inserted words: maximal runs of wrappable tokens, spaces at the edges outside.
        let mut run: Vec<&Tok> = Vec::new();
        let flush_run = |run: &mut Vec<&Tok>, parts: &mut Vec<Part>| {
            if run.is_empty() {
                return;
            }
            let first = run.iter().position(|t| t.kind != TokKind::Space);
            let last = run.iter().rposition(|t| t.kind != TokKind::Space);
            match (first, last) {
                (Some(f), Some(l)) => {
                    if f > 0 {
                        parts.push(Part::Lit(target[run[0].range.start..run[f].range.start].to_string()));
                    }
                    let content = target[run[f].range.start..run[l].range.end].to_string();
                    parts.push(Part::Mark { kind: ChangeKind::Insert, content: guard_line_start(&content) });
                    if l + 1 < run.len() {
                        parts.push(Part::Lit(target[run[l].range.end..run[run.len() - 1].range.end].to_string()));
                    }
                }
                _ => parts.push(Part::Lit(target[run[0].range.start..run[run.len() - 1].range.end].to_string())),
            }
            run.clear();
        };
        for t in &new[n.clone()] {
            if t.kind == TokKind::Fixed {
                flush_run(&mut run, &mut parts);
                parts.push(Part::Lit(target[t.range.clone()].to_string()));
            } else {
                run.push(t);
            }
        }
        flush_run(&mut run, &mut parts);
        if !n.is_empty() {
            pos = new[n.end - 1].range.end;
        }
    }
    if pos < body.end {
        parts.push(Part::Lit(target[pos..body.end].to_string()));
    }
    MarkEdit { range: body, parts }
}

/// Fold unchanged runs that are only spaces/punctuation or one short word between two
/// changes into the change, so the marks read as phrases ("~~how often~~ the
/// granularity at which", not word salad).
fn absorb_small_equals(segs: Vec<Seg>, old: &[Tok], new: &[Tok]) -> Vec<Seg> {
    let _ = old;
    let mut out: Vec<Seg> = Vec::new();
    let mut i = 0;
    while i < segs.len() {
        let absorb = match (&segs[i], out.last(), segs.get(i + 1)) {
            (Seg::Equal(r), Some(Seg::Change(..)), Some(Seg::Change(..))) => {
                let toks = &new[r.clone()];
                let words: Vec<&Tok> = toks.iter().filter(|t| t.kind != TokKind::Space).collect();
                words.iter().all(|t| t.kind != TokKind::Fixed)
                    && (words.is_empty()
                        || (words.len() == 1
                            && (words[0].kind == TokKind::Punct || words[0].norm.chars().count() <= 3)))
            }
            _ => false,
        };
        if absorb && let Seg::Equal(r) = &segs[i] {
            // The equal tokens become "deleted + inserted": old indices follow from the
            // previous change's old end (equal runs have the same length on both sides).
            let (Some(Seg::Change(po, pn)), Some(Seg::Change(no, nn))) = (out.pop(), segs.get(i + 1).cloned()) else {
                unreachable!()
            };
            let _ = r;
            out.push(Seg::Change(po.start..no.end, pn.start..nn.end));
            i += 2;
            continue;
        }
        out.push(segs[i].clone());
        i += 1;
    }
    out
}

/// Plain markup for deleted tokens (collapsed spaces, no labels/code).
fn deleted_plain(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        s.push_str(&t.plain);
    }
    normalize(&s)
}

/// Content that starts a `[…]` block must not start a list/enum/term/heading.
fn guard_line_start(content: &str) -> String {
    let mut chars = content.chars();
    match (chars.next(), chars.next()) {
        (Some(c @ ('-' | '+' | '=' | '/')), Some(n)) if n.is_whitespace() || c == '=' => format!("\\{content}"),
        _ => {
            let digits = content.chars().take_while(char::is_ascii_digit).count();
            if digits > 0 && content[digits..].starts_with('.') {
                format!("{}\\{}", &content[..digits], &content[digits..])
            } else {
                content.to_string()
            }
        }
    }
}
