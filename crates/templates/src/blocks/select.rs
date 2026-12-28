//! Selection checks: completeness, plain-text detection, fields, needs and
//! suggested names. Pure functions over document source.

use std::collections::HashSet;
use std::ops::Range;

use doc_tools::Lang;
use latex_tools::token::{Token, TokenKind};
use tw_core::{AppError, AppResult};
use typst_syntax::{LinkedNode, SyntaxKind, ast};

use super::{BlockCheck, BlockField, BlockNeeds, BlockRange, BlockSyntax};

/// One field marker with a byte range into the text it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    pub name: String,
    pub range: Range<usize>,
}

/// All field markers for a block syntax. Plain text has no math or code, so
/// every valid `⟦Name⟧` counts; Typst and LaTeX use their engine scanner.
pub fn markers(syntax: BlockSyntax, text: &str) -> Vec<Marker> {
    match syntax {
        BlockSyntax::Plain => plain_markers(text),
        BlockSyntax::Typst => typst_markup_markers(text),
        BlockSyntax::Latex => latex_markup_markers(text),
    }
}

fn decode_typst_escape(rest: &str) -> Option<(char, usize)> {
    let after = rest.strip_prefix('\\')?;
    let c = after.chars().next()?;
    if c == 'u' && after.starts_with("u{") {
        let close = after.find('}')?;
        let hex = &after[2..close];
        let ch = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
        return Some((ch, 1 + close + 1));
    }
    // Only markup-special characters are escaped; a raw backslash before a
    // normal letter stays a backslash (it may be part of a field name).
    if c == '\\' || matches!(c, '*' | '_' | '#' | '$' | '@' | '<' | '[' | ']' | '`' | '~' | '/' | '-' | '.') {
        return Some((c, 1 + c.len_utf8()));
    }
    None
}

