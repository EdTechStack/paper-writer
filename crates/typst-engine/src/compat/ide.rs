//! IDE features via typst-ide: jumps, cursor-sync boxes, completions,
//! tooltips, go-to-definition.

use std::collections::HashSet;
use std::num::NonZeroUsize;

use engine_protocol::{
    CompletionItem, CompletionKind, Completions, CursorBox, JumpTarget, MarkerBox, MarkerKind, PagePosition, SourcePos,
    Tooltip,
};
use typst::WorldExt;
use typst::foundations::NativeElement;
use typst::introspection::{Introspector, PagedPosition};
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::model::HeadingElem;
use typst::syntax::{LinkedNode, Side, Source, Span, SyntaxKind};
use typst_ide::{Definition, Jump};

use super::{Document, EngineWorld, source_pos, strings};

/// Preview click → where to go. `markers`: [`super::markers::markers`] of `doc`.
pub fn jump_from_click(
    world: &EngineWorld,
    doc: &Document,
    markers: &[MarkerBox],
    page: usize,
    x_pt: f64,
    y_pt: f64,
) -> Option<JumpTarget> {
    // A field marker under the click → that field's value in the config
    // (exact even when two fields show the same text).
    if let Some(pos) = field_at(markers, page, x_pt, y_pt).and_then(|key| strings::field_literal(world, key)) {
        return Some(JumpTarget::Source(pos));
    }
    let page = NonZeroUsize::new(page + 1)?;
    if page.get() > doc.pages().len() {
        return None;
    }
    let position = PagedPosition { page, point: Point::new(Abs::pt(x_pt), Abs::pt(y_pt)) };
    let string_literal = || strings::literal_for_click(world, doc, page.get() - 1, x_pt, y_pt).map(JumpTarget::Source);
    let Some(jump) = typst_ide::jump_from_click(world, doc, &position) else {
        return string_literal();
    };
    match jump {
        Jump::File(id, offset) => {
            // Text rendered from code (a `config` string shown by a template)
            // jumps to the expression; prefer the string literal it came from.
            let from_code = super::file_path(id).1.is_some()
                || typst::World::source(world, id).is_ok_and(|s| !strings::is_markup_text(&s, offset));
            from_code.then(string_literal).flatten().or_else(|| Some(JumpTarget::Source(source_pos(id, offset))))
        }
        Jump::Url(url) => Some(JumpTarget::Url(url.as_str().to_string())),
        Jump::Position(pos) => Some(JumpTarget::Position(page_position(pos))),
    }
}

/// Key of the smallest field marker containing the point (±1 pt).
fn field_at(markers: &[MarkerBox], page: usize, x: f64, y: f64) -> Option<&str> {
    const SLACK: f64 = 1.0;
    markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Field && m.page as usize == page)
        .filter(|m| {
            x >= m.x_pt - SLACK
                && x <= m.x_pt + m.width_pt + SLACK
                && y >= m.y_pt - SLACK
                && y <= m.y_pt + m.height_pt + SLACK
        })
        .min_by(|a, b| (a.width_pt * a.height_pt).total_cmp(&(b.width_pt * b.height_pt)))
        .map(|m| m.key.as_str())
}

/// Boxes of the field markers of the `config` pair around the cursor.
fn field_boxes(markers: &[MarkerBox], source: &Source, cursor: usize) -> Vec<CursorBox> {
    for key in strings::field_keys_at(source, cursor) {
        let boxes: Vec<CursorBox> = markers
            .iter()
            .filter(|m| m.kind == MarkerKind::Field && m.key == key)
            .map(|m| CursorBox {
                page: m.page,
                x_pt: m.x_pt,
                top_pt: m.y_pt,
                bottom_pt: m.y_pt + m.height_pt,
                cursor_x_pt: m.x_pt,
                cursor_y_pt: m.y_pt,
            })
            .collect();
        if !boxes.is_empty() {
            return boxes;
        }
    }
    Vec::new()
}

fn page_position(pos: PagedPosition) -> PagePosition {
    PagePosition { page: pos.page.get() as u32 - 1, x_pt: pos.point.x.to_pt(), y_pt: pos.point.y.to_pt() }
}

