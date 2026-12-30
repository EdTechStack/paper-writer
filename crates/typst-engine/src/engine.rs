//! Request handling. One engine process serves one project at a time; requests
//! are processed in arrival order. Between requests the engine pre-renders
//! the pages around the last reported viewport ([`Engine::idle_step`]).

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use engine_protocol::{
    CompileResult, ExportPdf, MarkerBox, OpenProject, PageMeta, RenderFormat, RenderedFormat, RenderedPage, Request,
    Response, Severity, TextEdit,
};

use crate::EventSink;
use crate::compat::fonts::{FontKey, Fonts};
use crate::compat::{self, Document, EngineWorld};

/// Typst version linked into this binary.
pub const TYPST_VERSION: &str = compat::TYPST_VERSION;

/// Rendered pages kept in memory.
pub const PAGE_CACHE_SIZE: usize = 64;
/// SVGs larger than this are replaced by a PNG (Issue 2 §1.2).
pub const SVG_LIMIT: usize = 4 << 20;
/// Pages around each viewport page that are rendered eagerly.
pub const EAGER_RADIUS: usize = 2;
const DEFAULT_FALLBACK_SCALE: f32 = 2.0;

pub enum Flow {
    Continue,
    Exit,
}

pub struct Engine {
    events: EventSink,
    fonts: Option<(FontKey, Arc<Fonts>)>,
    world: Option<EngineWorld>,
    /// Last successful document (kept when a newer compile fails).
    document: Option<Document>,
    metas: Vec<PageMeta>,
    /// Template markers of `document` (computed on first use).
    markers: Option<Arc<[MarkerBox]>>,
    cache: PageCache,
    /// Page text by page hash (Issue 2b §B1), next to the rendered pages.
    text_cache: TextCache,
    /// Missing letters by page hash (Issue 12 §4).
    missing_cache: compat::missing::MissingCache,
    viewport: Vec<u32>,
    fallback_scale: f32,
    /// Pages to pre-render when idle (front first).
    eager: VecDeque<usize>,
}

impl Engine {
    pub fn new(events: EventSink) -> Self {
        Self {
            events,
            fonts: None,
            world: None,
            document: None,
            metas: Vec::new(),
            markers: None,
            cache: PageCache::default(),
            text_cache: TextCache::default(),
            missing_cache: compat::missing::MissingCache::default(),
            viewport: Vec::new(),
            fallback_scale: DEFAULT_FALLBACK_SCALE,
            eager: VecDeque::new(),
        }
    }

    pub fn handle(&mut self, request: Request) -> (Response, Flow) {
        let response = match request {
            Request::Shutdown => return (Response::Ok, Flow::Exit),
            Request::Open(open) => self.open(&open),
            Request::SetFile { path, content } => {
                self.with_world(|w| w.set_overlay(&path, content).map(|()| Response::Ok))
            }
            Request::Update { path, edits } => self.update(&path, &edits),
            Request::SetInputs { inputs } => self.with_world(|w| {
                w.set_library(compat::world::library(&inputs));
                Ok(Response::Ok)
            }),
            Request::Compile { rev } => self.compile(rev),
            Request::Viewport { pages } => {
                self.viewport = pages;
                self.schedule_eager(&[]);
                Response::Ok
            }
            Request::RenderPages { pages, format } => self.render_pages(&pages, format),
            Request::RenderThumbnail { page, width_px } => self.thumbnail(page as usize, width_px),
            Request::ExportPdf(export) => self.export_pdf(&export),
            Request::JumpFromClick { page, x_pt, y_pt } => {
                let markers = self.markers();
                match (&self.world, &self.document) {
                    (Some(w), Some(doc)) => {
                        Response::Jump(compat::ide::jump_from_click(w, doc, &markers, page as usize, x_pt, y_pt))
                    }
                    (None, _) => no_project(),
                    (_, None) => Response::Jump(None),
                }
            }
            Request::JumpFromCursor { path, offset } => {
                let markers = self.markers();
                self.with_source(&path, offset, |_, doc, source, offset| {
                    Response::CursorBoxes(
                        doc.map(|d| compat::ide::cursor_boxes(d, &markers, source, offset)).unwrap_or_default(),
                    )
                })
            }
            Request::Autocomplete { path, offset, explicit } => {
                self.with_source(&path, offset, |w, doc, source, offset| {
                    Response::Completions(compat::ide::autocomplete(w, doc, source, offset, explicit))
                })
            }
            Request::Tooltip { path, offset } => self.with_source(&path, offset, |w, doc, source, offset| {
                Response::Tooltip(compat::ide::tooltip(w, doc, source, offset))
            }),
            Request::Definition { path, offset } => self.with_source(&path, offset, |w, doc, source, offset| {
                Response::Definition(compat::ide::definition(w, doc, source, offset))
            }),
            Request::DocumentInfo => {
                let markers = self.markers();
                match (&self.world, &self.document) {
                    (Some(w), Some(doc)) => Response::DocumentInfo(compat::info::document_info(w, doc, &markers)),
                    (None, _) => no_project(),
                    (_, None) => Response::Error { message: "nothing compiled yet".into() },
                }
            }
            Request::FormatReferences(req) => {
                self.with_world(|w| compat::refs::format_references(w, &req).map(Response::References))
            }
            Request::ListFonts => match &self.fonts {
                Some((_, fonts)) => Response::Fonts(fonts.families().to_vec()),
                None => no_project(),
            },
            Request::PageText { page } => self.page_text(page as usize),
        };
        (response, Flow::Continue)
    }

