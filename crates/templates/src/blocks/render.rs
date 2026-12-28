//! Rendering a block for a target document: ready parts, escaped fields, and
//! whether the block goes inline or on its own lines.

use doc_tools::Lang;
use latex_tools::token::{TokenKind, tokenize};
use tw_core::{AppError, AppResult};
use typst_syntax::{LinkedNode, SyntaxKind, ast};

use super::select::markers;
use super::{Block, BlockPart, BlockPlacement, BlockRender, BlockSyntax};

fn same_language(syntax: BlockSyntax, target: Lang) -> bool {
    match syntax {
        BlockSyntax::Plain => true,
        BlockSyntax::Typst => target == Lang::Typst,
        BlockSyntax::Latex => target == Lang::Latex,
    }
}

fn language_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Typst => "Typst",
        Lang::Latex => "LaTeX",
    }
}

fn escape_field(target: Lang, text: &str) -> String {
    doc_tools::escape_block_text(target, text)
}

fn field_part(name: &str, default: Option<&str>, target: Lang, markup: bool) -> BlockPart {
    let default = default.map(str::trim).filter(|d| !d.is_empty());
    let text = match default {
        // A markup block's default is source already (checked complete on save).
        Some(d) if markup => d.to_string(),
        Some(d) => escape_field(target, d),
        // An empty field stays visible: `⟦Name⟧`, with the name escaped for the engine.
        None => format!("⟦{}⟧", doc_tools::escape_marker_name(target, name)),
    };
    BlockPart::Field { name: name.to_string(), default: default.map(str::to_string), text }
}

fn push_text(parts: &mut Vec<BlockPart>, text: &str) {
    if !text.is_empty() {
        parts.push(BlockPart::Text { text: text.to_string() });
    }
}

/// Called with the raw text of a block in its own syntax and its markers.
fn parts_for_markup(block: &Block, target: Lang) -> Vec<BlockPart> {
    let found = markers(block.syntax, &block.text);
    let mut parts = Vec::new();
    let mut cursor = 0usize;
    for marker in found {
        push_text(&mut parts, &block.text[cursor..marker.range.start]);
        let default = block.fields.iter().find(|f| f.name == marker.name).and_then(|f| f.default.as_deref());
        parts.push(field_part(&marker.name, default, target, true));
        cursor = marker.range.end;
    }
    push_text(&mut parts, &block.text[cursor..]);
    parts
}

/// Plain blocks are stored unescaped: escape the whole text (so paragraph and
/// line-start rules see the full context) with opaque placeholders for fields.
fn parts_for_plain(block: &Block, target: Lang) -> Vec<BlockPart> {
    let found = markers(BlockSyntax::Plain, &block.text);
    if found.is_empty() {
        let mut parts = Vec::new();
        push_text(&mut parts, &escape_field(target, &block.text));
        return parts;
    }
    // Pick a private-use marker start that isn't in the text.
    let mut prefix = '\u{E000}';
    while block.text.contains(prefix) {
        prefix = char::from_u32(prefix as u32 + 1).unwrap_or('\u{E000}');
        if prefix > '\u{F8FF}' {
            prefix = '\u{E000}';
            break;
        }
    }
    const SUFFIX: char = '\u{E001}';
    let mut masked = String::with_capacity(block.text.len() + found.len() * 4);
    let mut cursor = 0usize;
    for (idx, marker) in found.iter().enumerate() {
        masked.push_str(&block.text[cursor..marker.range.start]);
        masked.push(prefix);
        masked.push_str(&idx.to_string());
        masked.push(SUFFIX);
        cursor = marker.range.end;
    }
    masked.push_str(&block.text[cursor..]);
    let escaped = escape_field(target, &masked);
    let mut parts = Vec::new();
    let mut rest = escaped.as_str();
    while let Some(at) = rest.find(prefix) {
        push_text(&mut parts, &rest[..at]);
        let after = &rest[at + prefix.len_utf8()..];
        let Some(end) = after.find(SUFFIX) else {
            push_text(&mut parts, &rest[at..]);
            rest = "";
            break;
        };
        let digits = &after[..end];
        let field = digits.parse::<usize>().ok().and_then(|idx| found.get(idx));
        if let Some(marker) = field {
            let default = block.fields.iter().find(|f| f.name == marker.name).and_then(|f| f.default.as_deref());
            parts.push(field_part(&marker.name, default, target, false));
            rest = &after[end + SUFFIX.len_utf8()..];
        } else {
            // Not our sentinel: keep the prefix as literal text and continue after it.
            push_text(&mut parts, &rest[at..at + prefix.len_utf8()]);
            rest = &rest[at + prefix.len_utf8()..];
        }
    }
    push_text(&mut parts, rest);
    parts
}

fn paragraph_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_para = false;
    for line in text.replace("\r\n", "\n").replace('\r', "\n").lines() {
        if line.trim().is_empty() {
            in_para = false;
        } else if !in_para {
            count += 1;
            in_para = true;
        }
    }
    count.max(1)
}

fn typst_last_meaningful_kind(node: &typst_syntax::SyntaxNode) -> Option<SyntaxKind> {
    for child in node.children().rev() {
        match child.kind() {
            SyntaxKind::End | SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Shebang => continue,
            kind if child.children().len() == 0 => return Some(kind),
            _ => {
                if let Some(kind) = typst_last_meaningful_kind(child) {
                    return Some(kind);
                }
            }
        }
    }
    None
}

fn typst_ends_with_line_comment(text: &str) -> bool {
    let root = typst_syntax::parse(text);
    typst_last_meaningful_kind(&root) == Some(SyntaxKind::LineComment)
}

