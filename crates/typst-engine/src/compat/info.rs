//! `DocumentInfo` via introspection: outline, labels, figures, cited keys,
//! front/back matter, body word count and template markers.

use std::collections::{HashMap, HashSet};

use comemo::Track;
use engine_protocol::{DocumentInfo, FigureInfo, HeadingInfo, LabelInfo, MarkerBox};
use typst::World;
use typst::WorldExt;
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Label, NativeElement, Packed, Smart, StyleChain};
use typst::introspection::{Introspector, Location, PagedPosition};
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst::model::{CiteElem, FigureElem, FigureKind, HeadingElem, Refable};
use typst::syntax::{Span, SyntaxKind, VirtualRoot};
use typst::utils::{PicoStr, Protected};

use super::markers::{CHANGE_LABEL, FIELD_LABEL, PART_LABEL};
use super::{Document, EngineWorld, source_pos};

/// Label templates put right before the main part (Issue 1 §6.1 hooks).
pub const FRONT_MATTER_END: &str = "tw-front-matter-end";
/// Label templates put at the start of the parts after the main text (Issue 2b §B9).
pub const BACK_MATTER_START: &str = "tw-back-matter-start";

/// `markers`: [`super::markers::markers`] of `doc` (cached by the engine).
pub fn document_info(world: &EngineWorld, doc: &Document, markers: &[MarkerBox]) -> DocumentInfo {
    let intro = doc.introspector();
    let page_of = |loc: Option<Location>| -> Option<u32> { Some(intro.page(loc?)?.get() as u32 - 1) };

    let headings = intro
        .query(&HeadingElem::ELEM.select())
        .iter()
        .filter_map(|c| {
            let h = c.to_packed::<HeadingElem>()?;
            let span = h.span();
            Some(HeadingInfo {
                level: h.resolve_level(StyleChain::default()).get() as u32,
                text: h.body.plain_text().trim().to_string(),
                number: h
                    .numbers
                    .as_ref()
                    .map(|n| n.trim().trim_end_matches('.').to_string())
                    .filter(|n| !n.is_empty()),
                page: page_of(c.location()).unwrap_or(0),
                span: span.id().and_then(|id| Some(source_pos(id, world.range(span)?.start))),
            })
        })
        .collect();

    let labels = intro
        .query_labelled()
        .iter()
        .filter_map(|c| {
            let name = c.label()?.resolve().as_str().to_string();
            // Field and change markers are reported in `markers` only (no `@` targets).
            if name.starts_with(FIELD_LABEL) || name.starts_with(CHANGE_LABEL) {
                return None;
            }
            Some(LabelInfo {
                kind: if name.starts_with(PART_LABEL) { "part".into() } else { c.elem().name().to_string() },
                name,
                page: page_of(c.location()),
            })
        })
        .collect();

    let figures = figures(world, doc);

    let mut seen = HashSet::new();
    let cited_keys = intro
        .query(&CiteElem::ELEM.select())
        .iter()
        .filter_map(|c| c.to_packed::<CiteElem>())
        .map(|c| c.key.resolve().as_str().to_string())
        .filter(|k| seen.insert(k.clone()))
        .collect();

    let label_position = |name: &str| {
        Label::new(PicoStr::intern(name))
            .and_then(|l| intro.query_label(l).ok())
            .and_then(|c| c.location())
            .and_then(|loc| intro.position(loc))
    };
    let start = label_position(FRONT_MATTER_END);
    let end = label_position(BACK_MATTER_START);
    let front_matter_pages = start.map_or(0, |p| p.page.get() as u32 - 1);

    DocumentInfo {
        page_count: doc.pages().len() as u32,
        headings,
        labels,
        figures,
        cited_keys,
        front_matter_pages,
        body_words: body_words(world, doc, start, end),
        markers: markers.to_vec(),
        back_matter_page: end.map(|p| p.page.get() as u32 - 1),
    }
}

fn figures(world: &EngineWorld, doc: &Document) -> Vec<FigureInfo> {
    let intro = doc.introspector();
    let elems = intro.query(&FigureElem::ELEM.select());
    if elems.is_empty() {
        return Vec::new();
    }
    // An engine over the final document's introspector, to display counters
    // exactly like the document does (per-chapter numbering etc.).
    let traced = Traced::default();
    let mut sink = Sink::new();
    let dyn_world: &dyn World = world;
    let introspector: &dyn Introspector = &**intro;
    let mut engine = Engine {
        library: world.library(),
        world: dyn_world.track(),
        introspector: Protected::new(introspector.track()),
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
    };
    elems
        .iter()
        .filter_map(|c| {
            let fig = c.to_packed::<FigureElem>()?;
            Some(FigureInfo {
                kind: match fig.kind.get_ref(StyleChain::default()) {
                    Smart::Custom(FigureKind::Elem(e)) => e.name().to_string(),
                    Smart::Custom(FigureKind::Name(n)) => n.to_string(),
                    Smart::Auto => "image".into(),
                },
                number: figure_number(&mut engine, fig),
                caption: fig
                    .caption
                    .get_ref(StyleChain::default())
                    .as_ref()
                    .map(|cap| cap.body.plain_text().trim().to_string())
                    .unwrap_or_default(),
                label: c.label().map(|l| l.resolve().as_str().to_string()),
                page: c.location().and_then(|l| intro.page(l)).map_or(0, |p| p.get() as u32 - 1),
            })
        })
        .collect()
}

