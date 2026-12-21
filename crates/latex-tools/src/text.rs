//! Plain text and escaping helpers.

use std::ops::Range;

use crate::syntax::{args_from, command_name};
use crate::token::{self, TokenKind};

/// Readable text of a LaTeX fragment (commands stripped, accents decoded).
pub fn plain_text(text: &str) -> String {
    let tokens = token::tokenize(text);
    let mut skipped: Vec<Range<usize>> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if is_accent_word(name) {
            continue;
        }
        let max = if matches!(name, "newcommand" | "renewcommand" | "providecommand") { 3 } else { 1 };
        let mut required = 0usize;
        for arg in args_from(&tokens, text, i + 1, max) {
            let keep = if arg.optional {
                false
            } else {
                let keep = crate::analysis::keeps_required_arg(name, required);
                required += 1;
                keep
            };
            if !keep {
                skipped.push(arg.whole);
            }
        }
    }

    let mut out = String::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let token = &tokens[i];
        if matches!(token.kind, TokenKind::Comment | TokenKind::Verbatim) {
            i += 1;
            continue;
        }
        if token.kind != TokenKind::Text && overlaps(&skipped, &token.range) {
            i += 1;
            continue;
        }
        match token.kind {
            TokenKind::Text => {
                for (offset, c) in text[token.range.clone()].char_indices() {
                    let at = token.range.start + offset;
                    if !skipped.iter().any(|r| r.start <= at && at < r.end) {
                        out.push(c);
                    }
                }
            }
            TokenKind::Whitespace => out.push(' '),
            TokenKind::GroupOpen | TokenKind::GroupClose | TokenKind::BracketOpen | TokenKind::BracketClose => {}
            TokenKind::MathShift => {}
            TokenKind::Comment | TokenKind::Verbatim => {}
            TokenKind::ControlWord => {
                let name = command_name(text, &tokens, i);
                if let Some(expanded) = letter(name) {
                    out.push_str(expanded);
                    // TeX swallows a space that directly follows a control word.
                    if let Some(next) = tokens.get(i + 1)
                        && next.kind == TokenKind::Whitespace
                    {
                        skipped.push(next.range.clone());
                    }
                } else if is_accent_word(name) {
                    let args = args_from(&tokens, text, i + 1, 1);
                    if let Some(arg) = args.first() {
                        let raw = text[arg.content.clone()].trim();
                        if let Some(c) = first_letter(raw) {
                            out.push(decode_accent(name.chars().next().unwrap_or(' '), c).unwrap_or(c));
                            skipped.push(arg.whole.clone());
                        }
                    }
                }
            }
            TokenKind::ControlSymbol => {
                let raw = &text[token.range.clone()];
                let symbol = raw.strip_prefix('\\').unwrap_or(raw);
                if is_accent(symbol) {
                    // `\"a` (accent command followed by a base character).
                    let mut j = i + 1;
                    while j < tokens.len() && tokens[j].kind == TokenKind::Whitespace {
                        j += 1;
                    }
                    if let Some(next) = tokens.get(j) {
                        match next.kind {
                            TokenKind::Text => {
                                if let Some(c) = text[next.range.clone()].chars().next() {
                                    out.push(decode_accent(symbol.chars().next().unwrap_or(' '), c).unwrap_or(c));
                                    skipped.push(next.range.start..next.range.start + c.len_utf8());
                                }
                            }
                            TokenKind::GroupOpen => {
                                if let Some(inner) = tokens.get(j + 1)
                                    && inner.kind == TokenKind::Text
                                    && let Some(c) = text[inner.range.clone()].chars().next()
                                {
                                    out.push(decode_accent(symbol.chars().next().unwrap_or(' '), c).unwrap_or(c));
                                    skipped.push(inner.range.start..inner.range.start + c.len_utf8());
                                }
                            }
                            _ => {}
                        }
                    }
                } else if let Some(s) = control_symbol_text(symbol) {
                    out.push_str(s);
                }
            }
        }
        i += 1;
    }
    collapse(&out)
}

fn overlaps(ranges: &[Range<usize>], r: &Range<usize>) -> bool {
    ranges.iter().any(|x| x.start < r.end && r.start < x.end)
}

fn first_letter(raw: &str) -> Option<char> {
    let raw = raw.trim().strip_prefix('\\').unwrap_or(raw.trim());
    raw.chars().next()
}

fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() || c == '~' {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out.replace("---", "\u{2014}").replace("--", "\u{2013}").replace("``", "\u{201c}").replace("''", "\u{201d}")
}

fn is_accent(symbol: &str) -> bool {
    matches!(symbol, "'" | "`" | "\"" | "^" | "~" | "=" | "." | "-")
}

fn is_accent_word(name: &str) -> bool {
    matches!(name, "c" | "v" | "u" | "H" | "d" | "b" | "r" | "t" | "k" | "=" | "." | "'" | "`" | "^" | "\"")
}

fn letter(name: &str) -> Option<&'static str> {
    match name {
        "ss" => Some("ß"),
        "ae" => Some("æ"),
        "AE" => Some("Æ"),
        "oe" => Some("œ"),
        "OE" => Some("Œ"),
        "aa" => Some("å"),
        "AA" => Some("Å"),
        "o" => Some("ø"),
        "O" => Some("Ø"),
        "l" => Some("ł"),
        "L" => Some("Ł"),
        "i" => Some("ı"),
        "j" => Some("ȷ"),
        "LaTeX" => Some("LaTeX"),
        "TeX" => Some("TeX"),
        "LaTeXe" => Some("LaTeX2e"),
        "ldots" | "dots" => Some("…"),
        "textendash" => Some("–"),
        "textemdash" => Some("—"),
        "textbackslash" => Some("\\"),
        "textasciitilde" => Some("~"),
        "textasciicircum" => Some("^"),
        _ => None,
    }
}

fn control_symbol_text(symbol: &str) -> Option<&'static str> {
    match symbol {
        "%" => Some("%"),
        "&" => Some("&"),
        "_" => Some("_"),
        "#" => Some("#"),
        "$" => Some("$"),
        "{" => Some("{"),
        "}" => Some("}"),
        " " => Some(" "),
        "\\" => Some(" "),
        "," | ";" | ":" | "!" => Some(" "),
        "-" => Some(""),
        "/" => Some(""),
        _ => None,
    }
}

/// Decode `\'a`-style accents into precomposed characters where possible.
fn decode_accent(accent: char, base: char) -> Option<char> {
    let lower = base.to_ascii_lowercase();
    let table: Option<char> = match (lower, accent) {
        ('a', '\'') => Some('á'),
        ('a', '`') => Some('à'),
        ('a', '^') => Some('â'),
        ('a', '"') => Some('ä'),
        ('a', '~') => Some('ã'),
        ('a', '=') => Some('ā'),
        ('a', '.') => Some('ȧ'),
        ('a', 'u') => Some('ă'),
        ('a', 'v') => Some('ǎ'),
        ('a', 'r') => Some('å'),
        ('a', 'k') => Some('ą'),
        ('c', '\'') => Some('ć'),
        ('c', '`') => Some('ĉ'),
        ('c', '^') => Some('ĉ'),
        ('c', 'v') => Some('č'),
        ('c', '.') => Some('ċ'),
        ('c', 'c') => Some('ç'),
        ('c', 'k') => Some('ç'),
        ('d', '\'') => Some('ď'),
        ('d', 'v') => Some('ď'),
        ('e', '\'') => Some('é'),
        ('e', '`') => Some('è'),
        ('e', '^') => Some('ê'),
        ('e', '"') => Some('ë'),
        ('e', '=') => Some('ē'),
        ('e', '.') => Some('ė'),
        ('e', 'u') => Some('ĕ'),
        ('e', 'v') => Some('ě'),
        ('e', 'k') => Some('ę'),
        ('g', '^') => Some('ĝ'),
        ('g', 'u') => Some('ğ'),
        ('g', '.') => Some('ġ'),
        ('h', '^') => Some('ĥ'),
        ('h', 'v') => Some('ȟ'),
        ('i', '\'') => Some('í'),
        ('i', '`') => Some('ì'),
        ('i', '^') => Some('î'),
        ('i', '"') => Some('ï'),
        ('i', '~') => Some('ĩ'),
        ('i', '=') => Some('ī'),
        ('i', 'u') => Some('ĭ'),
        ('i', 'v') => Some('ǐ'),
        ('i', 'k') => Some('į'),
        ('j', '^') => Some('ĵ'),
        ('k', 'v') => Some('ǩ'),
        ('l', '\'') => Some('ĺ'),
        ('l', 'v') => Some('ľ'),
        ('l', '.') => Some('ĺ'),
        ('n', '\'') => Some('ń'),
        ('n', '`') => Some('ǹ'),
        ('n', '~') => Some('ñ'),
        ('n', 'v') => Some('ň'),
        ('n', 'k') => Some('ń'),
        ('o', '\'') => Some('ó'),
        ('o', '`') => Some('ò'),
        ('o', '^') => Some('ô'),
        ('o', '"') => Some('ö'),
        ('o', '~') => Some('õ'),
        ('o', '=') => Some('ō'),
        ('o', 'u') => Some('ŏ'),
        ('o', 'v') => Some('ǒ'),
        ('o', 'H') => Some('ő'),
        ('o', 'k') => Some('ó'),
        ('r', '\'') => Some('ŕ'),
        ('r', 'v') => Some('ř'),
        ('r', 'k') => Some('ŕ'),
        ('s', '\'') => Some('ś'),
        ('s', '^') => Some('ŝ'),
        ('s', 'v') => Some('š'),
        ('s', '.') => Some('ṡ'),
        ('s', 'c') => Some('ş'),
        ('s', 'k') => Some('ś'),
        ('t', '\'') => Some('ť'),
        ('t', 'v') => Some('ť'),
        ('t', 'c') => Some('ţ'),
        ('u', '\'') => Some('ú'),
        ('u', '`') => Some('ù'),
        ('u', '^') => Some('û'),
        ('u', '"') => Some('ü'),
        ('u', '~') => Some('ũ'),
        ('u', '=') => Some('ū'),
        ('u', 'u') => Some('ŭ'),
        ('u', 'v') => Some('ǔ'),
        ('u', 'H') => Some('ű'),
        ('u', 'k') => Some('ų'),
        ('w', '^') => Some('ŵ'),
        ('y', '\'') => Some('ý'),
        ('y', '^') => Some('ŷ'),
        ('y', '"') => Some('ÿ'),
        ('z', '\'') => Some('ź'),
        ('z', '.') => Some('ż'),
        ('z', 'v') => Some('ž'),
        ('z', 'k') => Some('ź'),
        _ => None,
    };
    table.map(|c| if base.is_ascii_uppercase() { c.to_uppercase().next().unwrap_or(c) } else { c })
}

