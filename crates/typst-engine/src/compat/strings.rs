//! String literals ⇄ page text (Title & Front Matter, 04A).
//!
//! Typst string values carry no span: text a template renders from a
//! `config` string (`title: "When to Retrieve…"`) has the span of the
//! expression that displays it (often inside a package). Span-based jumps
//! therefore can't connect the literal in `template.typ` with the page. These
//! fallbacks match by content instead:
//! - cursor in a string literal → boxes of the first page text equal to it;
//! - click on text rendered from code (not markup) → the project string
//!   literal with that text.
//!
//! Templates with field markers (`<tw-field:KEY>`, Issue 2b §B7) are mapped
//! by key instead ([`field_key_at`], [`field_literal`]): content matching
//! can't tell two fields with the same value apart. The matching above stays
//! as the fallback for templates without markers.

use engine_protocol::{CursorBox, SourcePos};
use typst::World;
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst::syntax::{LinkedNode, Side, Source, SyntaxKind, ast};
use typst_ide::IdeWorld;

use super::{Document, EngineWorld, source_pos};

/// Shortest text worth matching (avoids "a", "of", page numbers).
const MIN_CHARS: usize = 3;

/// Whitespace-collapsed, lowercased (templates often `upper()` or small-cap values).
pub fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Value of the string literal under the cursor.
pub fn literal_at(source: &Source, cursor: usize) -> Option<String> {
    let root = LinkedNode::new(source.root());
    let is_str = |n: &LinkedNode| n.kind() == SyntaxKind::Str;
    let leaf = root
        .leaf_at(cursor, Side::After)
        .filter(is_str)
        .or_else(|| root.leaf_at(cursor, Side::Before).filter(is_str))?;
    Some(leaf.cast::<ast::Str>()?.get().to_string())
}

/// Keys of the dictionary pairs (`supervisor: "…"`) around the cursor, innermost
/// first, unless the cursor is in a content block value (markup has spans:
/// the regular jump is more precise there).
pub fn field_keys_at(source: &Source, cursor: usize) -> Vec<String> {
    let root = LinkedNode::new(source.root());
    let Some(leaf) = root.leaf_at(cursor, Side::After).or_else(|| root.leaf_at(cursor, Side::Before)) else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    let mut node = Some(leaf);
    while let Some(n) = node {
        match n.kind() {
            SyntaxKind::Markup | SyntaxKind::ContentBlock => return keys,
            SyntaxKind::Named if n.parent_kind() == Some(SyntaxKind::Dict) => {
                if let Some(named) = n.cast::<ast::Named>() {
                    keys.push(named.name().get().to_string());
                }
            }
            _ => {}
        }
        node = n.parent().cloned();
    }
    keys
}

/// The value of the project's `KEY: …` pair in a dictionary (the form value of
/// field `key`): inside the quotes of a string, else the start of the value.
/// `template.typ` wins over other files. `None` for content block values.
pub fn field_literal(world: &EngineWorld, key: &str) -> Option<SourcePos> {
    let mut best: Option<(bool, SourcePos)> = None;
    for id in world.files() {
        let path = id.vpath().get_without_slash();
        if path.rsplit('.').next() != Some("typ") {
            continue;
        }
        let Ok(source) = World::source(world, id) else { continue };
        let mut stack = vec![LinkedNode::new(source.root())];
        let mut found = None;
        while let Some(node) = stack.pop() {
            if node.kind() == SyntaxKind::Named
                && node.parent_kind() == Some(SyntaxKind::Dict)
                && let Some(named) = node.cast::<ast::Named>()
                && named.name().get() == key
            {
                let Some(value) = node.children().next_back() else { continue };
                found = match value.kind() {
                    SyntaxKind::ContentBlock => None,
                    SyntaxKind::Str => Some(value.offset() + 1),
                    _ => Some(value.offset()),
                };
                if found.is_some() {
                    break;
                }
            }
            stack.extend(node.children().rev());
        }
        if let Some(offset) = found {
            let preferred = path == "template.typ";
            if best.as_ref().is_none_or(|b| preferred && !b.0) {
                best = Some((preferred, source_pos(id, offset)));
            }
            if preferred {
                break;
            }
        }
    }
    best.map(|b| b.1)
}

/// A text item on a page: normalized text + bounding box (pt, page coordinates).
struct Item {
    text: String,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
}

