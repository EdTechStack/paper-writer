//! Block field markers (`⟦Name⟧`) in Typst markup: every marker outside math,
//! code and raw text, with its byte range.

use std::ops::Range;

use typst_syntax::{LinkedNode, SyntaxKind};

/// Longest field name people can use, in characters.
pub const FIELD_NAME_MAX: usize = 80;

/// One `⟦Name⟧` marker. `range` covers the brackets and the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    pub name: String,
    pub range: Range<usize>,
}

/// Every field marker in `text`, in source order. Math (`$…$`), code blocks
/// (`#{…}`), raw text and code expressions are left alone.
pub fn placeholders(text: &str) -> Vec<Placeholder> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    collect(&LinkedNode::new(&root), text, &mut out);
    out
}

fn collect(node: &LinkedNode, text: &str, out: &mut Vec<Placeholder>) {
    match node.kind() {
        SyntaxKind::Equation
        | SyntaxKind::Math
        | SyntaxKind::MathText
        | SyntaxKind::Raw
        | SyntaxKind::CodeBlock
        | SyntaxKind::RawLang
        | SyntaxKind::RawDelim => return,
        SyntaxKind::Text => {
            let range = node.range();
            if let Some(slice) = text.get(range.clone()) {
                scan_markers(slice, range.start, &mut |name, range| {
                    out.push(Placeholder { name, range });
                });
            }
            return;
        }
        _ => {}
    }
    for child in node.children() {
        collect(&child, text, out);
    }
}

/// Validation shared by every marker scanner: trimmed, non-empty, no brackets
/// or braces, no line breaks, no control characters, bounded length.
pub(crate) fn field_name(raw: &str) -> Option<&str> {
    if raw.contains(['⟦', '⟧', '{', '}', '\n', '\r']) || raw.chars().any(char::is_control) {
        return None;
    }
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > FIELD_NAME_MAX {
        return None;
    }
    Some(name)
}

/// Scan one plain text slice for `⟦Name⟧` markers; ranges are relative to `slice`.
pub(crate) fn scan_markers(slice: &str, base: usize, f: &mut impl FnMut(String, Range<usize>)) {
    let mut at = 0;
    while let Some(rel) = slice[at..].find('⟦') {
        let open = at + rel;
        let after = open + '⟦'.len_utf8();
        let Some(close_rel) = slice[after..].find('⟧') else { break };
        let close = after + close_rel;
        let raw = &slice[after..close];
        if raw.contains('⟦') {
            at = after;
            continue;
        }
        if let Some(name) = field_name(raw) {
            let end = close + '⟧'.len_utf8();
            f(name.to_string(), base + open..base + end);
        }
        at = close + '⟧'.len_utf8();
    }
}