fn decode_typst_name(raw: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < raw.len() {
        let rest = &raw[i..];
        if rest.starts_with('\\')
            && let Some((c, used)) = decode_typst_escape(rest)
        {
            out.push(c);
            i += used;
            continue;
        }
        let c = rest.chars().next().expect("char boundary");
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn raw_marker_candidates(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(rel) = text[at..].find('⟦') {
        let open = at + rel;
        let after = open + '⟦'.len_utf8();
        let mut end = None;
        let mut j = after;
        while j < text.len() {
            let c = text[j..].chars().next().expect("char boundary");
            if c == '⟧' {
                end = Some(j);
                break;
            }
            if c == '⟦' || c == '\n' || c == '\r' {
                break;
            }
            j += c.len_utf8();
        }
        if let Some(close) = end {
            let close_end = close + '⟧'.len_utf8();
            out.push((open..close_end, &text[after..close]));
            at = close_end;
        } else {
            at = after;
        }
    }
    out
}

fn collect_typst_excluded(node: &LinkedNode, out: &mut Vec<Range<usize>>) {
    if matches!(node.kind(), SyntaxKind::Equation | SyntaxKind::Raw | SyntaxKind::CodeBlock | SyntaxKind::Str) {
        out.push(node.range());
        return;
    }
    for child in node.children() {
        collect_typst_excluded(&child, out);
    }
}

/// Copy of `text` with every marker name between `⟦` and `⟧` replaced by spaces
/// of the same byte length, so raw `$`, `%` or backslashes in a name cannot
/// change how the engine parses the surrounding document.
fn mask_marker_names(text: &str, candidates: &[(Range<usize>, &str)]) -> String {
    let mut masked = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (range, _) in candidates {
        masked.push_str(&text[cursor..range.start]);
        let open_end = range.start + '⟦'.len_utf8();
        let close_start = range.end - '⟧'.len_utf8();
        masked.push_str(&text[range.start..open_end]);
        for c in text[open_end..close_start].chars() {
            for _ in 0..c.len_utf8() {
                masked.push(' ');
            }
        }
        masked.push_str(&text[close_start..range.end]);
        cursor = range.end;
    }
    masked.push_str(&text[cursor..]);
    masked
}

fn latex_markup_markers(text: &str) -> Vec<Marker> {
    let candidates = raw_marker_candidates(text);
    if candidates.is_empty() {
        return Vec::new();
    }
    let masked = mask_marker_names(text, &candidates);
    let allowed = latex_tools::marker_allowed(&masked);
    let mut out = Vec::new();
    for (range, raw) in candidates {
        if range.start >= allowed.len()
            || !allowed[range.start]
            || !(range.start..range.end).all(|i| allowed.get(i).copied().unwrap_or(false))
        {
            continue;
        }
        if let Some(name) = latex_tools::decode_marker_name(raw)
            && let Some(name) = super::field_name(&name)
        {
            out.push(Marker { name, range });
        }
    }
    out
}

/// Field markers in Typst markup, including names with raw or escaped special
/// characters (`⟦$ amount⟧`, `⟦Discount \%⟧`). Math, code and raw text stay out:
/// marker names are masked before parsing so a `$` inside a name cannot open math.
fn typst_markup_markers(text: &str) -> Vec<Marker> {
    let candidates = raw_marker_candidates(text);
    if candidates.is_empty() {
        return Vec::new();
    }
    let masked = mask_marker_names(text, &candidates);
    let root = typst_syntax::parse(&masked);
    let mut excluded = Vec::new();
    collect_typst_excluded(&LinkedNode::new(&root), &mut excluded);
    let mut out = Vec::new();
    for (range, raw) in candidates {
        if excluded.iter().any(|ex| ex.start <= range.start && range.end <= ex.end) {
            continue;
        }
        let decoded = decode_typst_name(raw);
        if let Some(name) = super::field_name(&decoded) {
            out.push(Marker { name, range });
        }
    }
    out
}

/// Rewrite markers in a Typst or LaTeX markup block so their names are escaped
/// for the engine. Plain text is already what the reader sees and stays as is.
pub fn canonicalize_markup_markers(syntax: BlockSyntax, text: &str) -> String {
    if syntax == BlockSyntax::Plain {
        return text.to_string();
    }
    let lang = match syntax {
        BlockSyntax::Typst => Lang::Typst,
        BlockSyntax::Latex => Lang::Latex,
        BlockSyntax::Plain => return text.to_string(),
    };
    let found = markers(syntax, text);
    if found.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut cursor = 0usize;
    for marker in found {
        out.push_str(&text[cursor..marker.range.start]);
        out.push('⟦');
        out.push_str(&doc_tools::escape_marker_name(lang, &marker.name));
        out.push('⟧');
        cursor = marker.range.end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn plain_markers(text: &str) -> Vec<Marker> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(rel) = text[at..].find('⟦') {
        let open = at + rel;
        let after = open + '⟦'.len_utf8();
        let Some(rel_close) = text[after..].find('⟧') else { break };
        let close = after + rel_close;
        let raw = &text[after..close];
        if raw.contains('⟦') {
            at = after;
            continue;
        }
        if let Some(name) = super::field_name(raw) {
            let end = close + '⟧'.len_utf8();
            out.push(Marker { name, range: open..end });
        }
        at = close + '⟧'.len_utf8();
    }
    out
}

/// Field names in the order they first appear in `text` (no defaults).
pub fn fields_for_markers(syntax: BlockSyntax, text: &str) -> Vec<BlockField> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for marker in markers(syntax, text) {
        if seen.insert(marker.name.clone()) {
            out.push(BlockField { name: marker.name, default: None });
        }
    }
    out
}

pub fn syntax_lang(syntax: BlockSyntax) -> Option<Lang> {
    match syntax {
        BlockSyntax::Typst => Some(Lang::Typst),
        BlockSyntax::Latex => Some(Lang::Latex),
        BlockSyntax::Plain => None,
    }
}

// ── Completeness ────────────────────────────────────────────────────────────

fn trim_range(doc: &str, range: Range<usize>) -> Range<usize> {
    let mut start = range.start.min(doc.len());
    let mut end = range.end.min(doc.len());
    while start < end && doc[start..].chars().next().is_some_and(char::is_whitespace) {
        start += doc[start..].chars().next().map_or(0, char::len_utf8);
    }
    while end > start && doc[..end].chars().next_back().is_some_and(char::is_whitespace) {
        end -= doc[..end].chars().next_back().map_or(0, char::len_utf8);
    }
    start..end
}

fn utf16_offset(doc: &str, byte: usize) -> u32 {
    let mut at = byte.min(doc.len());
    while !doc.is_char_boundary(at) {
        at -= 1;
    }
    doc[..at].encode_utf16().count() as u32
}

/// Smallest complete range around `start..end` for the source language.
pub fn complete_range(lang: Lang, doc: &str, start: usize, end: usize) -> Range<usize> {
    let start = start.min(doc.len());
    let end = end.min(doc.len());
    if start >= end {
        return start..end;
    }
    match lang {
        Lang::Typst => typst_complete_range(doc, start, end),
        Lang::Latex => latex_complete_range(doc, start, end),
    }
}

#[derive(Debug, Clone)]
struct Region {
    range: Range<usize>,
    /// Markup/content body (a selection inside it is complete on its own).
    /// Structural nodes like `#call(...)` are only boundaries.
    content: bool,
}

#[derive(Debug, Clone)]
struct Barrier {
    /// Syntax that must not be cut (string, math, raw, command name, …).
    hard: Range<usize>,
    /// Smallest complete syntax unit to expand to when it is cut.
    expand: Range<usize>,
}

/// A part without a closing delimiter (`= `, `- `, a `#` head): touching its
/// marker extends to the whole part unless the whole part is already selected.
#[derive(Debug, Clone)]
struct MarkerBarrier {
    marker: Range<usize>,
    outer: Range<usize>,
}

/// Content bodies include both ends (selecting the whole body text is inside
/// it); structural regions only contain positions strictly between their edges.
fn position_in_region(pos: usize, region: &Region) -> bool {
    if region.content {
        region.range.start <= pos && pos <= region.range.end
    } else {
        region.range.start < pos && pos < region.range.end
    }
}

/// Deepest region containing `pos` (root when none).
fn region_at(pos: usize, regions: &[Region], doc_len: usize) -> Option<usize> {
    regions
        .iter()
        .enumerate()
        .filter(|(_, r)| !(r.range.start == 0 && r.range.end >= doc_len))
        .filter(|(_, r)| position_in_region(pos, r))
        .min_by_key(|(_, r)| r.range.len())
        .map(|(i, _)| i)
}

/// Grow a selection only where it crosses the edge of a part or cuts a hard
/// syntax atom. Text inside one markup region stays as selected.
fn resolve_selection(
    mut start: usize,
    mut end: usize,
    barriers: &[Barrier],
    markers: &[MarkerBarrier],
    regions: &[Region],
    doc_len: usize,
) -> Range<usize> {
    for _ in 0..64 {
        let before = (start, end);
        for b in barriers {
            if b.hard.start < end && b.hard.end > start && !(start <= b.hard.start && end >= b.hard.end) {
                start = start.min(b.expand.start);
                end = end.max(b.expand.end);
            }
        }
        for m in markers {
            if m.marker.start < end && m.marker.end > start && !(start <= m.outer.start && end >= m.outer.end) {
                start = start.min(m.outer.start);
                end = end.max(m.outer.end);
            }
        }
        for r in regions {
            if r.range.start == 0 && r.range.end >= doc_len {
                continue;
            }
            let start_inside = position_in_region(start, r);
            let end_inside = position_in_region(end, r);
            if start_inside && !end_inside {
                start = start.min(r.range.start);
            }
            if end_inside && !start_inside {
                end = end.max(r.range.end);
            }
        }
        let start_region = region_at(start, regions, doc_len);
        let end_region = region_at(end, regions, doc_len);
        if start_region == end_region
            && let Some(i) = start_region
            && !regions[i].content
        {
            let r = &regions[i].range;
            if start > r.start || end < r.end {
                start = start.min(r.start);
                end = end.max(r.end);
            }
        }
        if (start, end) == before {
            break;
        }
    }
    start..end
}

fn typst_text_region(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::ContentBlock
            | SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem
            | SyntaxKind::Link
    )
}

fn typst_range_with_hash(node: &LinkedNode) -> Range<usize> {
    let mut range = node.range();
    if node.prev_sibling_kind() == Some(SyntaxKind::Hash)
        && let Some(hash) = node.prev_sibling()
    {
        range.start = hash.range().start;
    }
    range
}

/// The smallest markup child or code unit around `node`.
fn typst_top_unit(node: &LinkedNode) -> Range<usize> {
    let mut cur = node.clone();
    while let Some(parent) = cur.parent() {
        if parent.kind() == SyntaxKind::Markup {
            break;
        }
        cur = parent.clone();
    }
    typst_range_with_hash(&cur)
}

fn collect_typst_regions(
    node: &LinkedNode,
    regions: &mut Vec<Region>,
    barriers: &mut Vec<Barrier>,
    markers: &mut Vec<MarkerBarrier>,
) {
    let kind = node.kind();
    let extended = typst_range_with_hash(node);
    if kind == SyntaxKind::FuncCall {
        regions.push(Region { range: extended.clone(), content: false });
        if let Some(callee) = node.children().find(|c| c.kind() == SyntaxKind::Ident) {
            barriers.push(Barrier { hard: typst_range_with_hash(&callee), expand: extended.clone() });
        }
    } else if typst_text_region(kind) {
        let paired = matches!(kind, SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::ContentBlock);
        let body = node.children().find(|c| c.kind() == SyntaxKind::Markup && c.range().start < c.range().end);
        if let Some(body) = body {
            let body_range = body.range();
            if paired {
                // `*bold*`, `_emph_`, `[content]`: delimiters on both sides.
                regions.push(Region { range: extended.clone(), content: false });
            } else {
                // `= Heading`, `- item`: only the opening marker is structural.
                let outer = node.range();
                if outer.start < body_range.start {
                    markers.push(MarkerBarrier { marker: outer.start..body_range.start, outer });
                }
            }
            regions.push(Region { range: body_range, content: true });
        }
    }
    if matches!(
        kind,
        SyntaxKind::Equation
            | SyntaxKind::Raw
            | SyntaxKind::CodeBlock
            | SyntaxKind::Str
            | SyntaxKind::Int
            | SyntaxKind::Float
            | SyntaxKind::Bool
            | SyntaxKind::None
            | SyntaxKind::Auto
            | SyntaxKind::Ident
    ) {
        barriers.push(Barrier { hard: node.range(), expand: typst_top_unit(node) });
    }
    if matches!(kind, SyntaxKind::Equation | SyntaxKind::Raw | SyntaxKind::CodeBlock) {
        return;
    }
    for child in node.children() {
        collect_typst_regions(&child, regions, barriers, markers);
    }
}

fn typst_complete_range(doc: &str, start: usize, end: usize) -> Range<usize> {
    let root = typst_syntax::parse(doc);
    let mut regions = Vec::new();
    let mut barriers = Vec::new();
    let mut markers = Vec::new();
    collect_typst_regions(&LinkedNode::new(&root), &mut regions, &mut barriers, &mut markers);
    let range = resolve_selection(start, end, &barriers, &markers, &regions, doc.len());
    // A remaining syntax error (e.g. a broken source) grows to the paragraph.
    let slice = &doc[range.clone()];
    let (errors, _) = typst_syntax::parse(slice).errors_and_warnings();
    if errors.is_empty() { range } else { paragraph_range(doc, range.start, range.end) }
}

/// Grow to the paragraph(s) around `start..end` (blank lines on both sides).
fn paragraph_range(doc: &str, start: usize, end: usize) -> Range<usize> {
    let mut from = start.min(doc.len());
    // Start of the paragraph containing `from`.
    if let Some(before) = doc[..from].rfind("\n\n") {
        from = before + 2;
    } else {
        from = 0;
    }
    let mut to = end.min(doc.len());
    if let Some(after) = doc[to..].find("\n\n") {
        to += after;
    } else {
        to = doc.len();
    }
    from..to
}

// LaTeX helpers

fn tokens_matching(tokens: &[Token]) -> Vec<Option<usize>> {
    let mut out = vec![None; tokens.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            TokenKind::GroupOpen | TokenKind::BracketOpen => stack.push(i),
            TokenKind::GroupClose => {
                if let Some(open) = stack.iter().rev().copied().find(|&j| tokens[j].kind == TokenKind::GroupOpen) {
                    stack.retain(|&j| j != open);
                    out[open] = Some(i);
                    out[i] = Some(open);
                }
            }
            TokenKind::BracketClose => {
                if let Some(open) = stack.iter().rev().copied().find(|&j| tokens[j].kind == TokenKind::BracketOpen) {
                    stack.retain(|&j| j != open);
                    out[open] = Some(i);
                    out[i] = Some(open);
                }
            }
            _ => {}
        }
    }
    out
}