fn items(frame: &Frame, ts: Transform, out: &mut Vec<Item>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                items(&group.frame, ts, out);
            }
            FrameItem::Text(text) => {
                let metrics = text.font.metrics();
                let ascent = metrics.ascender.at(text.size);
                let descent = metrics.descender.at(text.size).abs();
                let a = Point::new(pos.x, pos.y - ascent).transform(ts);
                let b = Point::new(pos.x + text.width(), pos.y + descent).transform(ts);
                let t = normalize(&text.text);
                if !t.is_empty() {
                    out.push(Item {
                        text: t,
                        left: a.x.min(b.x).to_pt(),
                        right: a.x.max(b.x).to_pt(),
                        top: a.y.min(b.y).to_pt(),
                        bottom: a.y.max(b.y).to_pt(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// The first page showing `value` (as consecutive text items, possibly over
/// several lines): one box spanning the matched items.
pub fn text_boxes(doc: &Document, value: &str) -> Vec<CursorBox> {
    let needle = normalize(value);
    if needle.chars().count() < MIN_CHARS {
        return Vec::new();
    }
    for (page, p) in doc.pages().iter().enumerate() {
        let mut list = Vec::new();
        items(&p.frame, Transform::identity(), &mut list);
        // Join items in layout order; remember each item's byte range in the joined text.
        let mut joined = String::new();
        let mut ranges = Vec::with_capacity(list.len());
        for it in &list {
            if !joined.is_empty() {
                joined.push(' ');
            }
            let start = joined.len();
            joined.push_str(&it.text);
            ranges.push(start..joined.len());
        }
        let Some(at) = joined.find(&needle) else { continue };
        let hit = at..at + needle.len();
        let matched: Vec<&Item> = list
            .iter()
            .zip(&ranges)
            .filter(|(_, r)| r.start < hit.end && hit.start < r.end)
            .map(|(it, _)| it)
            .collect();
        let (Some(first), true) = (matched.first(), !matched.is_empty()) else { continue };
        let mut b = (first.left, first.right, first.top, first.bottom);
        for it in &matched[1..] {
            b = (b.0.min(it.left), b.1.max(it.right), b.2.min(it.top), b.3.max(it.bottom));
        }
        return vec![CursorBox {
            page: page as u32,
            x_pt: b.0,
            top_pt: b.2,
            bottom_pt: b.3,
            cursor_x_pt: b.0,
            cursor_y_pt: b.2,
        }];
    }
    Vec::new()
}

/// Text of the item under a click (normalized).
fn text_at(doc: &Document, page: usize, x: f64, y: f64) -> Option<String> {
    let p = doc.pages().get(page)?;
    let mut list = Vec::new();
    items(&p.frame, Transform::identity(), &mut list);
    list.into_iter()
        .find(|it| x >= it.left - 0.5 && x <= it.right + 0.5 && y >= it.top - 0.5 && y <= it.bottom + 0.5)
        .map(|it| it.text)
}

/// Is the text at `offset` of `source` markup (then the span jump is already right)?
pub fn is_markup_text(source: &Source, offset: usize) -> bool {
    let root = LinkedNode::new(source.root());
    root.leaf_at(offset, Side::After).or_else(|| root.leaf_at(offset, Side::Before)).is_some_and(|l| {
        matches!(
            l.kind(),
            SyntaxKind::Text | SyntaxKind::MathText | SyntaxKind::Space | SyntaxKind::SmartQuote | SyntaxKind::Escape
        )
    })
}

/// Click on text rendered from a string value → the project string literal
/// showing it (inside the quotes). Exact matches win over partial ones (a
/// wrapped title line is part of the title literal).
pub fn literal_for_click(world: &EngineWorld, doc: &Document, page: usize, x: f64, y: f64) -> Option<SourcePos> {
    let clicked = text_at(doc, page, x, y)?;
    if clicked.chars().count() < MIN_CHARS {
        return None;
    }
    let mut best: Option<(u8, SourcePos)> = None;
    for id in world.files() {
        if id.vpath().get_without_slash().rsplit('.').next() != Some("typ") {
            continue;
        }
        let Ok(source) = World::source(world, id) else { continue };
        let mut stack = vec![LinkedNode::new(source.root())];
        while let Some(node) = stack.pop() {
            if node.kind() == SyntaxKind::Str {
                let Some(value) = node.cast::<ast::Str>().map(|s| normalize(&s.get())) else { continue };
                let score = if value == clicked {
                    3
                } else if value.contains(&clicked) {
                    2
                } else if value.chars().count() > MIN_CHARS && clicked.contains(&value) {
                    1
                } else {
                    0
                };
                if score > best.as_ref().map_or(0, |b| b.0) {
                    best = Some((score, source_pos(id, node.offset() + 1)));
                }
                continue;
            }
            stack.extend(node.children());
        }
        if best.as_ref().is_some_and(|b| b.0 == 3) {
            break;
        }
    }
    best.map(|b| b.1)
}