fn figure_number(engine: &mut Engine, fig: &Packed<FigureElem>) -> Option<String> {
    let numbering = Refable::numbering(fig)?.clone();
    let loc = fig.location()?;
    let shown =
        Refable::counter(fig).display_at(engine, loc, StyleChain::default(), &numbering, fig.span()).ok()?.plain_text();
    let n = shown.trim().trim_end_matches('.').to_string();
    (!n.is_empty()).then_some(n)
}

/// Words of prose in project files shown between the front-matter label and
/// the back-matter label (each bound only when present). Counts each markup text node once (running
/// headers repeating a heading don't count twice); skips raw, math, code
/// strings, labels, refs/cites and URLs, and anything coming from packages
/// (template boilerplate).
fn body_words(world: &EngineWorld, doc: &Document, start: Option<PagedPosition>, end: Option<PagedPosition>) -> u32 {
    let mut spans = HashSet::new();
    for (i, page) in doc.pages().iter().enumerate() {
        let min_y = match start {
            Some(p) if i + 1 < p.page.get() => continue,
            Some(p) if i + 1 == p.page.get() => Some(p.point.y.to_pt() - 0.5),
            _ => None,
        };
        // Text whose baseline is above the back-matter label on its page.
        let max_y = match end {
            Some(p) if i + 1 > p.page.get() => continue,
            Some(p) if i + 1 == p.page.get() => Some(p.point.y.to_pt()),
            _ => None,
        };
        collect_text_spans(&page.frame, Transform::identity(), (min_y, max_y), &mut spans);
    }

    // Text node ranges per project file.
    let mut per_file: HashMap<_, Vec<std::ops::Range<usize>>> = HashMap::new();
    for span in spans {
        let Some(id) = span.id() else { continue };
        if !matches!(id.root(), VirtualRoot::Project) {
            continue;
        }
        let Ok(source) = world.source(id) else { continue };
        let Some(node) = source.find(span) else { continue };
        if node.kind() != SyntaxKind::Text {
            continue;
        }
        let mut excluded = false;
        let mut parent = node.parent();
        while let Some(p) = parent {
            if matches!(p.kind(), SyntaxKind::Raw | SyntaxKind::Equation | SyntaxKind::Ref | SyntaxKind::Str) {
                excluded = true;
                break;
            }
            parent = p.parent();
        }
        if !excluded {
            per_file.entry(id).or_default().push(node.range());
        }
    }

    let mut words = 0u32;
    for (id, mut ranges) in per_file {
        let Ok(source) = world.source(id) else { continue };
        let text = source.text();
        ranges.sort_by_key(|r| r.start);
        let mut joined = String::new();
        let mut prev_end: Option<usize> = None;
        for r in ranges {
            if let Some(end) = prev_end {
                let gap = text.get(end..r.start).unwrap_or(" ");
                // `don't` is Text + SmartQuote + Text: keep it one word.
                if gap.is_empty() || !gap.chars().all(|c| matches!(c, '\'' | '’' | '-')) {
                    joined.push(' ');
                }
            }
            joined.push_str(&text[r.clone()]);
            prev_end = Some(r.end);
        }
        words += count_words(&joined);
    }
    words
}

/// Whitespace-separated tokens containing a letter or digit.
pub fn count_words(text: &str) -> u32 {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as u32
}

fn collect_text_spans(frame: &Frame, ts: Transform, bounds: (Option<f64>, Option<f64>), out: &mut HashSet<Span>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                collect_text_spans(&group.frame, ts, bounds, out);
            }
            FrameItem::Text(text) => {
                let y = Point::new(pos.x, pos.y).transform(ts).y.to_pt();
                if bounds.0.is_some_and(|min| y < min) || bounds.1.is_some_and(|max| y >= max) {
                    continue;
                }
                out.extend(text.glyphs.iter().map(|g| g.span.0).filter(|s| !s.is_detached()));
            }
            _ => {}
        }
    }
}
