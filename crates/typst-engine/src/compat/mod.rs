//! Everything that touches the `typst*` crate APIs (Issue 2 §11): a new Typst
//! version should only require changes in this folder. The rest of the engine
//! (request handling, caches, I/O) works with the protocol types and the
//! opaque [`Document`].

pub mod export;
pub mod fonts;
pub mod ide;
pub mod info;
pub mod markers;
pub mod missing;
pub mod refs;
pub mod render;
pub mod strings;
pub mod text;
pub mod world;

use std::hash::{Hash, Hasher};

use engine_protocol::{Diagnostic, PageMeta, Severity, SourcePos, SourceRange, TracePoint};
use typst::World;
use typst::WorldExt;
use typst::diag::{SourceDiagnostic, Warned};
use typst::layout::{Frame, FrameItem};
use typst::model::Destination;
use typst::syntax::{DiagSpan, FileId, VirtualRoot};
use typst_layout::{Page, PagedDocument};

pub use world::EngineWorld;

/// Typst version linked into this binary.
pub const TYPST_VERSION: &str = "0.15.1";

/// A compiled document (cheap to clone).
pub type Document = PagedDocument;

pub struct Compiled {
    /// `None` when there are errors.
    pub document: Option<Document>,
    /// Errors first, then warnings.
    pub diagnostics: Vec<Diagnostic>,
}

/// Compile the open project and evict stale memoization entries.
pub fn compile(world: &mut EngineWorld) -> Compiled {
    world.reset();
    let Warned { output, warnings } = typst::compile::<PagedDocument>(&*world);
    let mut diagnostics = Vec::new();
    let document = match output {
        Ok(doc) => Some(doc),
        Err(errors) => {
            diagnostics.extend(errors.iter().map(|d| convert_diagnostic(world, d)));
            None
        }
    };
    diagnostics.extend(warnings.iter().map(|d| convert_diagnostic(world, d)));
    comemo::evict(10);
    Compiled { document, diagnostics }
}

pub fn page_count(doc: &Document) -> usize {
    doc.pages().len()
}

/// Size + visual hash of every page.
pub fn page_metas(doc: &Document) -> Vec<PageMeta> {
    doc.pages()
        .iter()
        .map(|p| PageMeta {
            hash: typst::utils::hash128(&VisualPage(p)),
            width_pt: p.frame.width().to_pt(),
            height_pt: p.frame.height().to_pt(),
        })
        .collect()
}

/// Hashes what a page *looks like*: frame items without introspection tags
/// and without source spans (both shift when unrelated content changes or a
/// file is reparsed, although nothing visible on the page does). Unchanged
/// pages keep their hash, so the preview caches (`twpreview://…?h=`) stay warm,
/// and an incrementally edited document hashes like a freshly parsed one.
struct VisualPage<'a>(&'a Page);

impl Hash for VisualPage<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.fill.hash(state);
        hash_frame(&self.0.frame, state);
    }
}

fn hash_frame<H: Hasher>(frame: &Frame, state: &mut H) {
    frame.size().hash(state);
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Tag(_) => {}
            FrameItem::Group(group) => {
                (0u8, pos, group.transform, &group.clip).hash(state);
                hash_frame(&group.frame, state);
            }
            FrameItem::Text(text) => {
                (1u8, pos, &text.font, text.size, &text.fill, &text.stroke).hash(state);
                (text.lang, text.region, &text.text).hash(state);
                state.write_usize(text.glyphs.len());
                for g in &text.glyphs {
                    (g.id, g.x_advance, g.x_offset, g.y_advance, g.y_offset, &g.range).hash(state);
                }
            }
            FrameItem::Shape(shape, _) => (2u8, pos, shape).hash(state),
            FrameItem::Image(image, size, _) => (3u8, pos, image, size).hash(state),
            FrameItem::Link(dest, size) => {
                (4u8, pos, size).hash(state);
                // Only external links end up in the SVG.
                if let Destination::Url(url) = dest {
                    url.hash(state);
                }
            }
        }
    }
}

/// Project-relative path and package of a file id.
pub fn file_path(id: FileId) -> (String, Option<String>) {
    let path = id.vpath().get_without_slash().to_string();
    let package = match id.root() {
        VirtualRoot::Project => None,
        VirtualRoot::Package(spec) => Some(spec.to_string()),
    };
    (path, package)
}

pub fn source_pos(id: FileId, offset: usize) -> SourcePos {
    let (path, package) = file_path(id);
    SourcePos { path, package, offset: offset as u32 }
}

/// Resolve a span to a source range (with 1-based line/col).
pub fn span_range(world: &EngineWorld, span: impl Into<DiagSpan>) -> Option<SourceRange> {
    let span: DiagSpan = span.into();
    let id = span.id()?;
    let range = world.range(span)?;
    let source = world.source(id).ok()?;
    let (line, col) = source.lines().byte_to_line_column(range.start).unwrap_or((0, 0));
    let (path, package) = file_path(id);
    Some(SourceRange {
        path,
        package,
        start: range.start as u32,
        end: range.end as u32,
        line: line as u32 + 1,
        col: col as u32 + 1,
    })
}

/// Source range of `len` bytes at byte `offset` inside `span` (the second part
/// of a `(Span, u16)` text span, e.g. a glyph's source position).
pub fn span_sub_range(world: &EngineWorld, span: typst::syntax::Span, offset: u32, len: usize) -> Option<SourceRange> {
    let id = span.id()?;
    let range = world.range(span)?;
    let source = world.source(id).ok()?;
    let text = source.text();
    let mut start = (range.start + offset as usize).min(range.end).min(text.len());
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = (start + len).min(text.len());
    while end > start && !text.is_char_boundary(end) {
        end -= 1;
    }
    let (line, col) = source.lines().byte_to_line_column(start).unwrap_or((0, 0));
    let (path, package) = file_path(id);
    Some(SourceRange {
        path,
        package,
        start: start as u32,
        end: end as u32,
        line: line as u32 + 1,
        col: col as u32 + 1,
    })
}

fn convert_diagnostic(world: &EngineWorld, d: &SourceDiagnostic) -> Diagnostic {
    Diagnostic {
        severity: match d.severity {
            typst::diag::Severity::Error => Severity::Error,
            typst::diag::Severity::Warning => Severity::Warning,
        },
        message: d.message.to_string(),
        hints: d.hints.iter().map(|h| h.v.to_string()).collect(),
        span: span_range(world, d.span),
        trace: d
            .trace
            .iter()
            .map(|t| TracePoint { message: t.v.to_string(), span: span_range(world, t.span) })
            .collect(),
    }
}
