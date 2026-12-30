//! Glyphs without a font (Issue 12 §4): Typst lays out a `.notdef` glyph
//! (id 0) when no installed font has a letter, and prints an empty box without
//! a warning. After a compile we walk the laid-out pages in reading order and
//! report one warning per document: how many letters, the distinct letters
//! (first 10) and the first place.
//!
//! Walking a page is cached by its content hash (like page text), so typing
//! only walks the pages that changed. The hash leaves source spans out, so the
//! cache keeps only the span-free count and letters; the first place is found
//! in the current document on the pages that have missing letters.

use std::sync::Arc;

use engine_protocol::{Diagnostic, PageMeta, Severity};
use typst::layout::{Frame, FrameItem};
use typst::syntax::{Span, VirtualRoot};
use typst::text::TextItem;

use super::{Document, EngineWorld, span_sub_range};

/// Distinct letters shown in the warning.
const MAX_LETTERS: usize = 10;
/// Pages kept in the per-page cache (a 100-page document fits; only the
/// changed pages are walked again).
const CACHE_SIZE: usize = 512;

/// Where the first missing letter is in the source: span + byte offset inside
/// the span + byte length of the run.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Place {
    span: Span,
    offset: u32,
    len: u32,
}

/// Missing letters of one page without source spans (safe to cache by hash).
#[derive(Default, Clone)]
struct PageMissing {
    /// Missing letters (glyphs), not distinct.
    count: u32,
    /// Distinct letters in reading order, up to [`MAX_LETTERS`] + 1.
    letters: Vec<char>,
}

/// One walk of a page: cached values plus the first places in this document.
#[derive(Default)]
struct Scan {
    info: PageMissing,
    first: Option<Place>,
    first_project: Option<Place>,
}

#[derive(Default)]
pub struct MissingCache {
    entries: Vec<(u128, Arc<PageMissing>, u64)>,
    tick: u64,
    hits: u64,
    misses: u64,
}

impl MissingCache {
    /// One warning for the whole document, or `None` when every letter has a font.
    pub fn warning(
        &mut self,
        world: &EngineWorld,
        doc: &Document,
        metas: &[PageMeta],
        system_fonts: bool,
    ) -> Option<Diagnostic> {
        let mut count: u32 = 0;
        let mut letters: Vec<char> = Vec::new();
        let mut first: Option<Place> = None;
        let mut first_project: Option<Place> = None;
        for (i, meta) in metas.iter().enumerate() {
            let cached = self.lookup(meta.hash);
            // Fast path: a page without missing letters needs no walk, even on a cache hit.
            if cached.as_ref().is_some_and(|page| page.count == 0) {
                continue;
            }
            let scan = extract(doc, i)?;
            let page = match cached {
                Some(page) => page,
                None => {
                    let page = Arc::new(scan.info.clone());
                    self.insert(meta.hash, page.clone());
                    page
                }
            };
            count += page.count;
            for &c in &page.letters {
                if letters.len() < MAX_LETTERS + 1 && !letters.contains(&c) {
                    letters.push(c);
                }
            }
            if first.is_none() {
                first = scan.first;
            }
            if first_project.is_none() {
                first_project = scan.first_project;
            }
        }
        if count == 0 {
            return None;
        }
        let more = letters.len() > MAX_LETTERS;
        let letters: String = letters.iter().take(MAX_LETTERS).collect();
        let letters = if more { format!("{letters}…") } else { letters };
        let word = if count == 1 { "letter" } else { "letters" };
        let place = first_project.or(first);
        let span = place.and_then(|p| span_sub_range(world, p.span, p.offset, p.len as usize));
        Some(Diagnostic {
            severity: Severity::Warning,
            message: format!("Missing letters: {count} {word} ({letters})"),
            hints: vec![if system_fonts { "System fonts are on." } else { "System fonts are off." }.to_string()],
            span,
            trace: Vec::new(),
        })
    }

    /// Cached span-free missing letters of a page; updates the LRU counters.
    fn lookup(&mut self, hash: u128) -> Option<Arc<PageMissing>> {
        self.tick += 1;
        let tick = self.tick;
        if let Some((_, value, used)) = self.entries.iter_mut().find(|(h, _, _)| *h == hash) {
            *used = tick;
            self.hits += 1;
            return Some(value.clone());
        }
        self.misses += 1;
        None
    }

    fn insert(&mut self, hash: u128, value: Arc<PageMissing>) {
        self.tick += 1;
        if self.entries.len() >= CACHE_SIZE
            && let Some(oldest) = (0..self.entries.len()).min_by_key(|&i| self.entries[i].2)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((hash, value, self.tick));
    }

    /// `(hits, misses)` of the per-page walk (tests).
    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }

    /// Forget every page (new project or new fonts).
    pub fn clear(&mut self) {
        self.entries.clear();
        self.tick = 0;
        self.hits = 0;
        self.misses = 0;
    }
}

/// Walk one page for glyphs without a font, with places in this document.
fn extract(doc: &Document, page: usize) -> Option<Scan> {
    let page = doc.pages().get(page)?;
    let mut out = Scan::default();
    walk(&page.frame, &mut out);
    Some(out)
}

fn walk(frame: &Frame, out: &mut Scan) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => walk(&group.frame, out),
            FrameItem::Text(text) => scan_text(text, out),
            _ => {}
        }
    }
}

fn scan_text(text: &TextItem, out: &mut Scan) {
    for g in &text.glyphs {
        if g.id != 0 {
            continue;
        }
        let Some(cluster) = text.text.get(g.range()) else { continue };
        let project = g.span.0.id().is_some_and(|id| matches!(id.root(), VirtualRoot::Project));
        for (i, c) in cluster.char_indices() {
            // Spaces, control characters and joiners are not letters.
            if c.is_whitespace() || c.is_control() || typst::text::is_default_ignorable(c) {
                continue;
            }
            out.info.count += 1;
            if out.info.letters.len() < MAX_LETTERS + 1 && !out.info.letters.contains(&c) {
                out.info.letters.push(c);
            }
            let place = Place { span: g.span.0, offset: u32::from(g.span.1) + i as u32, len: c.len_utf8() as u32 };
            mark(&mut out.first, place);
            if project {
                mark(&mut out.first_project, place);
            }
        }
    }
}

/// Keep the first place and let it grow over the letters that follow it
/// directly, so a whole name is marked and not only its first letter.
fn mark(first: &mut Option<Place>, place: Place) {
    match first {
        None => *first = Some(place),
        Some(run) if run.span == place.span && run.offset + run.len == place.offset => run.len += place.len,
        Some(_) => {}
    }
}
