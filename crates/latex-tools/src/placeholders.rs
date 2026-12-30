//! Block field markers (`⟦Name⟧`) in LaTeX: every marker outside math,
//! verbatim/code and commands, with its byte range.

use std::ops::Range;

use crate::syntax::matching;
use crate::token::{Token, TokenKind, tokenize};

/// Longest field name people can use, in characters.
pub const FIELD_NAME_MAX: usize = 80;

/// One `⟦Name⟧` marker. `range` covers the brackets and the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    pub name: String,
    pub range: Range<usize>,
}

/// Environments whose body is math (a marker inside is never a field).
const MATH_ENVIRONMENTS: &[&str] = &[
    "math",
    "displaymath",
    "equation",
    "equation*",
    "align",
    "align*",
    "alignat",
    "alignat*",
    "flalign",
    "flalign*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "eqnarray",
    "eqnarray*",
    "split",
    "cases",
    "matrix",
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "smallmatrix",
];

/// Every field marker in `text`, in source order. Math (`$…$`, `$$…$$`,
/// `\(…\)`, `\[…\]`, math environments), verbatim (`\verb`, verbatim-like
/// environments), comments and control sequences break the scan; braces cannot
/// be part of a field name.
fn blocked_mask(text: &str) -> Vec<bool> {
    let tokens = tokenize(text);
    let mut blocked = vec![false; text.len()];
    let mut i = 0usize;
    let mut inline_dollar = false;
    let mut display_dollar = false;
    let mut paren_math = 0usize;
    let mut bracket_math = 0usize;
    let mut math_envs: Vec<bool> = Vec::new();
    while i < tokens.len() {
        let tok = &tokens[i];
        let in_math =
            inline_dollar || display_dollar || paren_math > 0 || bracket_math > 0 || math_envs.iter().any(|m| *m);
        match tok.kind {
            TokenKind::Comment | TokenKind::Verbatim => {
                mark(&mut blocked, &tok.range);
                i += 1;
            }
            TokenKind::MathShift => {
                match text.get(tok.range.clone()).unwrap_or("") {
                    "$" if !display_dollar => inline_dollar = !inline_dollar,
                    "$$" if !inline_dollar => display_dollar = !display_dollar,
                    "\\(" => paren_math += 1,
                    "\\)" => paren_math = paren_math.saturating_sub(1),
                    "\\[" => bracket_math += 1,
                    "\\]" => bracket_math = bracket_math.saturating_sub(1),
                    _ => {}
                }
                mark(&mut blocked, &tok.range);
                i += 1;
            }
            TokenKind::ControlWord if matches!(command_name(text, &tokens, i).as_str(), "begin" | "end") => {
                if let Some((env, close)) = environment(text, &tokens, i) {
                    let range = tok.range.start..tokens[close].range.end;
                    let is_math = MATH_ENVIRONMENTS.contains(&env.as_str());
                    mark(&mut blocked, &range);
                    if command_name(text, &tokens, i) == "begin" {
                        math_envs.push(is_math);
                    } else {
                        math_envs.pop();
                    }
                    i = close + 1;
                } else {
                    mark(&mut blocked, &tok.range);
                    i += 1;
                }
            }
            TokenKind::ControlWord | TokenKind::ControlSymbol | TokenKind::GroupOpen | TokenKind::GroupClose => {
                mark(&mut blocked, &tok.range);
                i += 1;
            }
            _ => {
                if in_math {
                    mark(&mut blocked, &tok.range);
                }
                i += 1;
            }
        }
    }
    blocked
}

/// Byte mask: true where marker delimiters and name bytes are allowed:
/// outside math, verbatim, comments and control sequences.
pub fn marker_allowed(text: &str) -> Vec<bool> {
    blocked_mask(text).into_iter().map(|blocked| !blocked).collect()
}

pub fn placeholders(text: &str) -> Vec<Placeholder> {
    scan_unblocked(text, &blocked_mask(text))
}