fn latex_ends_with_line_comment(text: &str) -> bool {
    tokenize(text).iter().rev().find(|t| t.kind != TokenKind::Whitespace).is_some_and(|t| t.kind == TokenKind::Comment)
}

fn typst_own_lines(text: &str) -> bool {
    if paragraph_count(text) > 1 || typst_ends_with_line_comment(text) {
        return true;
    }
    let root = typst_syntax::parse(text);
    typst_node_wants_lines(&LinkedNode::new(&root))
}

fn typst_call_is_block(name: &str) -> bool {
    matches!(
        name,
        "figure"
            | "table"
            | "grid"
            | "block"
            | "stack"
            | "align"
            | "columns"
            | "outline"
            | "bibliography"
            | "page"
            | "pagebreak"
            | "colbreak"
            | "par"
            | "parbreak"
            | "list"
            | "enum"
            | "terms"
    )
}

fn typst_node_wants_lines(node: &LinkedNode) -> bool {
    match node.kind() {
        SyntaxKind::Heading
        | SyntaxKind::ListItem
        | SyntaxKind::EnumItem
        | SyntaxKind::TermItem
        | SyntaxKind::CodeBlock
        | SyntaxKind::SetRule
        | SyntaxKind::ShowRule
        | SyntaxKind::LetBinding
        | SyntaxKind::ModuleImport
        | SyntaxKind::ModuleInclude => return true,
        SyntaxKind::Equation => {
            if node.cast::<ast::Equation>().is_some_and(|e| e.block()) {
                return true;
            }
        }
        SyntaxKind::Raw => {
            if node.cast::<ast::Raw>().is_some_and(|r| r.block()) {
                return true;
            }
        }
        SyntaxKind::FuncCall => {
            if let Some(callee) = node.children().find(|c| c.kind() == SyntaxKind::Ident)
                && typst_call_is_block(callee.leaf_text())
            {
                return true;
            }
        }
        _ => {}
    }
    if matches!(node.kind(), SyntaxKind::Equation | SyntaxKind::Raw) {
        return false;
    }
    node.children().any(|c| typst_node_wants_lines(&c))
}

fn latex_own_lines(text: &str) -> bool {
    if paragraph_count(text) > 1 || latex_ends_with_line_comment(text) {
        return true;
    }
    if !latex_tools::headings(text).is_empty() {
        return true;
    }
    let tokens = tokenize(text);
    let mut i = 0usize;
    while i < tokens.len() {
        match tokens[i].kind {
            TokenKind::ControlWord => {
                let raw = &text[tokens[i].range.clone()];
                let name = raw.trim_start_matches('\\');
                if matches!(
                    name,
                    "begin"
                        | "end"
                        | "item"
                        | "par"
                        | "maketitle"
                        | "tableofcontents"
                        | "printbibliography"
                        | "bibliography"
                        | "appendix"
                        | "newpage"
                        | "clearpage"
                        | "pagebreak"
                ) {
                    return true;
                }
            }
            TokenKind::MathShift => {
                let raw = text.get(tokens[i].range.clone()).unwrap_or("");
                if matches!(raw, "\\[" | "$$") {
                    return true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

fn block_wants_own_lines(block: &Block, _target: Lang) -> bool {
    match block.syntax {
        BlockSyntax::Plain => paragraph_count(&block.text) > 1,
        BlockSyntax::Typst => typst_own_lines(&block.text),
        BlockSyntax::Latex => latex_own_lines(&block.text),
    }
}

/// Inline or own lines: several paragraphs, a heading or other block content
/// always get their own lines. A single paragraph goes in at the cursor inside
/// a paragraph; on an empty line (with text elsewhere in the document) it gets
/// its own lines too. An empty document is inline.
fn placement(block: &Block, target: Lang, before: &str, after: &str) -> BlockPlacement {
    if block_wants_own_lines(block, target) {
        return BlockPlacement::OwnLines;
    }
    let doc_has_text = before.chars().chain(after.chars()).any(|c| !c.is_whitespace());
    if !doc_has_text {
        return BlockPlacement::Inline;
    }
    let before_line = before.rsplit('\n').next().unwrap_or("");
    let after_line = after.split('\n').next().unwrap_or("");
    if before_line.chars().chain(after_line.chars()).any(|c| !c.is_whitespace()) {
        BlockPlacement::Inline
    } else {
        BlockPlacement::OwnLines
    }
}

/// Render `block` for `target` given the document text before and after the
/// cursor (bytes). Errors when the block belongs to the other engine.
pub fn render_block(block: &Block, target: Lang, before: &str, after: &str) -> AppResult<BlockRender> {
    if !same_language(block.syntax, target) {
        return Err(AppError::invalid(format!(
            "This block is for {} and can't be inserted into a {} file.",
            match block.syntax {
                BlockSyntax::Typst => "Typst",
                BlockSyntax::Latex => "LaTeX",
                BlockSyntax::Plain => "plain text",
            },
            language_name(target)
        )));
    }
    let parts = match block.syntax {
        BlockSyntax::Plain => parts_for_plain(block, target),
        BlockSyntax::Typst | BlockSyntax::Latex => parts_for_markup(block, target),
    };
    let text: String = parts
        .iter()
        .map(|p| match p {
            BlockPart::Text { text } => text.as_str(),
            BlockPart::Field { text, .. } => text.as_str(),
        })
        .collect();
    let placement = placement(block, target, before, after);
    Ok(BlockRender { placement, parts, text })
}