    /// Whether [`Self::idle_step`] has work (pre-rendering).
    pub fn has_idle_work(&self) -> bool {
        !self.eager.is_empty()
    }

    /// Pre-render one page of the eager queue into the cache.
    pub fn idle_step(&mut self) {
        let Some(page) = self.eager.pop_front() else { return };
        let format = RenderFormat::Svg { fallback_scale: self.fallback_scale };
        let _ = self.render_page(page, format);
    }

    /// The last successful document (tests, benches).
    pub fn document(&self) -> Option<&Document> {
        self.document.as_ref()
    }

    /// Field/part markers of the last successful document (cached per compile).
    fn markers(&mut self) -> Arc<[MarkerBox]> {
        let Some(doc) = &self.document else { return Arc::from([]) };
        self.markers.get_or_insert_with(|| compat::markers::markers(doc).into()).clone()
    }

    fn open(&mut self, open: &OpenProject) -> Response {
        let key = FontKey { dirs: open.font_dirs.clone(), system: open.system_fonts };
        let fonts = match &self.fonts {
            Some((k, f)) if *k == key => f.clone(),
            _ => {
                let cache = open
                    .package_cache
                    .as_deref()
                    .and_then(Path::parent)
                    .map(|components| components.join("cache").join("font-index.json"));
                let fonts = Arc::new(Fonts::load(&key, cache.as_deref()));
                self.fonts = Some((key, fonts.clone()));
                fonts
            }
        };
        match EngineWorld::new(open, fonts, self.events.clone()) {
            Ok(world) => {
                self.world = Some(world);
                self.document = None;
                self.markers = None;
                self.metas.clear();
                self.cache = PageCache::default();
                self.text_cache = TextCache::default();
                self.missing_cache.clear();
                self.eager.clear();
                self.viewport.clear();
                Response::Ok
            }
            Err(message) => Response::Error { message },
        }
    }

    fn with_world(&mut self, f: impl FnOnce(&mut EngineWorld) -> Result<Response, String>) -> Response {
        match self.world.as_mut() {
            Some(w) => f(w).unwrap_or_else(|message| Response::Error { message }),
            None => no_project(),
        }
    }

    fn with_source(
        &self,
        path: &str,
        offset: u32,
        f: impl FnOnce(&EngineWorld, Option<&Document>, &typst::syntax::Source, usize) -> Response,
    ) -> Response {
        let Some(world) = &self.world else { return no_project() };
        let source = match world.source_of(path) {
            Ok(s) => s,
            Err(message) => return Response::Error { message },
        };
        let text = source.text();
        let mut offset = (offset as usize).min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        f(world, self.document.as_ref(), &source, offset)
    }

    fn update(&mut self, path: &str, edits: &[TextEdit]) -> Response {
        self.with_world(|w| w.update(path, edits).map(|()| Response::Ok))
    }

    fn compile(&mut self, rev: u64) -> Response {
        let system_fonts = self.fonts.as_ref().is_some_and(|(key, _)| key.system);
        let Some(world) = self.world.as_mut() else { return no_project() };
        let started = Instant::now();
        let compiled = compat::compile(world);
        let ok = compiled.document.is_some();
        let mut diagnostics = compiled.diagnostics;
        let mut changed = Vec::new();
        if let Some(doc) = compiled.document {
            let metas = compat::page_metas(&doc);
            changed = metas
                .iter()
                .enumerate()
                .filter(|(i, m)| self.metas.get(*i).is_none_or(|old| old.hash != m.hash))
                .map(|(i, _)| i)
                .collect();
            if let Some(warning) = self.missing_cache.warning(world, &doc, &metas, system_fonts) {
                diagnostics.push(warning);
            }
            self.metas = metas;
            self.document = Some(doc);
            self.markers = None;
        }
        let duration_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
        debug_assert!(ok || diagnostics.iter().any(|d| d.severity == Severity::Error));
        self.schedule_eager(&changed);
        Response::Compiled(CompileResult {
            rev,
            ok,
            duration_ms,
            diagnostics,
            page_count: self.metas.len() as u32,
            pages: self.metas.clone(),
        })
    }

