//! Page text for the preview's selectable text layer (Issue 2b §B1).
//!
//! Text items are visited in frame order (= layout order: column by column,
//! cell by cell), which is the reading order of the page. Neighbouring items
//! on the same baseline (a word in italics, a citation inside a sentence) are
//! merged into one run; a space is inserted where two merged items have a
//! visible gap but no space glyph between them. Spaces between words are
//! shaped as glyphs by Typst (stretched for justified text), so they are part
//! of the item text with their real (justified) advance.
//!
//! Geometry is extracted once per page hash ([`Extracted`], cached by the
//! engine); source positions are resolved on every request from the stored
//! spans, because offsets shift when text before them changes without
//! changing the page's look.

use engine_protocol::{PageText, SourcePos, TextRun};
use typst::WorldExt;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::syntax::{Span, VirtualRoot};
use typst::text::TextItem;

use super::{Document, EngineWorld, source_pos};

/// Runs of one page without source positions, plus the span of each run's
/// first glyph (resolved per request by [`resolve`]).
pub struct Extracted {
    runs: Vec<TextRun>,
    spans: Vec<Option<(Span, u16)>>,
}

/// Text runs of `page` in reading order (`None` if the page doesn't exist).
pub fn extract(doc: &Document, page: usize) -> Option<Extracted> {
    let page = doc.pages().get(page)?;
    let mut builder = Builder::default();
    walk(&page.frame, Transform::identity(), &mut builder);
    builder.finish_run();
    Some(Extracted { runs: builder.runs, spans: builder.spans })
}

/// The protocol value of `extracted` with source positions for the current
/// state of the project files.
pub fn resolve(world: &EngineWorld, extracted: &Extracted, page: u32, hash: u128) -> PageText {
    let runs = extracted
        .runs
        .iter()
        .zip(&extracted.spans)
        .map(|(run, span)| TextRun { source: span.and_then(|s| source_of(world, s)), ..run.clone() })
        .collect();
    PageText { page, hash, runs }
}

fn source_of(world: &EngineWorld, (span, offset): (Span, u16)) -> Option<SourcePos> {
    let id = span.id()?;
    if !matches!(id.root(), VirtualRoot::Project) {
        return None;
    }
    let range = world.range(span)?;
    Some(source_pos(id, (range.start + usize::from(offset)).min(range.end)))
}

/// Same baseline (pt): items closer than this are on one line.
const SAME_BASELINE: f64 = 0.1;

#[derive(Default)]
struct Builder {
    runs: Vec<TextRun>,
    spans: Vec<Option<(Span, u16)>>,
    /// Run being built (not yet in `runs`) and its first glyph span.
    current: Option<(TextRun, Option<(Span, u16)>)>,
    /// Baseline of the last pushed item (line detection).
    last_baseline: Option<(f64, f64)>,
    line: u32,
}

/// One text item in page coordinates.
struct Piece {
    text: String,
    /// Start x of every char relative to `x`.
    char_x: Vec<f32>,
    x: f64,
    width: f64,
    baseline: f64,
    ascent: f64,
    descent: f64,
    size: f64,
    span: Option<(Span, u16)>,
}

impl Builder {
    fn push(&mut self, piece: Piece) {
        if piece.text.is_empty() {
            return;
        }
        // Line index: a new line when the baseline moves by more than half
        // the font size (superscripts stay on their line).
        let same_line =
            self.last_baseline.is_some_and(|(b, size)| (piece.baseline - b).abs() < 0.5 * size.max(piece.size));
        if !same_line && self.last_baseline.is_some() {
            self.line += 1;
        }
        self.last_baseline = Some((piece.baseline, piece.size));

        if let Some((run, span)) = &mut self.current {
            let gap = piece.x - (run.x_pt + run.width_pt);
            let mergeable = same_line
                && (piece.baseline - run.baseline_pt).abs() < SAME_BASELINE
                && (piece.size - run.size_pt).abs() < 0.01
                && gap > -0.5
                && gap < piece.size;
            if mergeable {
                let needs_space = gap > 0.1 * piece.size
                    && !run.text.ends_with(char::is_whitespace)
                    && !piece.text.starts_with(char::is_whitespace);
                if needs_space {
                    run.text.push(' ');
                    run.char_x.push(run.width_pt as f32);
                }
                let shift = piece.x - run.x_pt;
                run.text.push_str(&piece.text);
                run.char_x.extend(piece.char_x.iter().map(|&cx| (f64::from(cx) + shift) as f32));
                let top = (piece.baseline - piece.ascent).min(run.y_pt);
                let bottom = (piece.baseline + piece.descent).max(run.y_pt + run.height_pt);
                run.y_pt = top;
                run.height_pt = bottom - top;
                run.width_pt = (piece.x + piece.width - run.x_pt).max(run.width_pt);
                if span.is_none() {
                    *span = piece.span;
                }
                return;
            }
        }
        self.finish_run();
        let run = TextRun {
            text: piece.text,
            x_pt: piece.x,
            y_pt: piece.baseline - piece.ascent,
            width_pt: piece.width,
            height_pt: piece.ascent + piece.descent,
            baseline_pt: piece.baseline,
            size_pt: piece.size,
            char_x: piece.char_x,
            line: self.line,
            source: None,
        };
        self.current = Some((run, piece.span));
    }

