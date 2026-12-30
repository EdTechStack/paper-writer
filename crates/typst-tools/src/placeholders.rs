//! Block field markers (`⟦Name⟧`) in Typst markup: every marker outside math,
//! code and raw text, with its byte range. Names may contain escapes, so the
//! scanner reads neighbouring text-like siblings of one markup node together.

use std::ops::Range;

use typst_syntax::{LinkedNode, SyntaxKind, ast};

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

fn text_like(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Text
            | SyntaxKind::Space
            | SyntaxKind::SmartQuote
            | SyntaxKind::Shorthand
            | SyntaxKind::Escape
            | SyntaxKind::Colon
    )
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
        SyntaxKind::Markup => {
            scan_markup(node, text, out);
            // Nested markup (bold, headings, content blocks) still holds markers.
            for child in node.children() {
                if !text_like(child.kind()) {
                    collect(&child, text, out);
                }
            }
            return;
        }
        _ => {}
    }
    for child in node.children() {
        collect(&child, text, out);
    }
}

#[derive(Debug, Clone, Copy)]
struct DecodedChar {
    ch: char,
    start: usize,
    end: usize,
    escaped: bool,
}

fn append_decoded(node: &LinkedNode, text: &str, out: &mut Vec<DecodedChar>) {
    let range = node.range();
    if node.kind() == SyntaxKind::Escape
        && let Some(e) = node.cast::<ast::Escape>()
    {
        out.push(DecodedChar { ch: e.get(), start: range.start, end: range.end, escaped: true });
        return;
    }
    let Some(raw) = text.get(range.clone()) else { return };
    for (offset, ch) in raw.char_indices() {
        let start = range.start + offset;
        out.push(DecodedChar { ch, start, end: start + ch.len_utf8(), escaped: false });
    }
}

fn scan_markup(node: &LinkedNode, text: &str, out: &mut Vec<Placeholder>) {
    let mut run: Vec<DecodedChar> = Vec::new();
    let flush = |run: &mut Vec<DecodedChar>, out: &mut Vec<Placeholder>| {
        if !run.is_empty() {
            scan_run(run, out);
            run.clear();
        }
    };
    for child in node.children() {
        if text_like(child.kind()) {
            append_decoded(&child, text, &mut run);
        } else {
            flush(&mut run, out);
        }
    }
    flush(&mut run, out);
}

fn scan_run(chars: &[DecodedChar], out: &mut Vec<Placeholder>) {
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].ch == '⟦' && !chars[i].escaped {
            let mut j = i + 1;
            let mut close = None;
            while j < chars.len() {
                let c = chars[j].ch;
                if c == '⟧' && !chars[j].escaped {
                    close = Some(j);
                    break;
                }
                if (c == '⟦' && !chars[j].escaped) || c == '\n' || c == '\r' {
                    break;
                }
                j += 1;
            }
            if let Some(j) = close {
                let raw: String = chars[i + 1..j].iter().map(|c| c.ch).collect();
                if let Some(name) = field_name(&raw) {
                    out.push(Placeholder { name: name.to_string(), range: chars[i].start..chars[j].end });
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn names(src: &str) -> Vec<(String, Range<usize>)> {
        placeholders(src).into_iter().map(|p| (p.name, p.range)).collect()
    }

    #[test]
    fn finds_markers_split_across_text_siblings() {
        for (src, want) in [
            ("Dear ⟦Name⟧.", "Name"),
            ("A ⟦Date (DD.MM.YYYY)⟧ field.", "Date (DD.MM.YYYY)"),
            ("A ⟦First & last name⟧ field.", "First & last name"),
            ("A ⟦Start – end⟧ field.", "Start – end"),
            ("A ⟦Time: start⟧ field.", "Time: start"),
            ("A ⟦A -- B⟧ field.", "A -- B"),
            ("A ⟦It's fine⟧ field.", "It's fine"),
            ("A ⟦\"quoted\" name⟧ field.", "\"quoted\" name"),
            ("A ⟦A...B⟧ field.", "A...B"),
        ] {
            let got = names(src);
            assert_eq!(got.len(), 1, "{src}: {got:?}");
            assert_eq!(got[0].0, want, "{src}");
            let raw = &src[got[0].1.clone()];
            assert!(raw.starts_with('⟦') && raw.ends_with('⟧'), "{src}: {raw:?}");
        }
    }

    #[test]
    fn reads_escaped_names_back_as_plain_text() {
        let cases = [
            (r"⟦employee\_id⟧", "employee_id"),
            (r"⟦\$ amount⟧", "$ amount"),
            (r"⟦Discount %⟧", "Discount %"),
            (r"⟦a\#b\@c\<d⟧", "a#b@c<d"),
            (r"⟦First \& last⟧", "First & last"),
            (r"⟦a\\b⟧", r"a\b"),
        ];
        for (src, want) in cases {
            let got = names(src);
            assert_eq!(got.len(), 1, "{src}: {got:?}");
            assert_eq!(got[0].0, want, "{src}");
            assert_eq!(&src[got[0].1.clone()], src);
        }
    }

    #[test]
    fn ignores_math_code_raw_and_invalid_markers() {
        for src in [
            "$⟦Date (DD.MM.YYYY)⟧$",
            "`⟦First & last name⟧`",
            "#{ let x = \"⟦Name⟧\" }",
            r#"#text("⟦Name⟧")"#,
            "⟦⟧",
            "⟦   ⟧",
            "⟦a{b}⟧",
            "⟦a\nb⟧",
            r"⟦open",
            r"\⟦escaped⟧",
        ] {
            assert!(placeholders(src).is_empty(), "{src}: {:?}", placeholders(src));
        }
        let nested = "See #footnote[⟦Note text⟧] and *⟦Strong name⟧*.";
        let got = names(nested);
        assert_eq!(got.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Note text", "Strong name"]);
    }
}