    /// Missing-letter page cache counters `(hits, misses)` (tests).
    pub fn missing_cache_stats(&self) -> (u64, u64) {
        self.missing_cache.stats()
    }

    /// Queue viewport pages (± [`EAGER_RADIUS`]) that aren't cached yet:
    /// changed visible pages first, then the rest by distance.
    fn schedule_eager(&mut self, changed: &[usize]) {
        self.eager.clear();
        let count = self.metas.len();
        if count == 0 {
            return;
        }
        let viewport: Vec<usize> = self.viewport.iter().map(|&p| p as usize).filter(|&p| p < count).collect();
        let mut wanted: Vec<(usize, usize)> = Vec::new();
        for &v in &viewport {
            for p in v.saturating_sub(EAGER_RADIUS)..=(v + EAGER_RADIUS).min(count - 1) {
                let distance = p.abs_diff(v) + if changed.contains(&p) && p == v { 0 } else { 1 };
                match wanted.iter_mut().find(|(q, _)| *q == p) {
                    Some(entry) => entry.1 = entry.1.min(distance),
                    None => wanted.push((p, distance)),
                }
            }
        }
        wanted.sort_by_key(|&(p, d)| (d, p));
        let svg_key = |hash| CacheKey { hash, png_scale: None };
        for (p, _) in wanted {
            if !self.cache.contains(&svg_key(self.metas[p].hash)) {
                self.eager.push_back(p);
            }
        }
    }

    fn render_pages(&mut self, pages: &[u32], format: RenderFormat) -> Response {
        if self.document.is_none() {
            return Response::Error { message: "nothing compiled yet".into() };
        }
        if let RenderFormat::Svg { fallback_scale } = format
            && fallback_scale.is_finite()
            && fallback_scale > 0.0
        {
            self.fallback_scale = fallback_scale;
        }
        let mut out = Vec::with_capacity(pages.len());
        for &page in pages {
            match self.render_page(page as usize, format) {
                Ok(rendered) => out.push(rendered),
                Err(message) => return Response::Error { message },
            }
        }
        // Requested pages don't need pre-rendering any more.
        self.eager.retain(|p| !pages.contains(&(*p as u32)));
        Response::Rendered(out)
    }

    fn render_page(&mut self, page: usize, format: RenderFormat) -> Result<RenderedPage, String> {
        let doc = self.document.as_ref().ok_or("nothing compiled yet")?;
        let meta = self.metas.get(page).ok_or_else(|| format!("page {page} does not exist"))?;
        let key = CacheKey {
            hash: meta.hash,
            png_scale: match format {
                RenderFormat::Svg { .. } => None,
                RenderFormat::Png { scale } => Some(scale.to_bits()),
            },
        };
        let (format, bytes) = match self.cache.get(&key) {
            Some(hit) => hit,
            None => {
                let rendered = match format {
                    RenderFormat::Svg { fallback_scale } => {
                        let svg = compat::render::svg(doc, page).ok_or("page does not exist")?;
                        if svg.len() > SVG_LIMIT {
                            let png = compat::render::png(doc, page, f64::from(fallback_scale))?;
                            (RenderedFormat::Png, Arc::new(png.bytes))
                        } else {
                            (RenderedFormat::Svg, Arc::new(svg.into_bytes()))
                        }
                    }
                    RenderFormat::Png { scale } => {
                        let png = compat::render::png(doc, page, f64::from(scale))?;
                        (RenderedFormat::Png, Arc::new(png.bytes))
                    }
                };
                self.cache.insert(key, rendered.clone());
                rendered
            }
        };
        Ok(RenderedPage { page: page as u32, hash: meta.hash, format, bytes: bytes.to_vec() })
    }

    fn page_text(&mut self, page: usize) -> Response {
        let (Some(world), Some(doc)) = (&self.world, &self.document) else {
            return Response::Error { message: "nothing compiled yet".into() };
        };
        let Some(meta) = self.metas.get(page) else {
            return Response::Error { message: format!("page {page} does not exist") };
        };
        let extracted = match self.text_cache.get(meta.hash) {
            Some(hit) => hit,
            None => {
                let Some(extracted) = compat::text::extract(doc, page) else {
                    return Response::Error { message: format!("page {page} does not exist") };
                };
                let extracted = Arc::new(extracted);
                self.text_cache.insert(meta.hash, extracted.clone());
                extracted
            }
        };
        Response::PageText(compat::text::resolve(world, &extracted, page as u32, meta.hash))
    }

    /// Page text cache counters `(hits, misses)` (tests).
    pub fn page_text_cache_stats(&self) -> (u64, u64) {
        (self.text_cache.hits, self.text_cache.misses)
    }