    fn finish_run(&mut self) {
        if let Some((mut run, span)) = self.current.take() {
            // End-of-line whitespace is kept by Typst with a zero advance.
            while run.text.ends_with(char::is_whitespace) {
                run.text.pop();
                run.char_x.pop();
            }
            if run.text.is_empty() {
                return;
            }
            self.runs.push(run);
            self.spans.push(span);
        }
    }
}

fn walk(frame: &Frame, ts: Transform, out: &mut Builder) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(group) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(group.transform);
                walk(&group.frame, ts, out);
            }
            FrameItem::Text(text) => {
                if let Some(piece) = piece(text, ts.pre_concat(Transform::translate(pos.x, pos.y))) {
                    out.push(piece);
                }
            }
            _ => {}
        }
    }
}

/// A text item placed with `ts` (origin = start of the baseline). Rotated or
/// mirrored text is skipped (the text layer has no angle).
fn piece(text: &TextItem, ts: Transform) -> Option<Piece> {
    if ts.kx.get().abs() > 1e-6 || ts.ky.get().abs() > 1e-6 || ts.sx.get() <= 0.0 || ts.sy.get() <= 0.0 {
        return None;
    }
    let (sx, sy) = (ts.sx.get(), ts.sy.get());
    let origin = Point::zero().transform(ts);
    let size = text.size.to_pt();

    // Pen position of every char (the first glyph covering it; ligatures split
    // their advance evenly over their chars).
    let chars: Vec<(usize, char)> = text.text.char_indices().collect();
    let mut char_x: Vec<Option<f64>> = vec![None; chars.len()];
    let mut pen = Abs::zero();
    for g in &text.glyphs {
        let advance = g.x_advance.at(text.size);
        let range = g.range();
        let covered = chars.partition_point(|c| c.0 < range.start)..chars.partition_point(|c| c.0 < range.end);
        let n = covered.len().max(1) as f64;
        for (k, i) in covered.enumerate() {
            if char_x[i].is_none() {
                char_x[i] = Some((pen + advance * (k as f64 / n)).to_pt());
            }
        }
        pen += advance;
    }
    let width = pen.to_pt();
    // Chars without a glyph sit where the next glyph-backed char starts.
    let mut next = width;
    for x in char_x.iter_mut().rev() {
        match x {
            Some(v) => next = *v,
            None => *x = Some(next),
        }
    }

    let metrics = text.font.metrics();
    let ascent = metrics.ascender.at(text.size).to_pt() * sy;
    let descent = metrics.descender.at(text.size).to_pt().abs() * sy;
    let span = text.glyphs.iter().map(|g| g.span).find(|(s, _)| !s.is_detached());
    Some(Piece {
        // A hyphen at a line break is a soft hyphen in the text: show it as
        // the visible hyphen it is (copied text reads like in a PDF viewer).
        text: chars.iter().map(|&(_, c)| if c == '\u{AD}' { '-' } else { c }).collect(),
        char_x: char_x.into_iter().map(|x| (x.unwrap_or(0.0) * sx) as f32).collect(),
        x: origin.x.to_pt(),
        width: width * sx,
        baseline: origin.y.to_pt(),
        ascent,
        descent,
        size: size * sy,
        span,
    })
}