fn latex_command_name(text: &str, tok: &Token) -> String {
    text.get(tok.range.clone()).unwrap_or("").trim_start_matches('\\').to_string()
}

fn latex_env_name(text: &str, tokens: &[Token], matches: &[Option<usize>], i: usize) -> Option<(String, usize)> {
    let mut j = i + 1;
    while j < tokens.len() && matches!(tokens[j].kind, TokenKind::Whitespace | TokenKind::Comment) {
        j += 1;
    }
    if tokens.get(j)?.kind != TokenKind::GroupOpen {
        return None;
    }
    let close = matches[j]?;
    let name = text[tokens[j].range.end..tokens[close].range.start].split_whitespace().collect::<Vec<_>>().join("");
    (!name.is_empty()).then_some((name, close))
}

fn latex_math_env(name: &str) -> bool {
    matches!(
        name,
        "math"
            | "displaymath"
            | "equation"
            | "equation*"
            | "align"
            | "align*"
            | "alignat"
            | "alignat*"
            | "flalign"
            | "flalign*"
            | "gather"
            | "gather*"
            | "multline"
            | "multline*"
            | "eqnarray"
            | "eqnarray*"
            | "split"
            | "cases"
            | "matrix"
            | "pmatrix"
            | "bmatrix"
            | "Bmatrix"
            | "vmatrix"
            | "Vmatrix"
            | "smallmatrix"
    )
}

/// End byte of a command atom starting at token `i`: the control sequence, an
/// optional star, and its following `[...]` / `{...}` arguments.
fn latex_command_atom(text: &str, tokens: &[Token], matches: &[Option<usize>], i: usize) -> (usize, usize) {
    let mut end = tokens[i].range.end;
    let mut j = i + 1;
    // Optional star directly after the word (`\section*{…}`).
    if tokens.get(j).is_some_and(|t| t.kind == TokenKind::Text && &text[t.range.clone()] == "*") {
        end = tokens[j].range.end;
        j += 1;
    }
    loop {
        let mut k = j;
        while k < tokens.len() && matches!(tokens[k].kind, TokenKind::Whitespace | TokenKind::Comment) {
            k += 1;
        }
        let Some(tok) = tokens.get(k) else { break };
        if matches!(tok.kind, TokenKind::GroupOpen | TokenKind::BracketOpen)
            && let Some(close) = matches[k]
        {
            end = tokens[close].range.end;
            j = close + 1;
            continue;
        }
        break;
    }
    (end, j)
}

fn latex_command_barrier_end(text: &str, tokens: &[Token], matches: &[Option<usize>], i: usize) -> usize {
    let mut j = i + 1;
    let mut end = tokens[i].range.end;
    // Optional star directly after the word (`\section*{…}`).
    if tokens.get(j).is_some_and(|t| t.kind == TokenKind::Text && &text[t.range.clone()] == "*") {
        end = tokens[j].range.end;
        j += 1;
    }
    let mut k = j;
    while k < tokens.len() && matches!(tokens[k].kind, TokenKind::Whitespace | TokenKind::Comment) {
        k += 1;
    }
    if tokens.get(k).is_some_and(|t| matches!(t.kind, TokenKind::GroupOpen | TokenKind::BracketOpen))
        && matches.get(k).and_then(|m| *m).is_some()
    {
        end = tokens[k].range.end;
    }
    end
}

