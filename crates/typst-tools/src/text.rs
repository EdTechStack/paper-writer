//! Plain-text extraction and escaping helpers.

use typst_syntax::{SyntaxKind, SyntaxNode, ast};

/// Plain text of a markup node (markup stripped, whitespace collapsed).
pub fn plain_text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    push_plain(node, &mut out);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn push_plain(node: &SyntaxNode, out: &mut String) {
    match node.kind() {
        SyntaxKind::Text | SyntaxKind::Link | SyntaxKind::SmartQuote | SyntaxKind::RefMarker => {
            out.push_str(node.leaf_text())
        }
        SyntaxKind::Space | SyntaxKind::Linebreak | SyntaxKind::Parbreak => out.push(' '),
        SyntaxKind::Escape => {
            if let Some(e) = node.cast::<ast::Escape>() {
                out.push(e.get());
            }
        }
        SyntaxKind::Shorthand => {
            if let Some(s) = node.cast::<ast::Shorthand>() {
                out.push(s.get());
            }
        }
        SyntaxKind::Raw => {
            if let Some(r) = node.cast::<ast::Raw>() {
                let lines: Vec<_> = r.lines().map(|l| l.get().to_string()).collect();
                out.push_str(&lines.join(" "));
            }
        }
        SyntaxKind::Equation => {
            let src = node.full_text();
            out.push_str(src.trim_matches('$').trim());
        }
        SyntaxKind::Markup | SyntaxKind::Strong | SyntaxKind::Emph | SyntaxKind::ContentBlock | SyntaxKind::Ref => {
            for c in node.children() {
                push_plain(c, out);
            }
        }
        _ => {}
    }
}

/// Collect the prose of `node` into `out`: markup `Text` (incl. markup inside
/// content blocks of code, e.g. captions), with non-prose elements replaced by
/// a space so they separate words.
pub(crate) fn collect_prose(node: &SyntaxNode, out: &mut String) {
    match node.kind() {
        SyntaxKind::Text => out.push_str(node.leaf_text()),
        SyntaxKind::SmartQuote => out.push_str(node.leaf_text()),
        SyntaxKind::Escape => match node.cast::<ast::Escape>().map(|e| e.get()) {
            Some(c) if !c.is_whitespace() => out.push(c),
            _ => out.push(' '),
        },
        SyntaxKind::Shorthand => match node.cast::<ast::Shorthand>().map(|s| s.get()) {
            // `~` (nbsp), `-?` (soft hyphen) and dashes separate or join.
            Some('\u{ad}') => {}
            Some(c) if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        },
        // Containers whose descendants may hold prose.
        SyntaxKind::Markup
        | SyntaxKind::Strong
        | SyntaxKind::Emph
        | SyntaxKind::Heading
        | SyntaxKind::ListItem
        | SyntaxKind::EnumItem
        | SyntaxKind::TermItem
        | SyntaxKind::ContentBlock
        // Code containers: only their content blocks contribute.
        | SyntaxKind::FuncCall
        | SyntaxKind::Args
        | SyntaxKind::Named
        | SyntaxKind::Array
        | SyntaxKind::Parenthesized
        | SyntaxKind::Code
        | SyntaxKind::CodeBlock
        | SyntaxKind::Conditional
        | SyntaxKind::ForLoop
        | SyntaxKind::WhileLoop
        | SyntaxKind::Contextual
        | SyntaxKind::ShowRule => {
            out.push(' ');
            for c in node.children() {
                collect_prose(c, out);
            }
            out.push(' ');
        }
        _ => out.push(' '),
    }
}

/// Escape a plain text fragment so it renders literally in markup (`*`, `_`,
/// `#`, `@`, …). Fragments keep their leading and trailing spaces; line breaks
/// become spaces. This is what headings, outline entries and diff markup use.
pub fn escape_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' | '*' | '_' | '#' | '$' | '@' | '<' | '[' | ']' | '`' | '~' => {
                out.push('\\');
                out.push(c);
            }
            // Comments (`//`, `/*`) and shorthands (`--`, `-?`, `-1` minus, `...`).
            '/' if matches!(chars.peek(), Some('/') | Some('*')) => {
                out.push('\\');
                out.push(c);
            }
            '-' if chars.peek().is_some_and(|n| matches!(n, '-' | '?' | '0'..='9')) => {
                out.push('\\');
                out.push(c);
            }
            '.' if chars.clone().take(2).eq(['.', '.']) => {
                out.push('\\');
                out.push(c);
            }
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// Escape a plain block: paragraphs stay paragraphs (one blank line between
/// them), line breaks inside a paragraph become spaces, and line-start markup
/// (`=`, `-`, `+`, `/`, `1.`) is escaped too.
pub fn escape_markup_blocks(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut paragraphs: Vec<String> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let flush = |lines: &mut Vec<&str>, paragraphs: &mut Vec<String>| {
        if !lines.is_empty() {
            let joined = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
            paragraphs.push(escape_paragraph(&joined));
            lines.clear();
        }
    };
    for line in normalized.split('\n') {
        if line.trim().is_empty() {
            flush(&mut lines, &mut paragraphs);
        } else {
            lines.push(line);
        }
    }
    flush(&mut lines, &mut paragraphs);
    paragraphs.join("\n\n")
}

fn escape_paragraph(text: &str) -> String {
    let indent = text.len() - text.trim_start_matches([' ', '\t']).len();
    let body = &text[indent..];
    // Byte offset in `body` of the character that needs a backslash only
    // because it starts a line/paragraph.
    let mut start_escape = None;
    if body.starts_with(['=', '-', '+', '/']) {
        start_escape = Some(0);
    } else {
        let digits = body.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && body.as_bytes().get(digits) == Some(&b'.') {
            let after = body[digits + 1..].chars().next();
            if after.is_none_or(char::is_whitespace) {
                start_escape = Some(digits);
            }
        }
    }
    let mut out = String::with_capacity(text.len() + 8);
    out.push_str(&text[..indent]);
    let mut chars = body.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if start_escape == Some(at) {
            out.push('\\');
            out.push(c);
            continue;
        }
        match c {
            '\\' | '*' | '_' | '#' | '$' | '@' | '<' | '[' | ']' | '`' | '~' => {
                out.push('\\');
                out.push(c);
            }
            // Comments (`//`, `/*`) and shorthands (`--`, `-?`, `-1` minus, `...`).
            '/' if matches!(chars.peek().map(|(_, c)| c), Some('/') | Some('*')) => {
                out.push('\\');
                out.push(c);
            }
            '-' if chars.peek().is_some_and(|(_, n)| matches!(n, '-' | '?' | '0'..='9')) => {
                out.push('\\');
                out.push(c);
            }
            '.' if chars.clone().take(2).map(|(_, c)| c).eq(['.', '.']) => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Render `s` as a Typst string literal (`"…"` with escapes).
pub fn escape_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
