//! Template markers (Issue 2b §B7/§B8): where form fields and document parts
//! ended up on the pages.
//!
//! Conventions (templates may use either field form):
//! - **Field, labelled element**: `#box[…] <tw-field:KEY>` (or
//!   `[#box(value)#label("tw-field:" + key)]` from code). The box is the union
//!   of everything laid out between the element's start and end
//!   introspection tags; one box per page the element spans.
//! - **Field, metadata pair**: `#metadata("tw-field-start:KEY")` … value …
//!   `#metadata("tw-field-end:KEY")`. The box is everything between the two
//!   markers (pairs of one key nest like brackets).
//! - **Part**: `<tw-part:KEY>` on any element on the first page of a part →
//!   the whole page.
//!
//! A field rendered twice (title page and declaration) yields two boxes.
//! Empty values (nothing visible between the tags) yield no box.

use engine_protocol::{MarkerBox, MarkerKind};
use typst::foundations::{Content, Value};
use typst::introspection::{Introspector, Location, MetadataElem, Tag};
use typst::layout::{Frame, FrameItem, Point, Transform};

use super::Document;

pub const FIELD_LABEL: &str = "tw-field:";
pub const PART_LABEL: &str = "tw-part:";
pub const CHANGE_LABEL: &str = "tw-change-";
pub const FIELD_START: &str = "tw-field-start:";
pub const FIELD_END: &str = "tw-field-end:";

/// Field boxes (document order) followed by part pages.
pub fn markers(doc: &Document) -> Vec<MarkerBox> {
    let mut walker = Walker::default();
    for (page, p) in doc.pages().iter().enumerate() {
        walker.page = page as u32;
        walker.walk(&p.frame, Transform::identity());
        walker.flush_page();
    }
    let mut out = walker.out;
    out.sort_by_key(|(seq, b)| (b.page, *seq));
    let mut out: Vec<MarkerBox> = out.into_iter().map(|(_, b)| b).collect();
    out.extend(parts(doc));
    out.extend(changes(doc));
    out
}

/// `<tw-change-N>` diff marks (Issue 4): start position of the labelled element, one
/// per `N`, sorted by `N`. Content repeated by the template (a changed heading in the
/// outline or a running head) carries the label again: the first copy after the front
/// matter wins.
fn changes(doc: &Document) -> Vec<MarkerBox> {
    let intro = doc.introspector();
    let front_end = typst::foundations::Label::new(typst::utils::PicoStr::intern(super::info::FRONT_MATTER_END))
        .and_then(|l| intro.query_label(l).ok())
        .and_then(|c| c.location())
        .and_then(|loc| intro.page(loc))
        .map_or(0, |p| p.get() as u32 - 1);
    let mut best: std::collections::BTreeMap<u32, MarkerBox> = std::collections::BTreeMap::new();
    for c in intro.query_labelled().iter() {
        let Some(label) = c.label() else { continue };
        let label = label.resolve();
        let Some(key) = label.as_str().strip_prefix(CHANGE_LABEL) else { continue };
        let Ok(n) = key.parse::<u32>() else { continue };
        let Some(pos) = c.location().and_then(|l| intro.position(l)) else { continue };
        let page = pos.page.get() as u32 - 1;
        let candidate = MarkerBox {
            kind: MarkerKind::Change,
            key: key.to_string(),
            page,
            x_pt: pos.point.x.to_pt(),
            y_pt: pos.point.y.to_pt(),
            width_pt: 0.0,
            height_pt: 0.0,
        };
        match best.get(&n) {
            // Keep the existing one unless it is in the front matter and this one isn't.
            Some(b) if !(b.page < front_end && page >= front_end) => {}
            _ => {
                best.insert(n, candidate);
            }
        }
    }
    best.into_values().collect()
}

/// `<tw-part:KEY>` → the whole first page of the part.
fn parts(doc: &Document) -> Vec<MarkerBox> {
    let intro = doc.introspector();
    intro
        .query_labelled()
        .iter()
        .filter_map(|c| {
            let label = c.label()?.resolve();
            let key = label.as_str().strip_prefix(PART_LABEL)?;
            let page = intro.page(c.location()?)?.get() - 1;
            let frame = &doc.pages().get(page)?.frame;
            Some(MarkerBox {
                kind: MarkerKind::Part,
                key: key.to_string(),
                page: page as u32,
                x_pt: 0.0,
                y_pt: 0.0,
                width_pt: frame.width().to_pt(),
                height_pt: frame.height().to_pt(),
            })
        })
        .collect()
}