fn latex_analysis(text: &str) -> (Vec<Region>, Vec<Barrier>) {
    let tokens = latex_tools::tokenize(text);
    let matches = tokens_matching(&tokens);
    let mut regions: Vec<Region> = Vec::new();
    let mut barriers: Vec<Barrier> = Vec::new();
    let mut env_stack: Vec<(String, usize, usize)> = Vec::new();
    let mut inline_open: Option<usize> = None;
    let mut display_open: Option<usize> = None;
    let mut paren_open: Vec<usize> = Vec::new();
    let mut bracket_open: Vec<usize> = Vec::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.kind {
            TokenKind::GroupOpen | TokenKind::BracketOpen => {
                if let Some(close) = matches[i] {
                    let outer = tok.range.start..tokens[close].range.end;
                    regions.push(Region { range: outer, content: false });
                    let inner = tok.range.end..tokens[close].range.start;
                    if inner.start < inner.end {
                        regions.push(Region { range: inner, content: true });
                    }
                }
                i += 1;
            }
            TokenKind::Verbatim => {
                barriers.push(Barrier { hard: tok.range.clone(), expand: tok.range.clone() });
                i += 1;
            }
            TokenKind::ControlSymbol => {
                barriers.push(Barrier { hard: tok.range.clone(), expand: tok.range.clone() });
                i += 1;
            }
            TokenKind::ControlWord => {
                let name = latex_command_name(text, tok);
                if matches!(name.as_str(), "begin" | "end")
                    && let Some((env, close)) = latex_env_name(text, &tokens, &matches, i)
                {
                    let atom = tok.range.start..tokens[close].range.end;
                    regions.push(Region { range: atom.clone(), content: false });
                    barriers.push(Barrier { hard: atom.clone(), expand: atom.clone() });
                    if name == "begin" {
                        env_stack.push((env, tok.range.start, atom.end));
                    } else if let Some(pos) = env_stack.iter().rposition(|(e, _, _)| e == &env) {
                        let (env, begin_start, begin_end) = env_stack.remove(pos);
                        let whole = begin_start..atom.end;
                        regions.push(Region { range: whole.clone(), content: false });
                        let body = begin_end..tok.range.start;
                        if body.start < body.end {
                            regions.push(Region { range: body, content: true });
                        }
                        if latex_math_env(&env) {
                            barriers.push(Barrier { hard: whole.clone(), expand: whole });
                        }
                    }
                    i = close + 1;
                    continue;
                }
                let (atom_end, _next) = latex_command_atom(text, &tokens, &matches, i);
                let atom = tok.range.start..atom_end;
                regions.push(Region { range: atom.clone(), content: false });
                let barrier_end = latex_command_barrier_end(text, &tokens, &matches, i);
                barriers.push(Barrier { hard: tok.range.start..barrier_end, expand: atom });
                // Keep scanning inside the arguments so nested groups and commands get their regions.
                i += 1;
            }
            TokenKind::MathShift => {
                let raw = text.get(tok.range.clone()).unwrap_or("");
                match raw {
                    "$" => {
                        if let Some(start) = inline_open.take() {
                            let range = start..tok.range.end;
                            barriers.push(Barrier { hard: range.clone(), expand: range });
                        } else {
                            inline_open = Some(tok.range.start);
                        }
                    }
                    "$$" => {
                        if let Some(start) = display_open.take() {
                            let range = start..tok.range.end;
                            barriers.push(Barrier { hard: range.clone(), expand: range });
                        } else {
                            display_open = Some(tok.range.start);
                        }
                    }
                    "\\(" => paren_open.push(tok.range.start),
                    "\\)" => {
                        if let Some(start) = paren_open.pop() {
                            let range = start..tok.range.end;
                            barriers.push(Barrier { hard: range.clone(), expand: range });
                        }
                    }
                    "\\[" => bracket_open.push(tok.range.start),
                    "\\]" => {
                        if let Some(start) = bracket_open.pop() {
                            let range = start..tok.range.end;
                            barriers.push(Barrier { hard: range.clone(), expand: range });
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    // Unclosed math runs to the end of the text and is expanded as one atom.
    for start in inline_open.into_iter().chain(display_open).chain(paren_open).chain(bracket_open) {
        let range = start..text.len();
        barriers.push(Barrier { hard: range.clone(), expand: range });
    }
    (regions, barriers)
}

fn latex_complete_range(doc: &str, start: usize, end: usize) -> Range<usize> {
    let (regions, barriers) = latex_analysis(doc);
    let range = resolve_selection(start, end, &barriers, &[], &regions, doc.len());
    if validate_latex_block(&doc[range.clone()]).is_ok() { range } else { paragraph_range(doc, range.start, range.end) }
}

/// Check a selection in `doc` (bytes). `language` is the project's language
/// tag (`en`, `de`, …) for quote forms. Returns UTF-16 range, completeness,
/// syntax, canonical block text, suggested name, needs and fields.
pub fn check_bytes(lang: Lang, language: &str, doc: &str, from: usize, to: usize) -> AppResult<BlockCheck> {
    if from > to || to > doc.len() || !doc.is_char_boundary(from) || !doc.is_char_boundary(to) {
        return Err(AppError::invalid("The selection is outside the document."));
    }
    let original = trim_range(doc, from..to);
    if original.is_empty() {
        return Err(AppError::invalid("Select some text first."));
    }
    if original.end > doc.len() {
        return Err(AppError::invalid("The selection is outside the document."));
    }
    let extended = complete_range(lang, doc, original.start, original.end);
    let final_range = trim_range(doc, extended);
    if final_range.is_empty() {
        return Err(AppError::invalid("Select some text first."));
    }
    let complete = final_range == original;
    let selected = &doc[final_range.clone()];
    let (syntax, text) = match source_plain(lang, language, selected) {
        Some(visible) if is_plain_text(&visible) => (BlockSyntax::Plain, visible.trim().to_string()),
        _ => {
            let syntax = match lang {
                Lang::Typst => BlockSyntax::Typst,
                Lang::Latex => BlockSyntax::Latex,
            };
            (syntax, selected.to_string())
        }
    };
    let fields = fields_for_markers(syntax, &text);
    let suggested_name = suggested_name(lang, syntax, &text);
    let needs = needs(lang, syntax, &text);
    Ok(BlockCheck {
        complete,
        range: BlockRange { from: utf16_offset(doc, final_range.start), to: utf16_offset(doc, final_range.end) },
        syntax,
        text,
        suggested_name,
        needs,
        fields,
    })
}

// ── Plain detection and source decoding ─────────────────────────────────────

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Copy)]
struct QuoteStyle {
    open_double: char,
    close_double: char,
    open_single: char,
    close_single: char,
    apostrophe: char,
}

fn language_is_german(language: &str) -> bool {
    let tag = language.trim().to_ascii_lowercase();
    tag == "de" || tag.starts_with("de-") || tag.starts_with("de_")
}

/// Projects in English and German (`en+de`) load babel's German too.
fn uses_german_shorthands(language: &str) -> bool {
    language.split('+').any(language_is_german)
}

impl QuoteStyle {
    fn for_language(language: &str) -> Self {
        if language_is_german(language) {
            Self { open_double: '„', close_double: '“', open_single: '‚', close_single: '‘', apostrophe: '’' }
        } else {
            Self { open_double: '“', close_double: '”', open_single: '‘', close_single: '’', apostrophe: '’' }
        }
    }
}

fn quote_opens(prev: Option<char>) -> bool {
    prev.is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '[' | '{' | '⟨' | '«' | '„' | '“' | '‘' | '‚'))
}

fn push_straight_double(out: &mut String, style: QuoteStyle) {
    if quote_opens(out.chars().next_back()) {
        out.push(style.open_double);
    } else {
        out.push(style.close_double);
    }
}

fn push_straight_single(out: &mut String, style: QuoteStyle, single_open: &mut bool) {
    let prev = out.chars().next_back();
    if prev.is_some_and(char::is_alphanumeric) {
        // Apostrophe inside or after a word, unless it closes a single quote.
        if *single_open {
            out.push(style.close_single);
            *single_open = false;
        } else {
            out.push(style.apostrophe);
        }
    } else if quote_opens(prev) {
        out.push(style.open_single);
        *single_open = true;
    } else {
        out.push(style.close_single);
        *single_open = false;
    }
}

/// Normalize plain prose to what the reader sees: straight quotes become curly
/// quotes in the text's language, `--`/`---` become dashes, `...` an ellipsis,
/// `~` a no-break space, and TeX's `` ` ``/`''`/`\ldots`/`\dots` their glyphs.
/// Already typographic text is left unchanged.
pub fn normalize_plain_text(text: &str, language: &str) -> String {
    let style = QuoteStyle::for_language(language);
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let s = normalized.as_str();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0usize;
    let mut single_open = false;
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().expect("i is a char boundary");
        if rest.starts_with("\\ldots") || rest.starts_with("\\dots") {
            let word = if rest.starts_with("\\ldots") { "\\ldots" } else { "\\dots" };
            let after = &rest[word.len()..];
            if after.chars().next().is_none_or(|n| !n.is_alphabetic()) {
                out.push('…');
                i += word.len();
                if s[i..].starts_with("{}") {
                    i += 2;
                }
                continue;
            }
        }
        if rest.starts_with("---") {
            out.push('—');
            i += 3;
        } else if rest.starts_with("--") {
            out.push('–');
            i += 2;
        } else if rest.starts_with("...") {
            out.push('…');
            i += 3;
        } else if rest.starts_with("``") {
            out.push(style.open_double);
            i += 2;
        } else if rest.starts_with("''") {
            out.push(style.close_double);
            i += 2;
        } else {
            match c {
                '`' => {
                    out.push(style.open_single);
                    single_open = true;
                    i += 1;
                }
                '\'' => {
                    push_straight_single(&mut out, style, &mut single_open);
                    i += 1;
                }
                '"' => {
                    push_straight_double(&mut out, style);
                    i += 1;
                }
                '~' => {
                    out.push('\u{a0}');
                    i += 1;
                }
                _ => {
                    out.push(c);
                    i += c.len_utf8();
                }
            }
        }
    }
    out
}