/// Decode the raw text between `⟦` and `⟧` back to the plain field name.
pub fn decode_marker_name(raw: &str) -> Option<String> {
    let with_close = format!("{raw}⟧");
    let (name, end) = scan_marker(&with_close, 0)?;
    if end != with_close.len() {
        return None;
    }
    field_name(&name).map(str::to_string)
}

fn mark(blocked: &mut [bool], range: &Range<usize>) {
    let end = range.end.min(blocked.len());
    for b in &mut blocked[range.start.min(end)..end] {
        *b = true;
    }
}

fn command_name(text: &str, tokens: &[Token], i: usize) -> String {
    let raw = text.get(tokens[i].range.clone()).unwrap_or("");
    raw.trim_start_matches('\\').to_string()
}

/// Environment name of `\begin{name}` / `\end{name}` at token `i`, with the
/// index of its closing brace token.
fn environment(text: &str, tokens: &[Token], i: usize) -> Option<(String, usize)> {
    let mut j = i + 1;
    while j < tokens.len() && matches!(tokens[j].kind, TokenKind::Whitespace | TokenKind::Comment) {
        j += 1;
    }
    if tokens.get(j)?.kind != TokenKind::GroupOpen {
        return None;
    }
    let close = matching(tokens, j)?;
    let inner = &tokens[j + 1..close];
    if inner.iter().any(|t| t.kind == TokenKind::GroupOpen) {
        return None;
    }
    let content = &text[tokens[j].range.end..tokens[close].range.start];
    let name = content.split_whitespace().collect::<Vec<_>>().join("");
    if name.is_empty() { None } else { Some((name, close)) }
}

fn decode_latex_escape(text: &str, at: usize) -> Option<(String, usize)> {
    let rest = text.get(at..)?;
    let after = rest.strip_prefix('\\')?;
    let first = after.chars().next()?;
    match first {
        '&' | '%' | '$' | '#' | '_' | '{' | '}' => Some((first.to_string(), 2)),
        ' ' => Some((" ".to_string(), 2)),
        c if c.is_ascii_alphabetic() => {
            let mut end = 0usize;
            for ch in after.chars() {
                if !ch.is_ascii_alphabetic() {
                    break;
                }
                end += ch.len_utf8();
            }
            let name = &after[..end];
            let decoded = match name {
                "textbackslash" => "\\",
                "textasciitilde" => "~",
                "textasciicircum" => "^",
                _ => return None,
            };
            let mut used = 1 + end;
            if text.get(at + used..).is_some_and(|rest| rest.starts_with("{}")) {
                used += 2;
            }
            Some((decoded.to_string(), used))
        }
        _ => None,
    }
}

fn scan_marker(text: &str, mut j: usize) -> Option<(String, usize)> {
    let mut name = String::new();
    while j < text.len() {
        let c = text[j..].chars().next()?;
        if c == '⟧' {
            return Some((name, j + '⟧'.len_utf8()));
        }
        if c == '⟦' || c == '\n' || c == '\r' || c == '{' || c == '}' {
            return None;
        }
        if c == '\\' {
            if let Some((decoded, used)) = decode_latex_escape(text, j) {
                name.push_str(&decoded);
                j += used;
            } else {
                // A raw backslash in a field name (typed in the save sheet).
                name.push('\\');
                j += 1;
            }
            continue;
        }
        name.push(c);
        j += c.len_utf8();
    }
    None
}

fn scan_unblocked(text: &str, blocked: &[bool]) -> Vec<Placeholder> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < text.len() {
        let Some(rel) = text[at..].find('⟦') else { break };
        let open = at + rel;
        let after = open + '⟦'.len_utf8();
        if blocked.get(open).copied().unwrap_or(true) {
            at = after;
            continue;
        }
        if let Some((raw, close_end)) = scan_marker(text, after)
            && let Some(name) = field_name(&raw)
        {
            out.push(Placeholder { name: name.to_string(), range: open..close_end });
            at = close_end;
            continue;
        }
        at = after;
    }
    out
}