/// Editor cursor → the vertical extent of the block (paragraph, heading,
/// list item, …) containing the cursor, one box per page it spans. In a
/// template field's value: the field's marker boxes (one per rendering).
pub fn cursor_boxes(doc: &Document, markers: &[MarkerBox], source: &Source, cursor: usize) -> Vec<CursorBox> {
    let fields = field_boxes(markers, source, cursor);
    if !fields.is_empty() {
        return fields;
    }
    // String values carry no spans: find a literal's text on the pages instead
    // (templates without field markers).
    if let Some(value) = strings::literal_at(source, cursor) {
        let boxes = strings::text_boxes(doc, &value);
        if !boxes.is_empty() {
            return boxes;
        }
    }
    let pages = doc.pages();
    let positions = typst_ide::jump_from_cursor(doc, source, cursor);
    let spans = block_spans(source, cursor);
    if spans.is_empty() {
        return Vec::new();
    }

    // Primary page: a heading's own place (its text is repeated in the outline and
    // running heads, which typst-ide may list first); else where typst-ide places the
    // cursor; else the first page that shows any of the block's content.
    let heading = heading_position(doc, source, cursor);
    let (primary, cursor_point) = match heading.as_ref().or(positions.first()) {
        Some(pos) => (pos.page.get() - 1, Some(pos.point)),
        None => match (0..pages.len()).find(|&i| !runs_on(&pages[i].frame, &spans).is_empty()) {
            Some(i) => (i, None),
            None => return Vec::new(),
        },
    };

    // typst-ide points at the start of the text node; refine to the glyph at
    // the cursor (not for a heading: its page may repeat it in a running head).
    let cursor_point = cursor_point.map(|p| {
        if heading.is_some() {
            return p;
        }
        text_leaf(source, cursor)
            .and_then(|(span, rel)| exact_point(&pages[primary].frame, Transform::identity(), span, rel))
            .map_or(p, |(point, _)| point)
    });

    let groups = groups_of(runs_on(&pages[primary].frame, &spans));
    let Some(main_idx) = (match cursor_point {
        Some(p) => groups
            .iter()
            .position(|g| g.top <= p.y.to_pt() + 1.0 && g.bottom >= p.y.to_pt() - 1.0)
            .or_else(|| nearest_group(&groups, p.y.to_pt())),
        None => (0..groups.len())
            .max_by(|&a, &b| (groups[a].bottom - groups[a].top).total_cmp(&(groups[b].bottom - groups[b].top))),
    }) else {
        return Vec::new();
    };
    let main = &groups[main_idx];
    let (cx, cy) = match cursor_point {
        Some(p) => (p.x.to_pt(), p.y.to_pt()),
        None => (main.left, main.top),
    };

    let mut out = Vec::new();
    // Continuation on the previous page (only if the block starts this page).
    if main_idx == 0
        && primary > 0
        && let Some(prev) = groups_of(runs_on(&pages[primary - 1].frame, &spans)).pop()
        && !prev.keys.is_subset(&main.keys)
    {
        out.push(prev.to_box(primary - 1, cx, cy));
    }
    let mut main_box = main.to_box(primary, cx, cy);
    // A heading starts where its element is placed: a template's show rule may set
    // the number (no span of the heading) before the title.
    if let Some(h) = heading.as_ref().filter(|h| h.page.get() - 1 == primary) {
        main_box.x_pt = main_box.x_pt.min(h.point.x.to_pt());
    }
    out.push(main_box);
    // Continuation on the next page (only if the block ends this page).
    if main_idx + 1 == groups.len()
        && primary + 1 < pages.len()
        && let Some(next) = groups_of(runs_on(&pages[primary + 1].frame, &spans)).into_iter().next()
        && !next.keys.is_subset(&main.keys)
    {
        out.push(next.to_box(primary + 1, cx, cy));
    }
    out
}

/// Where the heading containing `cursor` is laid out (its element, not the copies of
/// its text in the outline or a running head).
fn heading_position(doc: &Document, source: &Source, cursor: usize) -> Option<PagedPosition> {
    let root = LinkedNode::new(source.root());
    let mut node = root.leaf_at(cursor, Side::Before).or_else(|| root.leaf_at(cursor, Side::After))?;
    while node.kind() != SyntaxKind::Heading {
        node = node.parent()?.clone();
    }
    let span = node.span();
    let intro = doc.introspector();
    intro
        .query(&HeadingElem::ELEM.select())
        .iter()
        .find(|c| c.span() == span)
        .and_then(|c| c.location())
        .and_then(|loc| intro.position(loc))
}

/// The text leaf at the cursor: its span and the cursor's byte offset in it.
fn text_leaf(source: &Source, cursor: usize) -> Option<(Span, usize)> {
    let root = LinkedNode::new(source.root());
    let is_text = |n: &LinkedNode| matches!(n.kind(), SyntaxKind::Text | SyntaxKind::MathText);
    let leaf = root
        .leaf_at(cursor, Side::Before)
        .filter(is_text)
        .or_else(|| root.leaf_at(cursor, Side::After).filter(is_text))?;
    Some((leaf.span(), cursor.saturating_sub(leaf.offset())))
}