/// True when already-typographic `text`, stored unescaped and escaped on
/// render, prints the same in Typst and LaTeX: plain words, curly quotes,
/// dashes, ellipsis, accents and symbols like `50 % of #1, a_b & $5`. Straight
/// ASCII quotes and shorthands go through [`normalize_plain_text`] first.
pub fn is_plain_text(text: &str) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    if text.contains('"') || text.contains('`') {
        return false;
    }
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        return false;
    }
    let want = collapse_ws(&normalized);
    // Typst: escape, parse and read back. Only literal text may be left.
    let escaped = typst_tools::escape_markup_blocks(&normalized);
    let root = typst_syntax::parse(&escaped);
    if !typst_plain_tree(&LinkedNode::new(&root)) {
        return false;
    }
    if collapse_ws(&typst_tools::plain_text(&root)) != want {
        return false;
    }
    // LaTeX: escape and decode back (`--` becomes a dash, unknown macros fail).
    let escaped_tex = latex_tools::escape_text(&normalized);
    let Some(back) = latex_tools::tex_to_plain(&escaped_tex) else { return false };
    collapse_ws(&back) == want
}

fn typst_plain_tree(node: &LinkedNode) -> bool {
    match node.kind() {
        SyntaxKind::Markup => node.children().all(|c| typst_plain_tree(&c)),
        SyntaxKind::Text | SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Linebreak | SyntaxKind::Escape => {
            true
        }
        // A straight apostrophe becomes a closing quote in both engines.
        SyntaxKind::SmartQuote => node.children().all(|c| typst_plain_tree(&c)),
        _ => false,
    }
}

/// If the selection source is only literal prose (escapes, smart quotes and
/// shorthands allowed), return what the reader sees. Otherwise `None` (it has
/// markup for its own language). `language` chooses German quote forms.
fn source_plain(lang: Lang, language: &str, selected: &str) -> Option<String> {
    match lang {
        Lang::Typst => typst_source_plain(selected, language),
        Lang::Latex => latex_source_plain(selected, language),
    }
}

struct PlainDecoder {
    out: String,
    style: QuoteStyle,
    single_open: bool,
    german_shorthands: bool,
}

impl PlainDecoder {
    fn new(language: &str) -> Self {
        Self {
            out: String::new(),
            style: QuoteStyle::for_language(language),
            single_open: false,
            german_shorthands: uses_german_shorthands(language),
        }
    }

    fn double(&mut self) {
        push_straight_double(&mut self.out, self.style);
    }

    fn single(&mut self) {
        push_straight_single(&mut self.out, self.style, &mut self.single_open);
    }
}

fn typst_source_plain(selected: &str, language: &str) -> Option<String> {
    let root = typst_syntax::parse(selected);
    let mut dec = PlainDecoder::new(language);
    if !typst_source_plain_node(&LinkedNode::new(&root), &mut dec) {
        return None;
    }
    Some(dec.out)
}

fn typst_source_plain_node(node: &LinkedNode, dec: &mut PlainDecoder) -> bool {
    match node.kind() {
        SyntaxKind::Markup => node.children().all(|c| typst_source_plain_node(&c, dec)),
        SyntaxKind::Text | SyntaxKind::Space | SyntaxKind::Parbreak => {
            dec.out.push_str(node.leaf_text());
            true
        }
        SyntaxKind::Escape => {
            if let Some(e) = node.cast::<ast::Escape>() {
                dec.out.push(e.get());
                true
            } else {
                false
            }
        }
        SyntaxKind::SmartQuote => {
            let quote = node.leaf_text().chars().next();
            match quote {
                Some('\'') => {
                    dec.single();
                    true
                }
                Some('"') => {
                    dec.double();
                    true
                }
                _ => false,
            }
        }
        SyntaxKind::Shorthand => {
            if let Some(s) = node.cast::<ast::Shorthand>() {
                let c = s.get();
                // A soft hyphen is not visible text in LaTeX and Typst alike; keep it a Typst block.
                if c == '\u{ad}' {
                    return false;
                }
                dec.out.push(c);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// TeX text ligatures inside one `Text` token.
fn push_latex_text(raw: &str, dec: &mut PlainDecoder) -> bool {
    let mut i = 0usize;
    while i < raw.len() {
        let rest = &raw[i..];
        let c = rest.chars().next().expect("char boundary");
        if rest.starts_with("---") {
            dec.out.push('—');
            i += 3;
        } else if rest.starts_with("--") {
            dec.out.push('–');
            i += 2;
        } else if rest.starts_with("...") {
            dec.out.push('…');
            i += 3;
        } else if rest.starts_with("``") {
            dec.out.push(dec.style.open_double);
            i += 2;
        } else if rest.starts_with("''") {
            dec.out.push(dec.style.close_double);
            i += 2;
        } else {
            match c {
                '~' => {
                    dec.out.push('\u{a0}');
                    i += 1;
                }
                '`' => {
                    dec.out.push(dec.style.open_single);
                    dec.single_open = true;
                    i += 1;
                }
                '\'' => {
                    dec.single();
                    i += 1;
                }
                '"' if dec.german_shorthands => {
                    // babel ngerman turns `"` into a shorthand. Clear ones decode;
                    // the rest stays a LaTeX block so we never guess wrong.
                    let next = rest[1..].chars().next();
                    let decoded = match next {
                        Some('`') => Some('„'),
                        Some('\'') => Some('“'),
                        Some('a') => Some('ä'),
                        Some('o') => Some('ö'),
                        Some('u') => Some('ü'),
                        Some('A') => Some('Ä'),
                        Some('O') => Some('Ö'),
                        Some('U') => Some('Ü'),
                        Some('s') => Some('ß'),
                        _ => None,
                    };
                    let Some(ch) = decoded else { return false };
                    dec.out.push(ch);
                    i += 1 + next.expect("matched char").len_utf8();
                }
                '"' => {
                    dec.double();
                    i += 1;
                }
                _ => {
                    dec.out.push(c);
                    i += c.len_utf8();
                }
            }
        }
    }
    true
}

fn latex_source_plain(selected: &str, language: &str) -> Option<String> {
    let tokens = latex_tools::tokenize(selected);
    let mut dec = PlainDecoder::new(language);
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.kind {
            TokenKind::Text => {
                if !push_latex_text(&selected[tok.range.clone()], &mut dec) {
                    return None;
                }
            }
            TokenKind::Whitespace => dec.out.push_str(&selected[tok.range.clone()]),
            TokenKind::ControlSymbol => {
                let raw = &selected[tok.range.clone()];
                match raw {
                    "\\&" | "\\%" | "\\$" | "\\#" | "\\_" | "\\{" | "\\}" => dec.out.push(raw.as_bytes()[1] as char),
                    "\\ " => dec.out.push(' '),
                    _ => return None,
                }
            }
            TokenKind::ControlWord => {
                let raw = &selected[tok.range.clone()];
                let name = raw.trim_start_matches('\\');
                let decoded = match name {
                    "textbackslash" => '\\',
                    "textasciitilde" => '~',
                    "textasciicircum" => '^',
                    "ldots" | "dots" | "textellipsis" => '…',
                    "textendash" => '–',
                    "textemdash" => '—',
                    "textquoteleft" => dec.style.open_single,
                    "textquoteright" => dec.style.close_single,
                    "textquotedblleft" => dec.style.open_double,
                    "textquotedblright" => dec.style.close_double,
                    _ => return None,
                };
                dec.out.push(decoded);
                // Skip the empty group `{}` that TeX commands often carry (`\ldots{}`).
                if tokens.get(i + 1).is_some_and(|t| t.kind == TokenKind::GroupOpen)
                    && tokens.get(i + 2).is_some_and(|t| t.kind == TokenKind::GroupClose)
                {
                    i += 2;
                }
            }
            _ => return None,
        }
        i += 1;
    }
    Some(dec.out)
}

// ── Validation for saving ───────────────────────────────────────────────────

pub fn validate_typst_block(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("The block has no text.".into());
    }
    let root = typst_syntax::parse(text);
    let (errors, _) = root.errors_and_warnings();
    if errors.is_empty() { Ok(()) } else { Err("This Typst text isn't complete. Extend the selection first.".into()) }
}

pub fn validate_latex_block(text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("The block has no text.".into());
    }
    let tokens = latex_tools::tokenize(text);
    let matches = tokens_matching(&tokens);
    let mut braces = 0i32;
    let mut envs: Vec<String> = Vec::new();
    let mut inline_dollar = false;
    let mut display_dollar = false;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.kind {
            TokenKind::GroupOpen => braces += 1,
            TokenKind::GroupClose => {
                braces -= 1;
                if braces < 0 {
                    return Err("This LaTeX text has a closing brace without an opening one.".into());
                }
            }
            TokenKind::ControlWord if matches!(latex_command_name(text, tok).as_str(), "begin" | "end") => {
                let Some((env, close)) = latex_env_name(text, &tokens, &matches, i) else {
                    return Err("This LaTeX environment isn't complete. Extend the selection first.".into());
                };
                if latex_command_name(text, tok) == "begin" {
                    envs.push(env);
                } else if envs.pop().as_deref() != Some(env.as_str()) {
                    return Err("This LaTeX environment isn't complete. Extend the selection first.".into());
                }
                i = close + 1;
                continue;
            }
            TokenKind::MathShift => {
                let raw = text.get(tok.range.clone()).unwrap_or("");
                match raw {
                    "$" if !display_dollar => inline_dollar = !inline_dollar,
                    "$$" if !inline_dollar => display_dollar = !display_dollar,
                    "\\(" => paren += 1,
                    "\\)" => paren -= 1,
                    "\\[" => bracket += 1,
                    "\\]" => bracket -= 1,
                    _ => {}
                }
            }
            _ => {}
        }
        i += 1;
    }
    if braces != 0 {
        return Err("This LaTeX text has an open brace. Extend the selection first.".into());
    }
    if !envs.is_empty() {
        return Err("This LaTeX environment isn't complete. Extend the selection first.".into());
    }
    if inline_dollar || display_dollar || paren != 0 || bracket != 0 {
        return Err("The math in this LaTeX text isn't complete. Extend the selection first.".into());
    }
    Ok(())
}

