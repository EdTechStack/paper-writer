//! Shared token helpers for the LaTeX scans.

use std::ops::Range;

use crate::token::{Token, TokenKind};

/// 1-based line of `offset`.
pub(crate) fn line_of(text: &str, offset: usize) -> u32 {
    let offset = offset.min(text.len());
    text.as_bytes()[..offset].iter().filter(|&&b| b == b'\n').count() as u32 + 1
}

/// Skip whitespace and comments after `i`.
pub(crate) fn skip_trivia(tokens: &[Token], mut i: usize) -> usize {
    while i < tokens.len() && matches!(tokens[i].kind, TokenKind::Whitespace | TokenKind::Comment) {
        i += 1;
    }
    i
}

pub(crate) fn matching(tokens: &[Token], i: usize) -> Option<usize> {
    let open = tokens.get(i)?.kind;
    let close = if open == TokenKind::GroupOpen { TokenKind::GroupClose } else { TokenKind::BracketClose };
    let mut depth = 0usize;
    for (j, token) in tokens.iter().enumerate().skip(i) {
        if token.kind == open {
            depth += 1;
        } else if token.kind == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(j);
            }
        }
    }
    None
}

/// One balanced argument (`{…}` or `[…]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arg {
    /// Delimiters included.
    pub whole: Range<usize>,
    /// Text between the delimiters.
    pub content: Range<usize>,
    pub optional: bool,
}

/// Parse consecutive optional and required arguments starting at token `start`.
pub(crate) fn args_from(tokens: &[Token], text: &str, start: usize, max_required: usize) -> Vec<Arg> {
    let mut args = Vec::new();
    let mut i = start;
    let mut required = 0usize;
    loop {
        let j = skip_trivia(tokens, i);
        let Some(token) = tokens.get(j) else { break };
        match token.kind {
            TokenKind::BracketOpen => {
                let Some(close) = matching(tokens, j) else {
                    args.push(Arg {
                        whole: token.range.start..text.len(),
                        content: token.range.end..text.len(),
                        optional: true,
                    });
                    break;
                };
                args.push(Arg {
                    whole: token.range.start..tokens[close].range.end,
                    content: token.range.end..tokens[close].range.start,
                    optional: true,
                });
                i = close + 1;
            }
            TokenKind::GroupOpen => {
                if required >= max_required {
                    break;
                }
                let Some(close) = matching(tokens, j) else {
                    args.push(Arg {
                        whole: token.range.start..text.len(),
                        content: token.range.end..text.len(),
                        optional: false,
                    });
                    break;
                };
                args.push(Arg {
                    whole: token.range.start..tokens[close].range.end,
                    content: token.range.end..tokens[close].range.start,
                    optional: false,
                });
                required += 1;
                i = close + 1;
                if required >= max_required {
                    break;
                }
            }
            _ => break,
        }
    }
    args
}

/// `(starred, first token index after a lone `*`)`.
pub(crate) fn star(text: &str, tokens: &[Token], command: usize) -> (bool, usize) {
    let end = tokens[command].range.end;
    if !text[end..].starts_with('*') {
        return (false, command + 1);
    }
    match tokens.get(command + 1) {
        Some(token)
            if token.kind == TokenKind::Text
                && token.range.start == end
                && text[token.range.clone()].starts_with('*') =>
        {
            if &text[token.range.clone()] == "*" {
                (true, command + 2)
            } else {
                (true, command + 1)
            }
        }
        _ => (true, command + 1),
    }
}

/// Whole-line range (including a trailing newline) around `offset`.
pub(crate) fn line_range(text: &str, offset: usize) -> Range<usize> {
    let offset = offset.min(text.len());
    let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = text[offset..].find('\n').map_or(text.len(), |i| offset + i + 1);
    start..end
}

/// Leading whitespace of the line containing `offset`.
pub(crate) fn indent_at(text: &str, offset: usize) -> &str {
    let start = text[..offset.min(text.len())].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Name of a control word at token `i` (without the backslash, star kept separately).
pub(crate) fn command_name<'a>(text: &'a str, tokens: &[Token], i: usize) -> &'a str {
    let token = &tokens[i];
    let raw = &text[token.range.clone()];
    raw.strip_prefix('\\').unwrap_or(raw)
}

/// Text between delimiters, trimmed.
pub(crate) fn trim_arg<'a>(text: &'a str, arg: &Arg) -> &'a str {
    text[arg.content.clone()].trim()
}

/// Strip one level of braces and a leading backslash (`{\foo}` → `foo`).
pub(crate) fn command_target(raw: &str) -> &str {
    let raw = raw.trim();
    if raw.starts_with('{') && raw.ends_with('}') && raw.len() >= 2 {
        let inner = raw[1..raw.len() - 1].trim();
        inner.strip_prefix('\\').unwrap_or(inner).trim()
    } else {
        raw.strip_prefix('\\').unwrap_or(raw)
    }
}