#[derive(PartialEq)]
enum Close {
    /// Labelled element: closes at its end tag.
    Tag(Location),
    /// Metadata pair: closes at the matching `tw-field-end:KEY`.
    Pair,
}

struct Open {
    key: String,
    close: Close,
    seq: usize,
    /// left, top, right, bottom on the current page.
    bbox: Option<(f64, f64, f64, f64)>,
}

#[derive(Default)]
struct Walker {
    page: u32,
    open: Vec<Open>,
    seq: usize,
    out: Vec<(usize, MarkerBox)>,
}

impl Walker {
    fn walk(&mut self, frame: &Frame, ts: Transform) {
        for (pos, item) in frame.items() {
            match item {
                FrameItem::Group(group) => {
                    let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                    self.walk(&group.frame, ts);
                }
                FrameItem::Tag(Tag::Start(elem, _)) => self.start(elem),
                FrameItem::Tag(Tag::End(loc, ..)) => {
                    if let Some(i) = self.open.iter().rposition(|o| o.close == Close::Tag(*loc)) {
                        self.close(i);
                    }
                }
                FrameItem::Text(text) => {
                    let metrics = text.font.metrics();
                    let ascent = metrics.ascender.at(text.size);
                    let descent = metrics.descender.at(text.size).abs();
                    let a = Point::new(pos.x, pos.y - ascent).transform(ts);
                    let b = Point::new(pos.x + text.width(), pos.y + descent).transform(ts);
                    self.extend(a, b);
                }
                FrameItem::Shape(shape, _) => {
                    let bbox = shape.bbox(false);
                    self.extend((*pos + bbox.min).transform(ts), (*pos + bbox.max).transform(ts));
                }
                FrameItem::Image(_, size, _) => {
                    self.extend(pos.transform(ts), (*pos + size.to_point()).transform(ts));
                }
                FrameItem::Link(..) => {}
            }
        }
    }

    fn start(&mut self, elem: &Content) {
        if let Some(label) = elem.label()
            && let Some(key) = label.resolve().as_str().strip_prefix(FIELD_LABEL)
            && let Some(loc) = elem.location()
        {
            self.open(key.to_string(), Close::Tag(loc));
            return;
        }
        let Some(meta) = elem.to_packed::<MetadataElem>() else { return };
        let Value::Str(value) = &meta.value else { return };
        if let Some(key) = value.as_str().strip_prefix(FIELD_START) {
            self.open(key.to_string(), Close::Pair);
        } else if let Some(key) = value.as_str().strip_prefix(FIELD_END)
            && let Some(i) = self.open.iter().rposition(|o| o.close == Close::Pair && o.key == key)
        {
            self.close(i);
        }
    }

    fn open(&mut self, key: String, close: Close) {
        self.seq += 1;
        self.open.push(Open { key, close, seq: self.seq, bbox: None });
    }

    fn close(&mut self, i: usize) {
        let open = self.open.remove(i);
        self.emit(&open);
    }

    fn emit(&mut self, open: &Open) {
        if let Some((l, t, r, b)) = open.bbox {
            self.out.push((
                open.seq,
                MarkerBox {
                    kind: MarkerKind::Field,
                    key: open.key.clone(),
                    page: self.page,
                    x_pt: l,
                    y_pt: t,
                    width_pt: r - l,
                    height_pt: b - t,
                },
            ));
        }
    }

    /// A field continuing on the next page: box of this page's part.
    fn flush_page(&mut self) {
        let open = std::mem::take(&mut self.open);
        for mut o in open {
            self.emit(&o);
            o.bbox = None;
            self.open.push(o);
        }
    }

    fn extend(&mut self, a: Point, b: Point) {
        if self.open.is_empty() {
            return;
        }
        let (l, r) = (a.x.min(b.x).to_pt(), a.x.max(b.x).to_pt());
        let (t, bo) = (a.y.min(b.y).to_pt(), a.y.max(b.y).to_pt());
        for o in &mut self.open {
            o.bbox = Some(match o.bbox {
                Some((l0, t0, r0, b0)) => (l0.min(l), t0.min(t), r0.max(r), b0.max(bo)),
                None => (l, t, r, bo),
            });
        }
    }
}