// ── Suggested name and needs ────────────────────────────────────────────────

fn suggested_name(lang: Lang, syntax: BlockSyntax, text: &str) -> String {
    let visible = match syntax {
        BlockSyntax::Plain => text.to_string(),
        BlockSyntax::Typst | BlockSyntax::Latex => doc_tools::plain_text(lang, text),
    };
    let words: Vec<&str> = visible.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).collect();
    let mut name = String::new();
    for word in words.iter().take(5) {
        let extra = if name.is_empty() { word.len() } else { word.len() + 1 };
        if !name.is_empty() && name.chars().count() + extra > 48 {
            break;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
    }
    let name = name.trim_end_matches([',', ';', ':', '.']).trim().to_string();
    if name.is_empty() { "Block".to_string() } else { name }
}

fn push_unique(list: &mut Vec<String>, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() && !list.contains(&value) {
        list.push(value);
    }
}

pub fn needs(lang: Lang, syntax: BlockSyntax, text: &str) -> BlockNeeds {
    match syntax {
        BlockSyntax::Plain => BlockNeeds::default(),
        BlockSyntax::Typst => typst_needs(text),
        BlockSyntax::Latex => latex_needs(text, lang),
    }
}

const TYPST_BUILTINS: &[&str] = &[
    "abs",
    "align",
    "alignment",
    "aqua",
    "arguments",
    "array",
    "assert",
    "asset",
    "auto",
    "bibliography",
    "black",
    "block",
    "blue",
    "bool",
    "bottom",
    "box",
    "btt",
    "bytes",
    "calc",
    "cbor",
    "ceil",
    "center",
    "circle",
    "cite",
    "clamp",
    "cmyk",
    "colbreak",
    "color",
    "columns",
    "content",
    "context",
    "counter",
    "csv",
    "curve",
    "datetime",
    "decimal",
    "deg",
    "dict",
    "dictionary",
    "dir",
    "direction",
    "divider",
    "document",
    "duration",
    "eastern",
    "ellipse",
    "em",
    "emoji",
    "emph",
    "end",
    "enum",
    "eval",
    "even",
    "false",
    "figure",
    "float",
    "floor",
    "font",
    "footnote",
    "for",
    "fr",
    "fract",
    "fraction",
    "fuchsia",
    "function",
    "gradient",
    "gray",
    "green",
    "grid",
    "h",
    "heading",
    "here",
    "hide",
    "highlight",
    "horizon",
    "html",
    "if",
    "image",
    "import",
    "include",
    "int",
    "json",
    "label",
    "layout",
    "left",
    "length",
    "lime",
    "line",
    "linebreak",
    "link",
    "list",
    "locate",
    "location",
    "lorem",
    "lower",
    "ltr",
    "luma",
    "maroon",
    "math",
    "max",
    "measure",
    "metadata",
    "min",
    "module",
    "move",
    "navy",
    "none",
    "numbering",
    "odd",
    "oklab",
    "oklch",
    "olive",
    "orange",
    "outline",
    "overline",
    "pad",
    "page",
    "pagebreak",
    "panic",
    "par",
    "parbreak",
    "path",
    "pattern",
    "pdf",
    "place",
    "plugin",
    "polygon",
    "pow",
    "pt",
    "purple",
    "query",
    "quote",
    "rad",
    "ratio",
    "raw",
    "read",
    "rect",
    "red",
    "ref",
    "regex",
    "relative",
    "repeat",
    "repr",
    "rgb",
    "right",
    "rotate",
    "round",
    "rtl",
    "scale",
    "selector",
    "set",
    "show",
    "sign",
    "silver",
    "skew",
    "smallcaps",
    "smartquote",
    "sqrt",
    "square",
    "stack",
    "start",
    "state",
    "std",
    "str",
    "strike",
    "stroke",
    "strong",
    "sub",
    "super",
    "sym",
    "symbol",
    "syntax",
    "sys",
    "table",
    "target",
    "teal",
    "terms",
    "text",
    "tiling",
    "title",
    "toml",
    "top",
    "true",
    "trunc",
    "ttb",
    "type",
    "underline",
    "upper",
    "v",
    "version",
    "while",
    "white",
    "xml",
    "yaml",
    "yellow",
];

