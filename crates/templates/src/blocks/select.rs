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
        BlockSyntax::Typst => doc_tools::placeholders(Lang::Typst, text)
            .into_iter()
            .map(|p| Marker { name: p.name, range: p.range })
            .collect(),
        BlockSyntax::Latex => doc_tools::placeholders(Lang::Latex, text)
            .into_iter()
            .map(|p| Marker { name: p.name, range: p.range })
            .collect(),
    }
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

fn extend_by_atoms(mut start: usize, mut end: usize, atoms: &[Range<usize>]) -> Range<usize> {
    loop {
        let mut changed = false;
        for atom in atoms {
            if atom.start < end && atom.end > start && (atom.start < start || atom.end > end) {
                if atom.start < start {
                    start = atom.start;
                }
                if atom.end > end {
                    end = atom.end;
                }
                changed = true;
            }
        }
        if !changed {
            return start..end;
        }
    }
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

fn typst_atom(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::FuncCall
            | SyntaxKind::Equation
            | SyntaxKind::Raw
            | SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem
            | SyntaxKind::Link
            | SyntaxKind::Ref
            | SyntaxKind::Label
            | SyntaxKind::Code
            | SyntaxKind::CodeBlock
            | SyntaxKind::ContentBlock
            | SyntaxKind::ModuleImport
            | SyntaxKind::ModuleInclude
            | SyntaxKind::SetRule
            | SyntaxKind::ShowRule
            | SyntaxKind::Conditional
            | SyntaxKind::ForLoop
            | SyntaxKind::WhileLoop
            | SyntaxKind::Contextual
            | SyntaxKind::LetBinding
            | SyntaxKind::Destructuring
            | SyntaxKind::DestructAssignment
            | SyntaxKind::Parenthesized
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Args
            | SyntaxKind::Ident
            | SyntaxKind::Str
            | SyntaxKind::Int
            | SyntaxKind::Float
            | SyntaxKind::Bool
            | SyntaxKind::None
            | SyntaxKind::Auto
    )
}

fn collect_typst_atoms(node: &LinkedNode, out: &mut Vec<Range<usize>>) {
    let kind = node.kind();
    if typst_atom(kind) {
        let mut range = node.range();
        // `#emph[x]` is a Hash sibling plus the expression: the command includes `#`.
        if node.prev_sibling_kind() == Some(SyntaxKind::Hash)
            && let Some(hash) = node.prev_sibling()
        {
            range.start = hash.range().start;
        }
        out.push(range);
    }
    if matches!(kind, SyntaxKind::Equation | SyntaxKind::Raw | SyntaxKind::CodeBlock) {
        return;
    }
    for child in node.children() {
        collect_typst_atoms(&child, out);
    }
}