/// Baseline point of the glyph of `span` at byte offset `rel` (the closest
/// one at or before it), with its byte offset.
fn exact_point(frame: &Frame, ts: Transform, span: Span, rel: usize) -> Option<(Point, usize)> {
    let mut best: Option<(Point, usize)> = None;
    let mut consider = |cand: Option<(Point, usize)>| {
        if let Some(c) = cand
            && best.is_none_or(|b| c.1 > b.1)
        {
            best = Some(c);
        }
    };
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                consider(exact_point(&group.frame, ts, span, rel));
            }
            FrameItem::Text(text) => {
                let mut x = pos.x;
                for g in &text.glyphs {
                    let advance = g.x_advance.at(text.size);
                    if g.span.0 == span && (g.span.1 as usize) <= rel {
                        // Past the glyph's start: place the cursor after it.
                        let px = if (g.span.1 as usize) < rel { x + advance } else { x };
                        consider(Some((Point::new(px, pos.y).transform(ts), g.span.1 as usize)));
                    }
                    x += advance;
                }
            }
            _ => {}
        }
    }
    best
}

fn nearest_group(groups: &[Group], y: f64) -> Option<usize> {
    (0..groups.len()).min_by(|&a, &b| {
        let da = (groups[a].top - y).abs().min((groups[a].bottom - y).abs());
        let db = (groups[b].top - y).abs().min((groups[b].bottom - y).abs());
        da.total_cmp(&db)
    })
}

/// Spans of every syntax node in the block that contains `cursor`.
fn block_spans(source: &Source, cursor: usize) -> HashSet<Span> {
    let root = LinkedNode::new(source.root());
    let Some(leaf) = root.leaf_at(cursor, Side::Before).or_else(|| root.leaf_at(cursor, Side::After)) else {
        return HashSet::new();
    };

    // Innermost ancestor-or-self whose parent is a markup node that holds whole
    // paragraphs. Inline markup (`#emph[…]`, a heading's or list item's text) has no
    // paragraph break: its block is the one around it.
    let mut node = leaf;
    while let Some(parent) = node.parent() {
        if parent.kind() == SyntaxKind::Markup
            && (parent.parent().is_none() || parent.children().any(|c| c.kind() == SyntaxKind::Parbreak))
        {
            break;
        }
        node = parent.clone();
    }
    let mut out = HashSet::new();
    let Some(markup) = node.parent() else {
        collect_spans(&node, &mut out);
        return out;
    };

    if is_block_kind(node.kind()) {
        collect_spans(&node, &mut out);
        return out;
    }
    // A paragraph: the siblings between the surrounding paragraph breaks /
    // block-level elements.
    let siblings: Vec<LinkedNode> = markup.children().collect();
    let idx = node.index();
    let is_boundary = |n: &LinkedNode| n.kind() == SyntaxKind::Parbreak || is_block_kind(n.kind());
    let start = siblings[..idx].iter().rposition(is_boundary).map_or(0, |i| i + 1);
    let end = siblings[idx..].iter().position(is_boundary).map_or(siblings.len(), |i| idx + i);
    for sibling in &siblings[start..end.max(start)] {
        collect_spans(sibling, &mut out);
    }
    if out.is_empty() {
        collect_spans(&node, &mut out);
    }
    out
}

fn is_block_kind(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::Heading | SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem)
}

fn collect_spans(node: &LinkedNode, out: &mut HashSet<Span>) {
    out.insert(node.span());
    for child in node.children() {
        collect_spans(&child, out);
    }
}

/// One visual run (text item, shape or image) belonging to the block.
struct Run {
    left: f64,
    top: f64,
    bottom: f64,
    size: f64,
    /// Glyph identities `(span, offset)` (to tell a continuation from a
    /// repetition, e.g. a running header repeating a heading).
    keys: Vec<(Span, u16)>,
}

fn runs_on(frame: &Frame, spans: &HashSet<Span>) -> Vec<Run> {
    let mut out = Vec::new();
    walk(frame, Transform::identity(), spans, &mut out);
    out
}

fn walk(frame: &Frame, ts: Transform, spans: &HashSet<Span>, out: &mut Vec<Run>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                walk(&group.frame, ts, spans, out);
            }
            FrameItem::Text(text) => {
                let keys: Vec<(Span, u16)> =
                    text.glyphs.iter().filter(|g| spans.contains(&g.span.0)).map(|g| g.span).collect();
                if keys.is_empty() {
                    continue;
                }
                let metrics = text.font.metrics();
                let ascent = metrics.ascender.at(text.size);
                let descent = metrics.descender.at(text.size).abs();
                let a = Point::new(pos.x, pos.y - ascent).transform(ts);
                let b = Point::new(pos.x + text.width(), pos.y + descent).transform(ts);
                out.push(Run {
                    left: a.x.min(b.x).to_pt(),
                    top: a.y.min(b.y).to_pt(),
                    bottom: a.y.max(b.y).to_pt(),
                    size: text.size.to_pt(),
                    keys,
                });
            }
            FrameItem::Shape(shape, span) if spans.contains(span) => {
                let bbox = shape.bbox(false);
                push_rect(out, ts, *pos + bbox.min, bbox.max.x - bbox.min.x, bbox.max.y - bbox.min.y, *span);
            }
            FrameItem::Image(_, size, span) if spans.contains(span) => {
                push_rect(out, ts, *pos, size.x, size.y, *span);
            }
            _ => {}
        }
    }
}