/// Strict plain text of a simple TeX fragment (`vs.\ `, `\\`, accents, escaped
/// specials, dashes, quotes). `None` when it holds anything else (macros,
/// math, text commands): the form keeps such a value as code.
pub fn tex_to_plain(src: &str) -> Option<String> {
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < src.len() {
        let c = src[i..].chars().next()?;
        match c {
            '\\' => {
                let next = src[i + 1..].chars().next()?;
                match next {
                    '\\' => {
                        out.push('\n');
                        i += 2;
                        // `\\[2ex]` — drop the optional vertical space.
                        if src[i..].starts_with('[')
                            && let Some(end) = src[i..].find(']')
                        {
                            i += end + 1;
                        }
                    }
                    ' ' => {
                        out.push(' ');
                        i += 2;
                    }
                    '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                        out.push(next);
                        i += 2;
                    }
                    ',' | ';' | ':' | '!' => {
                        out.push(' ');
                        i += 2;
                    }
                    '-' | '/' => i += 2,
                    '\'' | '`' | '"' | '^' | '~' | '=' | '.' => {
                        let (base, used) = accent_base(&src[i + 2..])?;
                        i += 2 + used;
                        out.push(decode_accent(next, base)?);
                    }
                    _ if next.is_ascii_alphabetic() => {
                        let start = i + 1;
                        let mut end = start;
                        while end < src.len() && src.as_bytes()[end].is_ascii_alphabetic() {
                            end += 1;
                        }
                        let name = &src[start..end];
                        i = end;
                        if is_accent_word(name) {
                            let (base, used) = accent_base(&src[i..])?;
                            i += used;
                            out.push(decode_accent(name.chars().next()?, base)?);
                        } else {
                            let text = letter(name)?;
                            out.push_str(text);
                            // TeX swallows one space after a control word.
                            if src[i..].starts_with(' ') {
                                i += 1;
                            }
                        }
                    }
                    _ => return None,
                }
            }
            '~' => {
                out.push(' ');
                i += 1;
            }
            '{' | '}' => i += 1,
            '$' | '%' | '&' | '#' | '_' | '^' => return None,
            other => {
                out.push(other);
                i += other.len_utf8();
            }
        }
    }
    Some(clean_plain(out))
}