fn typst_complete_range(doc: &str, start: usize, end: usize) -> Range<usize> {
    let root = typst_syntax::parse(doc);
    let mut atoms = Vec::new();
    collect_typst_atoms(&LinkedNode::new(&root), &mut atoms);
    let range = extend_by_atoms(start, end, &atoms);
    // If the selected source still has syntax errors, fall back to its paragraph.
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

struct EnvPair {
    begin_start: usize,
    begin_end: usize,
    end_start: usize,
    end_end: usize,
    whole: Range<usize>,
}

fn latex_analysis(text: &str) -> (Vec<Range<usize>>, Vec<EnvPair>) {
    let tokens = latex_tools::tokenize(text);
    let matches = tokens_matching(&tokens);
    let mut atoms: Vec<Range<usize>> = Vec::new();
    let mut pairs: Vec<EnvPair> = Vec::new();
    let mut stack: Vec<(String, usize, usize)> = Vec::new();
    // Open math delimiters: `$…$`, `$$…$$`, `\(…\)`, `\[…\]`.
    let mut math_atoms: Vec<usize> = Vec::new();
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
                    atoms.push(tok.range.start..tokens[close].range.end);
                }
                i += 1;
            }
            TokenKind::Verbatim => {
                atoms.push(tok.range.clone());
                i += 1;
            }
            TokenKind::ControlWord => {
                let name = latex_command_name(text, tok);
                if matches!(name.as_str(), "begin" | "end")
                    && let Some((env, close)) = latex_env_name(text, &tokens, &matches, i)
                {
                    let end = tokens[close].range.end;
                    atoms.push(tok.range.start..end);
                    if name == "begin" {
                        stack.push((env, tok.range.start, end));
                    } else if let Some(pos) = stack.iter().rposition(|(e, _, _)| e == &env) {
                        let (env, begin_start, begin_end) = stack.remove(pos);
                        let math = latex_math_env(&env);
                        let whole = begin_start..end;
                        pairs.push(EnvPair {
                            begin_start,
                            begin_end,
                            end_start: tok.range.start,
                            end_end: end,
                            whole: whole.clone(),
                        });
                        if math {
                            atoms.push(whole);
                        }
                    }
                    i = close + 1;
                    continue;
                }
                let (end, next) = latex_command_atom(text, &tokens, &matches, i);
                atoms.push(tok.range.start..end);
                i = next;
            }
            TokenKind::MathShift => {
                let raw = text.get(tok.range.clone()).unwrap_or("");
                match raw {
                    "$" => {
                        if let Some(start) = inline_open.take() {
                            atoms.push(start..tok.range.end);
                        } else {
                            inline_open = Some(tok.range.start);
                        }
                    }
                    "$$" => {
                        if let Some(start) = display_open.take() {
                            atoms.push(start..tok.range.end);
                        } else {
                            display_open = Some(tok.range.start);
                        }
                    }
                    "\\(" => paren_open.push(tok.range.start),
                    "\\)" => {
                        if let Some(start) = paren_open.pop() {
                            atoms.push(start..tok.range.end);
                        }
                    }
                    "\\[" => bracket_open.push(tok.range.start),
                    "\\]" => {
                        if let Some(start) = bracket_open.pop() {
                            atoms.push(start..tok.range.end);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    // An unclosed math shift runs to the end of the text.
    math_atoms.extend(inline_open);
    math_atoms.extend(display_open);
    math_atoms.extend(paren_open);
    math_atoms.extend(bracket_open);
    for start in math_atoms {
        atoms.push(start..text.len());
    }
    (atoms, pairs)
}

fn latex_complete_range(doc: &str, start: usize, end: usize) -> Range<usize> {
    let (atoms, pairs) = latex_analysis(doc);
    let mut s = start;
    let mut e = end;
    for _ in 0..8 {
        let atom_range = extend_by_atoms(s, e, &atoms);
        let (mut ns, mut ne) = (atom_range.start, atom_range.end);
        for p in &pairs {
            let intersects = p.whole.start < ne && p.whole.end > ns;
            if !intersects {
                continue;
            }
            let contains_whole = ns <= p.whole.start && ne >= p.whole.end;
            if contains_whole {
                continue;
            }
            let has_begin = ns <= p.begin_start && ne >= p.begin_end;
            let has_end = ns <= p.end_start && ne >= p.end_end;
            if has_begin && !has_end {
                ne = ne.max(p.whole.end);
            } else if has_end && !has_begin {
                ns = ns.min(p.whole.start);
            }
        }
        if ns == s && ne == e {
            break;
        }
        s = ns;
        e = ne;
    }
    extend_by_atoms(s, e, &atoms)
}

/// Check a selection in `doc` (bytes). Returns UTF-16 range, completeness,
/// syntax, canonical block text, suggested name, needs and fields.
pub fn check_bytes(lang: Lang, doc: &str, from: usize, to: usize) -> AppResult<BlockCheck> {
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
    let (syntax, text) = match source_plain(lang, selected) {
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

/// True when `text`, stored unescaped and escaped on render, prints the same in
/// Typst and LaTeX: plain words, smart quotes, dashes, accents and symbols like
/// `50 % of #1, a_b & $5`. ASCII `"` and a backtick mean different things in the
/// two engines and ASCII `--`/`---`/`''`/```` `` ```` become ligatures in LaTeX,
/// so those are not plain.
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
    let escaped = typst_tools::escape_markup(&normalized);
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

/// If the selection source is only literal text (escapes allowed), return what
/// the reader sees. Otherwise `None` (it has markup for its own language).
fn source_plain(lang: Lang, selected: &str) -> Option<String> {
    match lang {
        Lang::Typst => typst_source_plain(selected),
        Lang::Latex => latex_source_plain(selected),
    }
}

fn typst_source_plain(selected: &str) -> Option<String> {
    let root = typst_syntax::parse(selected);
    let mut out = String::new();
    if !typst_source_plain_node(&LinkedNode::new(&root), &mut out) {
        return None;
    }
    Some(out)
}

fn typst_source_plain_node(node: &LinkedNode, out: &mut String) -> bool {
    match node.kind() {
        SyntaxKind::Markup => node.children().all(|c| typst_source_plain_node(&c, out)),
        SyntaxKind::Text | SyntaxKind::Space | SyntaxKind::Parbreak => {
            out.push_str(node.leaf_text());
            true
        }
        SyntaxKind::Escape => {
            if let Some(e) = node.cast::<ast::Escape>() {
                out.push(e.get());
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

fn latex_source_plain(selected: &str) -> Option<String> {
    let tokens = latex_tools::tokenize(selected);
    let mut out = String::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.kind {
            TokenKind::Text => out.push_str(&selected[tok.range.clone()]),
            TokenKind::Whitespace => out.push_str(&selected[tok.range.clone()]),
            TokenKind::ControlSymbol => {
                let raw = &selected[tok.range.clone()];
                match raw {
                    "\\&" | "\\%" | "\\$" | "\\#" | "\\_" | "\\{" | "\\}" => out.push(raw.as_bytes()[1] as char),
                    "\\ " => out.push(' '),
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
                    _ => return None,
                };
                out.push(decoded);
                // Skip the empty group `{}` that escape_text writes after these.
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
    Some(out)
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

#[allow(unreachable_patterns)]
fn typst_builtin(name: &str) -> bool {
    matches!(
        name,
        "align"
            | "array"
            | "assert"
            | "auto"
            | "bibliography"
            | "block"
            | "bool"
            | "box"
            | "calc"
            | "circle"
            | "cite"
            | "colbreak"
            | "columns"
            | "context"
            | "counter"
            | "csv"
            | "datetime"
            | "dict"
            | "document"
            | "ellipse"
            | "emph"
            | "enum"
            | "eval"
            | "figure"
            | "float"
            | "footnote"
            | "for"
            | "grid"
            | "h"
            | "heading"
            | "hide"
            | "highlight"
            | "if"
            | "image"
            | "import"
            | "include"
            | "int"
            | "json"
            | "label"
            | "layout"
            | "line"
            | "linebreak"
            | "link"
            | "list"
            | "locate"
            | "lorem"
            | "luma"
            | "math"
            | "measure"
            | "metadata"
            | "move"
            | "none"
            | "numbering"
            | "outline"
            | "pad"
            | "page"
            | "pagebreak"
            | "panic"
            | "par"
            | "parbreak"
            | "path"
            | "place"
            | "polygon"
            | "query"
            | "quote"
            | "raw"
            | "read"
            | "rect"
            | "ref"
            | "regex"
            | "repeat"
            | "repr"
            | "rgb"
            | "rotate"
            | "scale"
            | "selector"
            | "set"
            | "show"
            | "smallcaps"
            | "stack"
            | "state"
            | "strike"
            | "str"
            | "strong"
            | "sub"
            | "super"
            | "sym"
            | "sys"
            | "table"
            | "terms"
            | "text"
            | "title"
            | "toml"
            | "type"
            | "underline"
            | "upper"
            | "v"
            | "while"
            | "xml"
            | "yaml"
            | "cmyk"
            | "color"
            | "oklab"
            | "oklch"
            | "gradient"
            | "pattern"
            | "stroke"
            | "tiling"
            | "lorem"
            | "emoji"
            | "dir"
            | "h"
            | "v"
            | "lower"
            | "abs"
            | "min"
            | "max"
            | "pow"
            | "sqrt"
            | "floor"
            | "ceil"
            | "round"
            | "clamp"
            | "fract"
            | "trunc"
            | "even"
            | "odd"
            | "sign"
            | "syntax"
    )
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
    collect_typst_needs(&LinkedNode::new(&root), &mut needs);
    needs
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

fn collect_typst_needs(node: &LinkedNode, needs: &mut BlockNeeds) {
    if node.kind() == SyntaxKind::FuncCall {
        let callee = node.children().find(|c| c.kind() == SyntaxKind::Ident);
        let name = callee.as_ref().map(|c| c.leaf_text().to_string()).unwrap_or_default();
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
        let root = name.split('.').next().unwrap_or(&name);
        if !root.is_empty()
            && !typst_builtin(root)
            && root.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        {
            push_unique(&mut needs.commands, name);
        }
    }
    if matches!(node.kind(), SyntaxKind::Equation | SyntaxKind::Raw | SyntaxKind::CodeBlock) {
        return;
    }
    for child in node.children() {
        collect_typst_needs(&child, needs);
    }
}

#[allow(unreachable_patterns)]
fn latex_builtin(name: &str) -> bool {
    matches!(
        name,
        "begin"
            | "end"
            | "item"
            | "label"
            | "ref"
            | "eqref"
            | "pageref"
            | "autoref"
            | "cref"
            | "Cref"
            | "cite"
            | "citep"
            | "citet"
            | "autocite"
            | "textcite"
            | "parencite"
            | "footcite"
            | "nocite"
            | "emph"
            | "textbf"
            | "textit"
            | "textsl"
            | "textsc"
            | "texttt"
            | "textrm"
            | "textsf"
            | "textup"
            | "textmd"
            | "textnormal"
            | "text"
            | "underline"
            | "uline"
            | "sout"
            | "enquote"
            | "footnote"
            | "footnotetext"
            | "caption"
            | "title"
            | "author"
            | "date"
            | "subtitle"
            | "thanks"
            | "marginpar"
            | "mbox"
            | "fbox"
            | "makebox"
            | "framebox"
            | "parbox"
            | "raisebox"
            | "centerline"
            | "leftline"
            | "rightline"
            | "phantom"
            | "hphantom"
            | "vphantom"
            | "shortstack"
            | "ensuremath"
            | "intertext"
            | "chapter"
            | "section"
            | "subsection"
            | "subsubsection"
            | "paragraph"
            | "subparagraph"
            | "part"
            | "addchap"
            | "addsec"
            | "addpart"
            | "minisec"
            | "captionof"
            | "href"
            | "url"
            | "textcolor"
            | "color"
            | "colorbox"
            | "fcolorbox"
            | "rotatebox"
            | "scalebox"
            | "resizebox"
            | "foreignlanguage"
            | "includegraphics"
            | "centering"
            | "raggedright"
            | "raggedleft"
            | "noindent"
            | "indent"
            | "par"
            | "newline"
            | "linebreak"
            | "newpage"
            | "clearpage"
            | "pagebreak"
            | "vspace"
            | "hspace"
            | "vfill"
            | "hfill"
            | "smallskip"
            | "medskip"
            | "bigskip"
            | "quad"
            | "qquad"
            | "ldots"
            | "dots"
            | "cdots"
            | "vdots"
            | "ddots"
            | "LaTeX"
            | "TeX"
            | "LaTeXe"
            | "today"
            | "maketitle"
            | "tableofcontents"
            | "listoffigures"
            | "listoftables"
            | "appendix"
            | "and"
            | "newblock"
            | "bibitem"
            | "bibliography"
            | "bibliographystyle"
            | "printbibliography"
            | "addbibresource"
            | "usepackage"
            | "documentclass"
            | "newcommand"
            | "renewcommand"
            | "providecommand"
            | "def"
            | "let"
            | "usepackage"
            | "hrule"
            | "vrule"
            | "rule"
            | "raise"
            | "lower"
            | "kern"
            | "hskip"
            | "vskip"
            | "relax"
            | "protect"
            | "ignorespaces"
            | "unskip"
            | "line"
            | "break"
            | "nobreak"
            | "allowbreak"
            | "penalty"
            | "strut"
            | "mathstrut"
            | "phantom"
            | "smash"
            | "rlap"
            | "llap"
            | "mp"
            | "the"
            | "expandafter"
            | "csname"
            | "endcsname"
            | "makeatletter"
            | "makeatother"
            | "AtBeginDocument"
            | "DeclareRobustCommand"
            | "DeclareMathOperator"
            | "selectlanguage"
            | "foreignlanguage"
            | "setlength"
            | "addtolength"
            | "setcounter"
            | "addtocounter"
            | "stepcounter"
            | "refstepcounter"
            | "value"
            | "arabic"
            | "roman"
            | "Roman"
            | "alph"
            | "Alph"
            | "fnsymbol"
            | "quad"
            | "textwidth"
            | "linewidth"
            | "columnwidth"
            | "textheight"
            | "baselineskip"
            | "parindent"
            | "parskip"
            | "frenchspacing"
            | "sloppy"
            | "fussy"
            | "texorpdfstring"
            | "hyperref"
            | "phantomsection"
            | "addcontentsline"
            | "markboth"
            | "markright"
            | "thispagestyle"
            | "pagestyle"
            | "pagenumbering"
            | "setmainfont"
            | "setsansfont"
            | "setmonofont"
            | "newgeometry"
            | "geometry"
            | "usepackage"
            | "RequirePackage"
            | "ProvidesPackage"
            | "NeedsTeXFormat"
            | "LoadClass"
            | "documentclass"
            | "PassOptionsToPackage"
            | "PassOptionsToClass"
            | "newcommand"
            | "renewcommand"
            | "newenvironment"
            | "renewenvironment"
            | "providecommand"
            | "DeclareOption"
            | "ProcessOptions"
            | "ExecuteOptions"
            | "AtEndDocument"
            | "AtBeginDocument"
            | "PackageWarning"
            | "ClassWarning"
            | "PackageError"
            | "ClassError"
            | "typeout"
            | "input"
            | "include"
            | "includeonly"
            | "bibdata"
            | "bibstyle"
            | "citestyle"
            | "printbibliography"
            | "addglobalbib"
            | "addsectionbib"
            | "autocite"
            | "Autocite"
            | "Textcite"
            | "Parencite"
            | "Citet"
            | "Citep"
            | "Citeauthor"
            | "Citeyear"
            | "textsc"
            | "textsuperscript"
            | "textsubscript"
            | "ensuremath"
            | "overset"
            | "underset"
            | "stackrel"
            | "frac"
            | "dfrac"
            | "tfrac"
            | "sqrt"
            | "sum"
            | "prod"
            | "int"
            | "oint"
            | "lim"
            | "log"
            | "ln"
            | "exp"
            | "sin"
            | "cos"
            | "tan"
            | "min"
            | "max"
            | "sup"
            | "inf"
            | "det"
            | "dim"
            | "ker"
            | "left"
            | "right"
            | "big"
            | "Big"
            | "bigg"
            | "Bigg"
            | "bigl"
            | "bigr"
            | "Bigl"
            | "Bigr"
            | "biggl"
            | "biggr"
            | "Biggl"
            | "Biggr"
            | "hat"
            | "bar"
            | "vec"
            | "tilde"
            | "dot"
            | "ddot"
            | "overline"
            | "widehat"
            | "widetilde"
            | "mathrm"
            | "mathbf"
            | "mathit"
            | "mathsf"
            | "mathtt"
            | "mathbb"
            | "mathcal"
            | "mathfrak"
            | "boldsymbol"
            | "operatorname"
            | "text"
            | "textrm"
            | "textbf"
            | "textit"
            | "alpha"
            | "beta"
            | "gamma"
            | "delta"
            | "epsilon"
            | "varepsilon"
            | "zeta"
            | "eta"
            | "theta"
            | "vartheta"
            | "iota"
            | "kappa"
            | "lambda"
            | "mu"
            | "nu"
            | "xi"
            | "pi"
            | "varpi"
            | "rho"
            | "varrho"
            | "sigma"
            | "varsigma"
            | "tau"
            | "upsilon"
            | "phi"
            | "varphi"
            | "chi"
            | "psi"
            | "omega"
            | "Gamma"
            | "Delta"
            | "Theta"
            | "Lambda"
            | "Xi"
            | "Pi"
            | "Sigma"
            | "Upsilon"
            | "Phi"
            | "Psi"
            | "Omega"
            | "cdot"
            | "times"
            | "div"
            | "pm"
            | "mp"
            | "le"
            | "leq"
            | "ge"
            | "geq"
            | "ne"
            | "neq"
            | "approx"
            | "equiv"
            | "sim"
            | "simeq"
            | "propto"
            | "in"
            | "notin"
            | "subset"
            | "subseteq"
            | "supset"
            | "supseteq"
            | "cup"
            | "cap"
            | "forall"
            | "exists"
            | "nexists"
            | "partial"
            | "nabla"
            | "infty"
            | "to"
            | "rightarrow"
            | "leftarrow"
            | "Rightarrow"
            | "Leftarrow"
            | "leftrightarrow"
            | "Leftrightarrow"
            | "mapsto"
            | "langle"
            | "rangle"
            | "lfloor"
            | "rfloor"
            | "lceil"
            | "rceil"
            | "mid"
            | "vert"
            | "Vert"
            | "setminus"
            | "emptyset"
            | "varnothing"
            | "neg"
            | "land"
            | "lor"
            | "oplus"
            | "otimes"
            | "star"
            | "ast"
            | "circ"
            | "bullet"
            | "prime"
            | "ell"
            | "hbar"
            | "imath"
            | "jmath"
            | "Re"
            | "Im"
            | "aleph"
            | "beth"
            | "therefore"
            | "because"
            | "triangleq"
            | "coloneqq"
            | "overset"
            | "underset"
    )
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
                i = next;
                continue;
            }
            let known = latex_builtin(&name) || cite_commands.contains(&name);
            if !known {
                push_unique(&mut needs.commands, name);
            }
            let (_, next) = latex_command_atom(text, &tokens, &matches, i);
            i = next;
            continue;
        }
        i += 1;
    }
    needs
}