fn push_rect(out: &mut Vec<Run>, ts: Transform, pos: Point, w: Abs, h: Abs, span: Span) {
    let a = pos.transform(ts);
    let b = Point::new(pos.x + w, pos.y + h).transform(ts);
    out.push(Run {
        left: a.x.min(b.x).to_pt(),
        top: a.y.min(b.y).to_pt(),
        bottom: a.y.max(b.y).to_pt(),
        size: 11.0,
        keys: vec![(span, 0)],
    });
}

struct Group {
    left: f64,
    top: f64,
    bottom: f64,
    keys: HashSet<(Span, u16)>,
}

impl Group {
    fn to_box(&self, page: usize, cx: f64, cy: f64) -> CursorBox {
        CursorBox {
            page: page as u32,
            x_pt: self.left,
            top_pt: self.top,
            bottom_pt: self.bottom,
            cursor_x_pt: cx,
            cursor_y_pt: cy,
        }
    }
}

/// Merge runs into vertically contiguous groups (lines of one block are close
/// together; repetitions elsewhere on the page are not), top to bottom.
fn groups_of(mut runs: Vec<Run>) -> Vec<Group> {
    runs.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut groups: Vec<Group> = Vec::new();
    for run in runs {
        let gap = 2.0 * run.size.max(6.0);
        match groups.last_mut() {
            Some(g) if run.top <= g.bottom + gap => {
                g.left = g.left.min(run.left);
                g.bottom = g.bottom.max(run.bottom);
                g.keys.extend(run.keys);
            }
            _ => groups.push(Group {
                left: run.left,
                top: run.top,
                bottom: run.bottom,
                keys: run.keys.into_iter().collect(),
            }),
        }
    }
    groups
}

pub fn autocomplete(
    world: &EngineWorld,
    doc: Option<&Document>,
    source: &Source,
    offset: usize,
    explicit: bool,
) -> Option<Completions> {
    let (from, items) = typst_ide::autocomplete(world, doc, source, offset, explicit)?;
    Some(Completions {
        from: from as u32,
        items: items
            .into_iter()
            .map(|c| CompletionItem {
                kind: match c.kind {
                    typst_ide::CompletionKind::Syntax => CompletionKind::Syntax,
                    typst_ide::CompletionKind::Func => CompletionKind::Func,
                    typst_ide::CompletionKind::Type => CompletionKind::Type,
                    typst_ide::CompletionKind::Param => CompletionKind::Param,
                    typst_ide::CompletionKind::Constant => CompletionKind::Constant,
                    typst_ide::CompletionKind::Path => CompletionKind::Path,
                    typst_ide::CompletionKind::Package => CompletionKind::Package,
                    typst_ide::CompletionKind::Label => CompletionKind::Label,
                    typst_ide::CompletionKind::Font => CompletionKind::Font,
                    typst_ide::CompletionKind::Symbol(s) => CompletionKind::Symbol(s.to_string()),
                },
                label: c.label.to_string(),
                apply: c.apply.map(|a| a.to_string()),
                detail: c.detail.map(|d| d.to_string()),
            })
            .collect(),
    })
}

pub fn tooltip(world: &EngineWorld, doc: Option<&Document>, source: &Source, offset: usize) -> Option<Tooltip> {
    match typst_ide::tooltip(world, doc, source, offset, Side::Before)? {
        typst_ide::Tooltip::Text(t) => Some(Tooltip::Text(t.to_string())),
        typst_ide::Tooltip::Code(c) => Some(Tooltip::Code(c.to_string())),
    }
}

pub fn definition(world: &EngineWorld, doc: Option<&Document>, source: &Source, offset: usize) -> Option<SourcePos> {
    let def = typst_ide::definition(world, doc, source, offset, Side::Before)
        .or_else(|| typst_ide::definition(world, doc, source, offset, Side::After))?;
    match def {
        Definition::Span(span) => {
            let id = span.id()?;
            let range = world.range(span)?;
            Some(source_pos(id, range.start))
        }
        Definition::File(id) => Some(source_pos(id, 0)),
        Definition::Std(_) => None,
    }
}