/// Base character of an accent (`u` in `\"u`, `{u}` in `\"{u}`).
fn accent_base(rest: &str) -> Option<(char, usize)> {
    let mut chars = rest.chars();
    let first = chars.next()?;
    if first != '{' {
        if first.is_whitespace() || matches!(first, '\\' | '}' | '$' | '~') {
            return None;
        }
        return Some((first, first.len_utf8()));
    }
    let base = chars.next()?;
    if base == '\\' || base == '}' || chars.next()? != '}' {
        return None;
    }
    Some((base, 1 + base.len_utf8() + 1))
}

/// Collapse source whitespace, decode typographic dashes and quotes.
fn clean_plain(s: String) -> String {
    let mut lines: Vec<String> = s
        .replace("\r\n", "\n")
        .split('\n')
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut space = false;
            for c in line.chars() {
                if c == ' ' || c == '\t' {
                    space = true;
                    continue;
                }
                if space && !out.is_empty() {
                    out.push(' ');
                }
                space = false;
                out.push(c);
            }
            out
        })
        .collect();
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
        .join("\n")
        .replace("---", "\u{2014}")
        .replace("--", "\u{2013}")
        .replace("``", "\u{201c}")
        .replace("''", "\u{201d}")
}

/// Write plain text as simple TeX: newlines become `\\`, specials are escaped,
/// non-ASCII stays UTF-8 (inputenc, LuaLaTeX and XeLaTeX all accept it).
pub fn plain_to_tex(text: &str) -> String {
    text.replace("\r\n", "\n").split('\n').map(escape_text).collect::<Vec<_>>().join("\\\\")
}

/// Escape user text for LaTeX: `& % $ # _ { } ~ ^ \`.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_title_fields() {
        assert_eq!(
            tex_to_plain(r"Sparse vs.\ Dense Retrieval: A Survey").as_deref(),
            Some("Sparse vs. Dense Retrieval: A Survey")
        );
        assert_eq!(
            tex_to_plain(r#"Lena Hoffmann\\University of M\"unster"#).as_deref(),
            Some("Lena Hoffmann\nUniversity of Münster")
        );
        assert_eq!(
            tex_to_plain(r"Seminar on Information Retrieval\\Winter 2026/27").as_deref(),
            Some("Seminar on Information Retrieval\nWinter 2026/27")
        );
    }

    #[test]
    fn decodes_accents_both_forms_and_letters() {
        for (src, want) in [
            (r#"M\"unster"#, "Münster"),
            (r#"M\"{u}nster"#, "Münster"),
            (r#"{\"u}ber"#, "über"),
            (r#"Caf\'e"#, "Café"),
            (r#"Caf\`e"#, "Cafè"),
            (r#"C\^ote"#, "Côte"),
            (r#"Se\~nor"#, "Señor"),
            (r#"Fran\c{c}ois"#, "François"),
            (r#"Stra\ss e"#, "Straße"),
            (r#"S\o ren"#, "Søren"),
            (r#"M\aa l"#, "Mål"),
        ] {
            assert_eq!(tex_to_plain(src).as_deref(), Some(want), "{src}");
        }
    }

    #[test]
    fn decodes_specials_dashes_and_quotes() {
        assert_eq!(tex_to_plain(r"A \& B, 100\% \$5 \#1 x\_y \{z\}").as_deref(), Some("A & B, 100% $5 #1 x_y {z}"));
        assert_eq!(tex_to_plain("a--b---c").as_deref(), Some("a–b—c"));
        assert_eq!(tex_to_plain("``quoted''").as_deref(), Some("“quoted”"));
        assert_eq!(tex_to_plain(r"a~b").as_deref(), Some("a b"));
    }

    #[test]
    fn rejects_anything_that_is_not_plain_text() {
        for src in [r"\textbf{Bold}", r"$x+y$", r"\emph{x}", r"A & B", r"\cite{key}", r"\foo bar", r"{\bf x}"] {
            assert_eq!(tex_to_plain(src), None, "{src}");
        }
    }

    #[test]
    fn plain_and_tex_round_trip() {
        for plain in [
            "Sparse vs. Dense Retrieval",
            "Lena Hoffmann\nUniversity of Münster",
            "A & B, 100% $5 #1 x_y {z}",
            "tilde ~ and caret ^ and backslash \\",
            "Grüße aus Münster — 2027",
        ] {
            let tex = plain_to_tex(plain);
            assert_eq!(tex_to_plain(&tex).as_deref(), Some(plain), "{plain:?} -> {tex:?}");
        }
    }
}