fn typst_builtin(name: &str) -> bool {
    TYPST_BUILTINS.contains(&name)
}

fn typst_needs(text: &str) -> BlockNeeds {
    let mut needs = BlockNeeds::default();
    for c in typst_tools::scan_citations(text) {
        let key = c.key;
        match c.form {
            typst_tools::CiteForm::At => {
                if key.contains(':') {
                    push_unique(&mut needs.labels, key);
                } else {
                    push_unique(&mut needs.citations, key);
                }
            }
            typst_tools::CiteForm::Label | typst_tools::CiteForm::LabelCall => push_unique(&mut needs.citations, key),
        }
    }
    let root = typst_syntax::parse(text);
    let mut defined = HashSet::new();
    collect_typst_defined(&LinkedNode::new(&root), &mut defined);
    collect_typst_needs(&LinkedNode::new(&root), &defined, &mut needs);
    needs
}

fn collect_all_idents(node: &LinkedNode, out: &mut HashSet<String>) {
    if node.kind() == SyntaxKind::Ident {
        out.insert(node.leaf_text().to_string());
    }
    for child in node.children() {
        collect_all_idents(&child, out);
    }
}

/// Names the block binds itself (`#let x = …`, parameters), so they are not
/// things the target project has to define.
fn collect_typst_defined(node: &LinkedNode, out: &mut HashSet<String>) {
    if matches!(node.kind(), SyntaxKind::Equation | SyntaxKind::Raw) {
        return;
    }
    if node.kind() == SyntaxKind::Closure
        && let Some(params) = node.children().find(|c| c.kind() == SyntaxKind::Params)
    {
        collect_all_idents(&params, out);
    }
    if node.kind() == SyntaxKind::ForLoop {
        for child in node.children().take_while(|c| c.kind() != SyntaxKind::In) {
            collect_all_idents(&child, out);
        }
    }
    if node.kind() == SyntaxKind::ModuleImport {
        // The names after the source: `#import "x.typ": note as n`.
        for child in node.children().skip_while(|c| !matches!(c.kind(), SyntaxKind::Colon | SyntaxKind::As)) {
            collect_all_idents(&child, out);
        }
    }
    if node.kind() == SyntaxKind::LetBinding {
        for child in node.children() {
            if child.kind() == SyntaxKind::Eq {
                break;
            }
            match child.kind() {
                SyntaxKind::Ident => {
                    out.insert(child.leaf_text().to_string());
                }
                SyntaxKind::Destructuring | SyntaxKind::Params | SyntaxKind::Closure => {
                    collect_all_idents(&child, out);
                }
                _ => {}
            }
        }
    }
    for child in node.children() {
        collect_typst_defined(&child, out);
    }
}

fn first_string_arg(node: &LinkedNode) -> Option<String> {
    if node.kind() == SyntaxKind::Args {
        for child in node.children() {
            if child.kind() == SyntaxKind::Str {
                let owned = child.clone();
                if let Some(s) = owned.cast::<ast::Str>() {
                    return Some(s.get().to_string());
                }
            }
            if child.kind() == SyntaxKind::Named {
                let inner = child.children().find(|c| c.kind() == SyntaxKind::Str)?;
                let owned = inner.clone();
                if let Some(s) = owned.cast::<ast::Str>() {
                    return Some(s.get().to_string());
                }
            }
        }
    }
    None
}

/// First name of a reference: `foo` in `foo.bar.baz`.
fn typst_root_ident(node: &LinkedNode) -> Option<String> {
    match node.kind() {
        SyntaxKind::Ident => Some(node.leaf_text().to_string()),
        SyntaxKind::FieldAccess => node.children().find_map(|c| typst_root_ident(&c)),
        _ => None,
    }
}

fn record_typst_name(name: &str, defined: &HashSet<String>, needs: &mut BlockNeeds) {
    if name.is_empty()
        || defined.contains(name)
        || typst_builtin(name)
        || !name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
    {
        return;
    }
    push_unique(&mut needs.commands, name);
}

fn collect_typst_needs(node: &LinkedNode, defined: &HashSet<String>, needs: &mut BlockNeeds) {
    match node.kind() {
        SyntaxKind::Equation | SyntaxKind::Raw => return,
        SyntaxKind::FieldAccess => {
            if let Some(name) = typst_root_ident(node) {
                record_typst_name(&name, defined, needs);
            }
            return;
        }
        SyntaxKind::FuncCall => {
            let mut children = node.children();
            let callee = children.next();
            if let Some(callee) = &callee
                && let Some(name) = typst_root_ident(callee)
            {
                record_typst_name(&name, defined, needs);
            }
            let name = callee
                .as_ref()
                .filter(|c| c.kind() == SyntaxKind::Ident)
                .map(|c| c.leaf_text().to_string())
                .unwrap_or_default();
            let args = node.children().find(|c| c.kind() == SyntaxKind::Args);
            if name == "image"
                && let Some(path) = args.as_ref().and_then(first_string_arg)
            {
                push_unique(&mut needs.images, path);
            }
            if name == "ref"
                && let Some(args) = &args
            {
                for child in args.children() {
                    if child.kind() == SyntaxKind::Label
                        && let Some(l) = child.cast::<ast::Label>()
                    {
                        push_unique(&mut needs.labels, l.get().to_string());
                    }
                }
            }
            // Only the arguments can contain more references; the callee was handled above.
            for child in node.children().skip(1) {
                collect_typst_needs(&child, defined, needs);
            }
            return;
        }
        SyntaxKind::Named => {
            // The first child is the argument name, not a reference.
            for (i, child) in node.children().enumerate() {
                if i == 0 && child.kind() == SyntaxKind::Ident {
                    continue;
                }
                if child.kind() == SyntaxKind::Colon {
                    continue;
                }
                collect_typst_needs(&child, defined, needs);
            }
            return;
        }
        SyntaxKind::Ident => {
            record_typst_name(node.leaf_text().as_str(), defined, needs);
            return;
        }
        _ => {}
    }
    for child in node.children() {
        collect_typst_needs(&child, defined, needs);
    }
}

