//! Lossless, error-tolerant LaTeX tokenizer and a light syntax tree.
//!
//! Token ranges always index the original text, in order, and cover it exactly:
//! concatenating the slices yields the input again. Broken input never fails;
//! unterminated constructs run to the end of the text.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// `\section`, `\autocite`.
    ControlWord,
    /// `\%`, `\\`, `\,`.
    ControlSymbol,
    GroupOpen,
    GroupClose,
    BracketOpen,
    BracketClose,
    /// `$`, `$$`, `\(`, `\)`, `\[`, `\]`.
    MathShift,
    /// `%` up to (but not including) the newline.
    Comment,
    Whitespace,
    /// `\verb|…|` or a verbatim-like environment, from `\begin` to `\end`.
    Verbatim,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub range: Range<usize>,
}

/// Environments whose body is not parsed (`\verb` handled separately).
pub const VERBATIM_ENVIRONMENTS: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "lstlisting",
    "minted",
    "comment",
    "filecontents",
    "filecontents*",
];

/// Split `text` into tokens. Never panics; every byte belongs to exactly one token.
pub fn tokenize(text: &str) -> Vec<Token> {
    let len = text.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < len {
        let c = text[i..].chars().next().expect("index is a char boundary");
        match c {
            '%' => {
                let end = text[i..].find('\n').map_or(len, |k| i + k);
                out.push(Token { kind: TokenKind::Comment, range: i..end });
                i = end;
            }
            '\\' => {
                if let Some(end) = verbatim_end(text, i) {
                    out.push(Token { kind: TokenKind::Verbatim, range: i..end });
                    i = end;
                    continue;
                }
                let start = i;
                i += 1;
                match text[i..].chars().next() {
                    Some(n) if n.is_ascii_alphabetic() || n == '@' => {
                        while i < len {
                            let Some(n) = text[i..].chars().next() else { break };
                            if !(n.is_ascii_alphabetic() || n == '@') {
                                break;
                            }
                            i += n.len_utf8();
                        }
                        out.push(Token { kind: TokenKind::ControlWord, range: start..i });
                    }
                    Some(n) if matches!(n, '(' | ')' | '[' | ']') => {
                        i += n.len_utf8();
                        out.push(Token { kind: TokenKind::MathShift, range: start..i });
                    }
                    Some(n) => {
                        i += n.len_utf8();
                        out.push(Token { kind: TokenKind::ControlSymbol, range: start..i });
                    }
                    None => out.push(Token { kind: TokenKind::ControlSymbol, range: start..i }),
                }
            }
            '{' => {
                out.push(Token { kind: TokenKind::GroupOpen, range: i..i + 1 });
                i += 1;
            }
            '}' => {
                out.push(Token { kind: TokenKind::GroupClose, range: i..i + 1 });
                i += 1;
            }
            '[' => {
                out.push(Token { kind: TokenKind::BracketOpen, range: i..i + 1 });
                i += 1;
            }
            ']' => {
                out.push(Token { kind: TokenKind::BracketClose, range: i..i + 1 });
                i += 1;
            }
            '$' => {
                let start = i;
                if text[i..].starts_with("$$") {
                    i += 2;
                } else {
                    i += 1;
                }
                out.push(Token { kind: TokenKind::MathShift, range: start..i });
            }
            c if c.is_whitespace() => {
                let start = i;
                while i < len {
                    let Some(n) = text[i..].chars().next() else { break };
                    if !n.is_whitespace() {
                        break;
                    }
                    i += n.len_utf8();
                }
                out.push(Token { kind: TokenKind::Whitespace, range: start..i });
            }
            _ => {
                let start = i;
                while i < len {
                    let Some(n) = text[i..].chars().next() else { break };
                    if matches!(n, '\\' | '%' | '{' | '}' | '[' | ']' | '$') || n.is_whitespace() {
                        break;
                    }
                    i += n.len_utf8();
                }
                out.push(Token { kind: TokenKind::Text, range: start..i });
            }
        }
    }
    out
}