/// Validation shared by every marker scanner: trimmed, non-empty, no brackets
/// or braces, no line breaks, no control characters, bounded length.
fn field_name(raw: &str) -> Option<&str> {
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
    fn finds_markers_in_text_and_commands() {
        let src = r"Dear ⟦Name⟧, you served as \textbf{⟦Designation⟧} from ⟦ Service period ⟧.";
        let got = names(src);
        assert_eq!(got.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Name", "Designation", "Service period"]);
        for (name, range) in &got {
            let raw = &src[range.clone()];
            assert!(raw.starts_with('⟦') && raw.ends_with('⟧'));
            assert_eq!(raw.trim_matches(['⟦', '⟧']).trim(), name);
        }
    }

    #[test]
    fn ignores_math_verbatim_comments_and_commands() {
        for src in [
            "$⟦x⟧$",
            "$$⟦x⟧$$",
            r"\(⟦x⟧\)",
            r"\[⟦x⟧\]",
            r"\begin{equation}⟦x⟧\end{equation}",
            r"\begin{align*} ⟦x⟧ \end{align*}",
            r"\verb|⟦x⟧|",
            r"\begin{verbatim}⟦x⟧\end{verbatim}",
            r"\begin{lstlisting}⟦x⟧\end{lstlisting}",
            "% ⟦x⟧",
            r"\⟦x⟧",
            r"⟦a{b}⟧",
            "⟦⟧",
            "⟦   ⟧",
            "⟦a\nb⟧",
        ] {
            assert!(placeholders(src).is_empty(), "{src}: {:?}", placeholders(src));
        }
    }

    #[test]
    fn leaves_invalid_markers_and_keeps_the_next_valid_one() {
        let src = "⟦Bad{name}⟧ and ⟦Good⟧";
        let got = names(src);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "Good");
        assert_eq!(&src[got[0].1.clone()], "⟦Good⟧");
    }

    #[test]
    fn ignores_math_envs_but_not_text_envs() {
        let src = r"\begin{itemize}\item ⟦Name⟧\end{itemize}";
        assert_eq!(names(src).iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Name"]);
        let src = r"\begin{document}$a = ⟦x⟧$\end{document}";
        assert!(names(src).is_empty());
    }

    #[test]
    fn reads_escaped_and_raw_special_names_inside_markers() {
        for (src, want) in [
            (r"⟦employee\_id⟧", "employee_id"),
            (r"⟦Discount \%⟧", "Discount %"),
            (r"⟦\$ amount⟧", "$ amount"),
            (r"⟦a\#b\&c⟧", "a#b&c"),
            (r"⟦a\textbackslash{}b⟧", r"a\b"),
            (r"⟦a\textasciitilde{}b⟧", "a~b"),
            (r"⟦a\textasciicircum{}b⟧", "a^b"),
            ("⟦Discount %⟧", "Discount %"),
            ("⟦employee_id⟧", "employee_id"),
            ("⟦$ amount⟧", "$ amount"),
            ("⟦a & b⟧", "a & b"),
        ] {
            let got = names(src);
            assert_eq!(got.len(), 1, "{src}: {got:?}");
            assert_eq!(got[0].0, want, "{src}");
            assert_eq!(&src[got[0].1.clone()], src, "range covers the whole marker");
        }
        let src = r"Dear ⟦Discount \%⟧ and ⟦employee\_id⟧.";
        assert_eq!(names(src).iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["Discount %", "employee_id"]);
    }

    #[test]
    fn escaped_marker_names_do_not_break_math_exclusions() {
        for src in ["$⟦employee\\_id⟧$", r"\verb|⟦Discount \%⟧|", "% ⟦Discount \\%⟧"] {
            assert!(placeholders(src).is_empty(), "{src}: {:?}", placeholders(src));
        }
    }

    #[test]
    fn enforces_the_length_limit() {
        let ok = format!("⟦{}⟧", "a".repeat(FIELD_NAME_MAX));
        let long = format!("⟦{}⟧", "a".repeat(FIELD_NAME_MAX + 1));
        assert_eq!(placeholders(&ok).len(), 1);
        assert!(placeholders(&long).is_empty());
    }
}