const LATEX_BUILTINS: &[&str] = &[
    "Alph",
    "AtBeginDocument",
    "AtEndDocument",
    "Autocite",
    "Big",
    "Bigg",
    "Biggl",
    "Biggr",
    "Bigl",
    "Bigr",
    "Citeauthor",
    "Citep",
    "Citet",
    "Citeyear",
    "ClassError",
    "ClassWarning",
    "Cref",
    "DeclareMathOperator",
    "DeclareOption",
    "DeclareRobustCommand",
    "Delta",
    "ExecuteOptions",
    "Gamma",
    "Im",
    "LaTeX",
    "LaTeXe",
    "Lambda",
    "Leftarrow",
    "Leftrightarrow",
    "LoadClass",
    "NeedsTeXFormat",
    "Omega",
    "PackageError",
    "PackageWarning",
    "Parencite",
    "PassOptionsToClass",
    "PassOptionsToPackage",
    "Phi",
    "Pi",
    "ProcessOptions",
    "ProvidesPackage",
    "Psi",
    "Re",
    "RequirePackage",
    "Rightarrow",
    "Roman",
    "Sigma",
    "TeX",
    "Textcite",
    "Theta",
    "Upsilon",
    "Vert",
    "Xi",
    "addbibresource",
    "addchap",
    "addcontentsline",
    "addglobalbib",
    "addpart",
    "addsec",
    "addsectionbib",
    "addtocounter",
    "addtolength",
    "aleph",
    "allowbreak",
    "alph",
    "alpha",
    "and",
    "appendix",
    "approx",
    "arabic",
    "ast",
    "author",
    "autocite",
    "autoref",
    "bar",
    "baselineskip",
    "because",
    "begin",
    "beta",
    "beth",
    "bibdata",
    "bibitem",
    "bibliography",
    "bibliographystyle",
    "bibstyle",
    "big",
    "bigg",
    "biggl",
    "biggr",
    "bigl",
    "bigr",
    "bigskip",
    "boldsymbol",
    "break",
    "bullet",
    "cap",
    "caption",
    "captionof",
    "cdot",
    "cdots",
    "centering",
    "centerline",
    "chapter",
    "chi",
    "circ",
    "cite",
    "citep",
    "citestyle",
    "citet",
    "clearpage",
    "coloneqq",
    "color",
    "colorbox",
    "columnwidth",
    "cos",
    "cref",
    "csname",
    "cup",
    "date",
    "ddot",
    "ddots",
    "def",
    "delta",
    "det",
    "dfrac",
    "dim",
    "div",
    "documentclass",
    "dot",
    "dots",
    "ell",
    "emph",
    "emptyset",
    "end",
    "endcsname",
    "enquote",
    "ensuremath",
    "epsilon",
    "eqref",
    "equiv",
    "eta",
    "exists",
    "exp",
    "expandafter",
    "fbox",
    "fcolorbox",
    "fnsymbol",
    "footcite",
    "footnote",
    "footnotetext",
    "forall",
    "foreignlanguage",
    "frac",
    "framebox",
    "frenchspacing",
    "fussy",
    "gamma",
    "ge",
    "geometry",
    "geq",
    "hat",
    "hbar",
    "hfill",
    "hphantom",
    "href",
    "hrule",
    "hskip",
    "hspace",
    "hyperref",
    "ignorespaces",
    "imath",
    "in",
    "include",
    "includegraphics",
    "includeonly",
    "indent",
    "inf",
    "infty",
    "input",
    "int",
    "intertext",
    "iota",
    "item",
    "jmath",
    "kappa",
    "ker",
    "kern",
    "label",
    "lambda",
    "land",
    "langle",
    "lceil",
    "ldots",
    "le",
    "left",
    "leftarrow",
    "leftline",
    "leftrightarrow",
    "leq",
    "let",
    "lfloor",
    "lim",
    "line",
    "linebreak",
    "linewidth",
    "listoffigures",
    "listoftables",
    "llap",
    "ln",
    "log",
    "lor",
    "lower",
    "makeatletter",
    "makeatother",
    "makebox",
    "maketitle",
    "mapsto",
    "marginpar",
    "markboth",
    "markright",
    "mathbb",
    "mathbf",
    "mathcal",
    "mathfrak",
    "mathit",
    "mathrm",
    "mathsf",
    "mathstrut",
    "mathtt",
    "max",
    "mbox",
    "medskip",
    "mid",
    "min",
    "minisec",
    "mp",
    "mu",
    "nabla",
    "ne",
    "neg",
    "neq",
    "newblock",
    "newcommand",
    "newenvironment",
    "newgeometry",
    "newline",
    "newpage",
    "nexists",
    "nobreak",
    "nocite",
    "noindent",
    "notin",
    "nu",
    "oint",
    "omega",
    "operatorname",
    "oplus",
    "otimes",
    "overline",
    "overset",
    "pagebreak",
    "pagenumbering",
    "pageref",
    "pagestyle",
    "par",
    "paragraph",
    "parbox",
    "parencite",
    "parindent",
    "parskip",
    "part",
    "partial",
    "penalty",
    "phantom",
    "phantomsection",
    "phi",
    "pi",
    "pm",
    "prime",
    "printbibliography",
    "prod",
    "propto",
    "protect",
    "providecommand",
    "psi",
    "qquad",
    "quad",
    "raggedleft",
    "raggedright",
    "raise",
    "raisebox",
    "rangle",
    "rceil",
    "ref",
    "refstepcounter",
    "relax",
    "renewcommand",
    "renewenvironment",
    "resizebox",
    "rfloor",
    "rho",
    "right",
    "rightarrow",
    "rightline",
    "rlap",
    "roman",
    "rotatebox",
    "rule",
    "scalebox",
    "section",
    "selectlanguage",
    "setcounter",
    "setlength",
    "setmainfont",
    "setminus",
    "setmonofont",
    "setsansfont",
    "shortstack",
    "sigma",
    "sim",
    "simeq",
    "sin",
    "sloppy",
    "smallskip",
    "smash",
    "sout",
    "sqrt",
    "stackrel",
    "star",
    "stepcounter",
    "strut",
    "subparagraph",
    "subsection",
    "subset",
    "subseteq",
    "subsubsection",
    "subtitle",
    "sum",
    "sup",
    "supset",
    "supseteq",
    "tableofcontents",
    "tan",
    "tau",
    "texorpdfstring",
    "text",
    "textbf",
    "textcite",
    "textcolor",
    "textheight",
    "textit",
    "textmd",
    "textnormal",
    "textrm",
    "textsc",
    "textsf",
    "textsl",
    "textsubscript",
    "textsuperscript",
    "texttt",
    "textup",
    "textwidth",
    "tfrac",
    "thanks",
    "the",
    "therefore",
    "theta",
    "thispagestyle",
    "tilde",
    "times",
    "title",
    "to",
    "today",
    "triangleq",
    "typeout",
    "uline",
    "underline",
    "underset",
    "unskip",
    "upsilon",
    "url",
    "usepackage",
    "value",
    "varepsilon",
    "varnothing",
    "varphi",
    "varpi",
    "varrho",
    "varsigma",
    "vartheta",
    "vdots",
    "vec",
    "vert",
    "vfill",
    "vphantom",
    "vrule",
    "vskip",
    "vspace",
    "widehat",
    "widetilde",
    "xi",
    "zeta",
];

fn latex_builtin(name: &str) -> bool {
    LATEX_BUILTINS.contains(&name)
}

fn latex_needs(text: &str, _lang: Lang) -> BlockNeeds {
    let mut needs = BlockNeeds::default();
    for c in latex_tools::scan_citations(text) {
        push_unique(&mut needs.citations, c.key);
    }
    for r in latex_tools::references(text) {
        push_unique(&mut needs.labels, r.key);
    }
    let tokens = latex_tools::tokenize(text);
    let matches = tokens_matching(&tokens);
    let cite_commands: HashSet<String> =
        latex_tools::scan_citations(text).into_iter().map(|c| c.command.trim_end_matches('*').to_string()).collect();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.kind == TokenKind::ControlWord {
            let name = latex_command_name(text, tok);
            if name == "includegraphics" {
                let (_, next) = latex_command_atom(text, &tokens, &matches, i);
                let mut path = None;
                for k in i + 1..next.min(tokens.len()) {
                    if tokens[k].kind == TokenKind::GroupOpen
                        && let Some(close) = matches[k]
                    {
                        path = Some(text[tokens[k].range.end..tokens[close].range.start].trim().to_string());
                    }
                }
                if let Some(p) = path {
                    push_unique(&mut needs.images, p);
                }
                // Keep scanning inside arguments too.
                i += 1;
                continue;
            }
            let known = latex_builtin(&name) || cite_commands.contains(&name);
            if !known {
                push_unique(&mut needs.commands, name);
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    needs
}