    fn thumbnail(&self, page: usize, width_px: u32) -> Response {
        let Some(doc) = &self.document else {
            return Response::Error { message: "nothing compiled yet".into() };
        };
        let Some(width_pt) = compat::render::page_width_pt(doc, page) else {
            return Response::Error { message: format!("page {page} does not exist") };
        };
        if width_pt <= 0.0 || width_px == 0 {
            return Response::Error { message: "empty page".into() };
        }
        match compat::render::png(doc, page, f64::from(width_px) / width_pt) {
            Ok(png) => Response::Thumbnail { png: png.bytes, width: png.width, height: png.height },
            Err(message) => Response::Error { message },
        }
    }

    fn export_pdf(&mut self, export: &ExportPdf) -> Response {
        let Some(world) = self.world.as_mut() else { return no_project() };
        // Compile with the export inputs (then restore the editor's), or use the
        // last successful build.
        let doc = match &export.inputs {
            Some(inputs) => {
                let previous = world.set_library(compat::world::library(inputs));
                let compiled = compat::compile(world);
                world.set_library(previous);
                match compiled.document {
                    Some(doc) => doc,
                    None => return Response::Error { message: first_error(&compiled.diagnostics) },
                }
            }
            None => match &self.document {
                Some(doc) => doc.clone(),
                None => {
                    let compiled = compat::compile(world);
                    match compiled.document {
                        Some(doc) => doc,
                        None => return Response::Error { message: first_error(&compiled.diagnostics) },
                    }
                }
            },
        };
        let pdf = match compat::export::pdf(&doc, export.standard, export.pages.as_deref(), export.ident.as_deref()) {
            Ok(pdf) => pdf,
            Err(message) => return Response::Error { message },
        };
        let out = &export.out;
        if let Some(dir) = out.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = out.with_extension("pdf.part");
        match std::fs::write(&tmp, &pdf.bytes).and_then(|_| tw_core::fsutil::rename(&tmp, out)) {
            Ok(()) => Response::Exported { out: out.clone(), bytes: pdf.bytes.len() as u64, pages: pdf.pages },
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Response::Error { message: format!("writing {}: {e}", out.display()) }
            }
        }
    }
}

fn first_error(diags: &[engine_protocol::Diagnostic]) -> String {
    match diags.iter().find(|d| d.severity == Severity::Error) {
        Some(d) => match &d.span {
            Some(s) => format!("{}:{}: {}", s.path, s.line, d.message),
            None => d.message.clone(),
        },
        None => "compilation failed".into(),
    }
}

fn no_project() -> Response {
    Response::Error { message: "no project open".into() }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CacheKey {
    hash: u128,
    /// `None` = SVG (or its PNG fallback).
    png_scale: Option<u32>,
}

type CachedPage = (RenderedFormat, Arc<Vec<u8>>);

/// Small LRU of rendered pages keyed by page hash.
#[derive(Default)]
struct PageCache {
    entries: Vec<(CacheKey, CachedPage, u64)>,
    tick: u64,
}

impl PageCache {
    fn contains(&self, key: &CacheKey) -> bool {
        self.entries.iter().any(|(k, _, _)| k == key)
    }

    fn get(&mut self, key: &CacheKey) -> Option<CachedPage> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.iter_mut().find(|(k, _, _)| k == key).map(|(_, v, t)| {
            *t = tick;
            v.clone()
        })
    }

    fn insert(&mut self, key: CacheKey, value: CachedPage) {
        self.tick += 1;
        if self.entries.len() >= PAGE_CACHE_SIZE
            && let Some(oldest) = (0..self.entries.len()).min_by_key(|&i| self.entries[i].2)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((key, value, self.tick));
    }
}

/// Small LRU of extracted page text keyed by page hash.
#[derive(Default)]
struct TextCache {
    entries: Vec<(u128, Arc<compat::text::Extracted>, u64)>,
    tick: u64,
    hits: u64,
    misses: u64,
}

impl TextCache {
    fn get(&mut self, hash: u128) -> Option<Arc<compat::text::Extracted>> {
        self.tick += 1;
        let tick = self.tick;
        let hit = self.entries.iter_mut().find(|(h, _, _)| *h == hash).map(|(_, v, t)| {
            *t = tick;
            v.clone()
        });
        if hit.is_some() {
            self.hits += 1;
        } else {
            self.misses += 1;
        }
        hit
    }

    fn insert(&mut self, hash: u128, value: Arc<compat::text::Extracted>) {
        self.tick += 1;
        if self.entries.len() >= PAGE_CACHE_SIZE
            && let Some(oldest) = (0..self.entries.len()).min_by_key(|&i| self.entries[i].2)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((hash, value, self.tick));
    }
}