/// End offset of a `\verb…` or verbatim-environment construct starting at `start`.
fn verbatim_end(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start..];
    if rest.starts_with("\\verb") {
        let mut j = start + "\\verb".len();
        if text[j..].starts_with('*') {
            j += 1;
        }
        let delim = text[j..].chars().next()?;
        // A letter means `\verbatim`, not `\verb` with a delimiter.
        if delim.is_whitespace() || delim.is_alphanumeric() || delim == '*' {
            return None;
        }
        let body = j + delim.len_utf8();
        let line_end = text[body..].find('\n').map_or(text.len(), |k| body + k);
        return Some(text[body..line_end].find(delim).map_or(line_end, |k| body + k + delim.len_utf8()));
    }
    let after = rest.strip_prefix("\\begin")?;
    let next = after.chars().next();
    if next.is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut j = start + "\\begin".len();
    while j < text.len() {
        let c = text[j..].chars().next()?;
        if !c.is_whitespace() {
            break;
        }
        j += c.len_utf8();
    }
    if !text[j..].starts_with('{') {
        return None;
    }
    let close = text[j..].find('}').map(|k| j + k)?;
    let name = text[j + 1..close].trim();
    if !VERBATIM_ENVIRONMENTS.contains(&name) {
        return None;
    }
    let body = close + 1;
    Some(find_environment_end(text, body, name).unwrap_or(text.len()))
}

/// Offset just after `\end{name}` at or after `from` (whitespace before `{` allowed).
fn find_environment_end(text: &str, from: usize, name: &str) -> Option<usize> {
    let mut search = from;
    while let Some(k) = text[search..].find("\\end") {
        let mut j = search + k + "\\end".len();
        while j < text.len() {
            let c = text[j..].chars().next()?;
            if !c.is_whitespace() {
                break;
            }
            j += c.len_utf8();
        }
        if text[j..].starts_with('{')
            && let Some(close) = text[j..].find('}')
            && text[j + 1..j + close].trim() == name
        {
            return Some(j + close + 1);
        }
        search = search + k + 1;
    }
    None
}

// ---------------------------------------------------------------------------
// Light tree

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Root,
    Group,
    Optional,
    Math,
    Verbatim,
    Comment,
    /// A leaf token (or an error marker for unbalanced delimiters).
    Token(TokenKind),
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    pub kind: NodeKind,
    pub range: Range<usize>,
    pub children: Vec<SyntaxNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxTree {
    pub root: SyntaxNode,
    /// Ranges of delimiters that never closed (or closed without opening).
    pub errors: Vec<Range<usize>>,
}

/// Group tokens into a light tree: groups, optional arguments, math and verbatim.
/// Unbalanced input yields `Error` leaves and records their ranges.
pub fn parse(text: &str) -> SyntaxTree {
    let tokens = tokenize(text);
    let mut root = SyntaxNode { kind: NodeKind::Root, range: 0..text.len(), children: Vec::new() };
    let mut stack: Vec<SyntaxNode> = Vec::new();
    let mut errors = Vec::new();

    for token in tokens {
        let leaf = SyntaxNode { kind: NodeKind::Token(token.kind), range: token.range.clone(), children: Vec::new() };
        match token.kind {
            TokenKind::GroupOpen => {
                stack.push(SyntaxNode { kind: NodeKind::Group, range: token.range.clone(), children: Vec::new() })
            }
            TokenKind::BracketOpen => {
                stack.push(SyntaxNode { kind: NodeKind::Optional, range: token.range.clone(), children: Vec::new() })
            }
            TokenKind::GroupClose => close(&mut root, &mut stack, token.range, NodeKind::Group, &mut errors),
            TokenKind::BracketClose => close(&mut root, &mut stack, token.range, NodeKind::Optional, &mut errors),
            TokenKind::Comment => push_or_root(&mut root, &mut stack, leaf),
            TokenKind::Verbatim => push_or_root(
                &mut root,
                &mut stack,
                SyntaxNode { kind: NodeKind::Verbatim, range: token.range, children: Vec::new() },
            ),
            _ => push_or_root(&mut root, &mut stack, leaf),
        }
    }
    // Unclosed groups run to the end of the text and are reported.
    while let Some(mut node) = stack.pop() {
        node.range.end = text.len();
        errors.push(node.range.clone());
        push_or_root(&mut root, &mut stack, node);
    }
    SyntaxTree { root, errors }
}

fn close(
    root: &mut SyntaxNode,
    stack: &mut Vec<SyntaxNode>,
    range: Range<usize>,
    want: NodeKind,
    errors: &mut Vec<Range<usize>>,
) {
    match stack.last() {
        Some(top) if top.kind == want => {
            let mut node = stack.pop().expect("checked above");
            node.range.end = range.end;
            push_or_root(root, stack, node);
        }
        _ => {
            errors.push(range.clone());
            let leaf = SyntaxNode { kind: NodeKind::Error, range, children: Vec::new() };
            push_or_root(root, stack, leaf);
        }
    }
}

fn push_or_root(root: &mut SyntaxNode, stack: &mut [SyntaxNode], node: SyntaxNode) {
    if let Some(top) = stack.last_mut() {
        top.children.push(node);
    } else {
        root.children.push(node);
    }
}
