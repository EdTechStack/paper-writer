//! PDF engine for papers (Issue 3 §5.1; owner: slice `pdf`): one PDFium instance on a
//! dedicated owner thread (PDFium is not thread-safe), page tiles and thumbnails as PNG,
//! the text layer for selection/highlights, metadata extraction for import, full text
//! for search.
//!
//! Contract (Issue 3 lead): the types and function signatures below are what the
//! `import`, `library`, `search` slices and `crates/app` (schemes, reader commands) call.
//! When PDFium cannot be loaded every call returns `AppError` "PDF engine not available"
//! (never panics).
//!
//! Coordinates: PDF user space in **points**, origin **top-left** of the (rotated,
//! cropped) page as displayed, y grows downwards (the text layer and highlight rects
//! use the same space, so the UI only scales by `zoom`). Pages are **0-based**.
//!
//! PDFs are untrusted: all PDFium work runs on the owner thread, every call has a
//! timeout, panics inside a job are caught and turned into errors.

pub mod cache;
pub mod detect;
mod engine;
pub mod layout;
pub mod model;
mod render;
pub mod text;
pub mod xmp;

pub use cache::{DiskCache, MemoryLru, TileKey};
pub use detect::{detect_arxiv, detect_doi};
pub use model::*;
pub use text::{join_lines, normalize_text};

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tw_core::{AppError, AppResult};

use crate::engine::Engine;
use crate::layout::PageText;

/// Tile edge in device pixels (`twpdf://<sha>/<page>/<scale>/<tx>_<ty>.png`).
pub const TILE_SIZE: u32 = 512;
/// Scale of the instant low-res page image (`twpdf://<sha>/<page>/low.png`).
pub const LOW_RES_SCALE: f32 = 0.25;
/// Width of `twthumb://paper/<sha>` first-page thumbnails (px).
pub const THUMB_WIDTH: u32 = 240;
/// Accepted render scales (zoom × devicePixelRatio).
pub const MIN_SCALE: f32 = 0.05;
pub const MAX_SCALE: f32 = 16.0;
/// Pages scanned by [`PdfEngine::info`] for `has_text` and the heading heuristic.
const INFO_SCAN_PAGES: u32 = 80;

const T_RENDER: Duration = Duration::from_secs(20);
const T_DOC: Duration = Duration::from_secs(90);

/// Handle to the PDFium owner thread. Cheap to clone; all methods block the caller
/// (call them from `spawn_blocking`) and are prioritized by [`Priority`].
#[derive(Clone)]
pub struct PdfEngine {
    inner: Arc<Engine>,
}

/// Request priority on the owner thread (visible tiles first; off-screen work can be cancelled).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Background,
    Normal,
    Visible,
}

static ENGINE: OnceLock<PdfEngine> = OnceLock::new();

const LIB_NAME: &str = if cfg!(target_os = "macos") {
    "libpdfium.dylib"
} else if cfg!(windows) {
    "pdfium.dll"
} else {
    "libpdfium.so"
};

/// Where PDFium is loaded from: `TW_PDFIUM_LIB`, the app bundle's
/// `Contents/Frameworks`, the Linux package's own folder, next to the executable, else
/// (dev) `vendor/pdfium/lib` of the source tree or the current directory.
pub fn find_library() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TW_PDFIUM_LIB") {
        return Some(PathBuf::from(p));
    }
    let mut candidates: Vec<PathBuf> = tw_core::paths::package_dir().map(|d| d.join(LIB_NAME)).into_iter().collect();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("../Frameworks").join(LIB_NAME));
        candidates.push(dir.join(LIB_NAME));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium/lib").join(LIB_NAME));
    if let Ok(cwd) = std::env::current_dir() {
        for dir in cwd.ancestors().take(4) {
            candidates.push(dir.join("vendor/pdfium/lib").join(LIB_NAME));
        }
    }
    candidates.into_iter().find(|p| p.is_file()).map(|p| dunce::canonicalize(&p).unwrap_or(p))
}

impl PdfEngine {
    /// The process-wide engine. PDFium is loaded lazily on the first call (see [`find_library`]).
    pub fn global() -> &'static PdfEngine {
        ENGINE.get_or_init(|| PdfEngine { inner: Engine::new(find_library()) })
    }

    /// Where PDFium was (or would be) loaded from; `None` = not found.
    pub fn library_path(&self) -> Option<&Path> {
        self.inner.lib()
    }

    /// Copy the 0-based `pages` (in the given order) of `pdf` into a new PDF at `out`.
    /// Used by LaTeX export page ranges; `pages` is never empty.
    pub fn extract_pages(&self, pdf: &Path, out: &Path, pages: &[u32]) -> AppResult<()> {
        let path = pdf.to_path_buf();
        let out = out.to_path_buf();
        let pages = pages.to_vec();
        let first = pages.first().copied().unwrap_or(0);
        self.inner.call(Priority::Normal, Some((pdf, first)), T_DOC, move |w| w.extract_pages(&path, &out, &pages))
    }

    /// Page count, page sizes, info dict/XMP, DOI/arXiv/title candidate, outline.
    pub fn info(&self, pdf: &Path) -> AppResult<PdfInfo> {
        let path = pdf.to_path_buf();
        let xmp = read_xmp(pdf);
        let mut info = self.inner.call(Priority::Normal, Some((pdf, 0)), T_DOC, move |w| {
            let doc = w.doc(&path)?;
            let n = doc.pages().len() as u32;
            let pages: Vec<PageSize> = doc
                .pages()
                .page_sizes()
                .map_err(|e| AppError::invalid("This file is not a readable PDF").with_detail(format!("{e:?}")))?
                .into_iter()
                .map(|r| PageSize { w: r.width().value, h: r.height().value })
                .collect();
            let meta = |t| {
                doc.metadata().get(t).map(|m| text::collapse_ws(&normalize_text(m.value()))).filter(|s| !s.is_empty())
            };
            use pdfium_render::prelude::PdfDocumentMetadataTagType as Tag;
            let page_labels =
                meaningful_page_labels(doc.pages().iter().map(|p| p.label().map(str::to_string)).collect());
            let meta_title = meta(Tag::Title);
            let meta_author = meta(Tag::Author);
            let meta_subject = meta(Tag::Subject).unwrap_or_default();
            let meta_keywords = meta(Tag::Keywords).unwrap_or_default();
            let outline = render::outline(doc);

            let scan = n.min(INFO_SCAN_PAGES);
            let mut texts: Vec<Arc<PageText>> = Vec::with_capacity(scan as usize);
            for i in 0..scan {
                // One unreadable page must not make the whole paper unopenable (owner review 4b #3):
                // skip it here; the reader shows that page as an error and retries on its own.
                match w.page_text(&path, i) {
                    Ok(t) => texts.push(t),
                    Err(e) => tracing::warn!(page = i, error = %e, "skipping page text"),
                }
            }
            let first_pages_text = texts
                .iter()
                .take(2)
                .map(|t| {
                    let mut s = t.plain_text();
                    if !t.side_text.is_empty() {
                        s = format!("{}\n{s}", t.side_text);
                    }
                    s
                })
                .collect::<Vec<_>>()
                .join("\n");
            let has_text = texts.iter().any(|t| t.has_text());
            let refs: Vec<&PageText> = texts.iter().map(|t| t.as_ref()).collect();
            let outline = if outline.is_empty() { layout::heading_sections(&refs) } else { outline };
            let title_candidate = texts.first().and_then(|t| layout::title_candidate(t));
            let probe = format!("{meta_subject}\n{meta_keywords}\n{first_pages_text}");
            Ok(PdfInfo {
                page_count: n,
                pages,
                meta_title,
                meta_author,
                doi: detect_doi(&probe),
                arxiv: detect_arxiv(&probe),
                title_candidate,
                first_pages_text,
                has_text,
                outline,
                page_labels,
            })
        })?;
        // Info dict first, XMP fills the gaps; text DOIs lose to declared ones.
        if info.meta_title.is_none() {
            info.meta_title = xmp.title.filter(|t| !looks_like_filename(t));
        }
        if info.meta_title.as_deref().is_some_and(looks_like_filename) {
            info.meta_title = None;
        }
        if info.meta_author.is_none() && !xmp.authors.is_empty() {
            info.meta_author = Some(xmp.authors.join(", "));
        }
        if let Some(doi) = xmp.doi {
            info.doi = Some(doi);
        }
        Ok(info)
    }

    /// One `TILE_SIZE`² PNG tile of `page` rendered at `scale` (= zoom × devicePixelRatio).
    /// Edge tiles are smaller. Cached by the caller (`crates/app` LRU + disk cache).
    pub fn render_tile(&self, pdf: &Path, page: u32, scale: f32, tile: (u32, u32), p: Priority) -> AppResult<Vec<u8>> {
        check_scale(scale)?;
        let path = pdf.to_path_buf();
        self.inner.call(p, Some((pdf, page)), T_RENDER, move |w| {
            let doc = w.doc(&path)?;
            let pg = render::load_page(doc, page)?;
            let (pw, ph) = render::scaled_size(&pg, scale)?;
            let t = TILE_SIZE as i64;
            let (ox, oy) = (tile.0 as i64 * t, tile.1 as i64 * t);
            if ox >= pw as i64 || oy >= ph as i64 {
                return Err(AppError::not_found("Tile out of range"));
            }
            let bw = (pw as i64 - ox).min(t) as i32;
            let bh = (ph as i64 - oy).min(t) as i32;
            render::render_png(&pg, pw, ph, ox as i32, oy as i32, bw, bh)
        })
    }

    /// Whole page as PNG at `scale` (low-res preview, `LOW_RES_SCALE`).
    pub fn render_page(&self, pdf: &Path, page: u32, scale: f32, p: Priority) -> AppResult<Vec<u8>> {
        check_scale(scale)?;
        let path = pdf.to_path_buf();
        self.inner.call(p, Some((pdf, page)), T_RENDER, move |w| {
            let doc = w.doc(&path)?;
            let pg = render::load_page(doc, page)?;
            let (pw, ph) = render::scaled_size(&pg, scale)?;
            render::render_png(&pg, pw, ph, 0, 0, pw, ph)
        })
    }

    /// Visual content hash of every page (same order as the pages). Used by the
    /// LaTeX preview to keep unchanged pages cached across rebuilds (Issue 6 §3.2).
    pub fn page_signatures(&self, pdf: &Path) -> AppResult<Vec<u128>> {
        let path = pdf.to_path_buf();
        self.inner.call(Priority::Normal, Some((pdf, 0)), T_DOC, move |w| {
            let doc = w.doc(&path)?;
            let n = doc.pages().len();
            let mut out = Vec::with_capacity(n as usize);
            for i in 0..n {
                out.push(render::page_signature(&render::load_page(doc, i as u32)?));
            }
            Ok(out)
        })
    }

    /// First-page thumbnail PNG, `THUMB_WIDTH` wide.
    pub fn thumbnail(&self, pdf: &Path) -> AppResult<Vec<u8>> {
        let path = pdf.to_path_buf();
        self.inner.call(Priority::Normal, Some((pdf, 0)), T_RENDER, move |w| {
            let doc = w.doc(&path)?;
            let pg = render::load_page(doc, 0)?;
            let (pw0, _) = render::page_size(&pg);
            let scale = THUMB_WIDTH as f32 / pw0.max(1.0);
            let (pw, ph) = render::scaled_size(&pg, scale)?;
            let ph = ph.min(THUMB_WIDTH as i32 * 4);
            render::render_png(&pg, pw, ph, 0, 0, pw, ph)
        })
    }

    /// Words grouped into lines, in reading order (ligatures normalized: ﬁ → fi).
    /// Scanned pages (no text) return an empty `lines`.
    pub fn text_layer(&self, pdf: &Path, page: u32) -> AppResult<TextLayer> {
        let path = pdf.to_path_buf();
        self.inner
            .call(Priority::Normal, Some((pdf, page)), T_RENDER, move |w| Ok(w.page_text(&path, page)?.to_layer()))
    }

    /// Styled text lines of one page (italic flag per run), for generated examples
    /// and other places that must mirror the printed font styles.
    pub fn styled_lines(&self, pdf: &Path, page: u32) -> AppResult<Vec<Vec<crate::layout::StyleRun>>> {
        let path = pdf.to_path_buf();
        self.inner
            .call(Priority::Normal, Some((pdf, page)), T_RENDER, move |w| Ok(w.page_text(&path, page)?.styled_lines()))
    }

    /// Plain text of every page (hyphenated line breaks joined), for `fts_papers.fulltext`.
    pub fn full_text(&self, pdf: &Path) -> AppResult<Vec<String>> {
        let path = pdf.to_path_buf();
        self.inner.call(Priority::Background, Some((pdf, 0)), T_DOC, move |w| {
            let n = w.doc(&path)?.pages().len() as u32;
            // Best effort per page: one broken page must not empty the search index for the whole paper.
            Ok((0..n)
                .map(|i| match w.page_text(&path, i) {
                    Ok(t) => t.plain_text(),
                    Err(e) => {
                        tracing::warn!(page = i, error = %e, "skipping page in full text");
                        String::new()
                    }
                })
                .collect())
        })
    }

    /// ⌘F in the reader: case-insensitive matches with their rects (at most 1,000).
    pub fn find(&self, pdf: &Path, query: &str) -> AppResult<Vec<FindHit>> {
        let path = pdf.to_path_buf();
        let query = query.to_string();
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        self.inner.call(Priority::Normal, Some((pdf, 0)), T_DOC, move |w| {
            let n = w.doc(&path)?.pages().len() as u32;
            let mut hits = Vec::new();
            for i in 0..n {
                // A page whose text cannot be read has no matches; the other pages still do.
                match w.page_text(&path, i) {
                    Ok(t) => t.find(&query, 1000, &mut hits),
                    Err(e) => tracing::warn!(page = i, error = %e, "skipping page in find"),
                }
                if hits.len() >= 1000 {
                    break;
                }
            }
            Ok(hits)
        })
    }

    /// Crop of a page region as PNG (area highlights: figures/equations).
    pub fn render_region(&self, pdf: &Path, page: u32, rect: Rect, scale: f32) -> AppResult<Vec<u8>> {
        check_scale(scale)?;
        let path = pdf.to_path_buf();
        self.inner.call(Priority::Normal, Some((pdf, page)), T_RENDER, move |w| {
            let doc = w.doc(&path)?;
            let pg = render::load_page(doc, page)?;
            let (pw, ph) = render::scaled_size(&pg, scale)?;
            let (wpt, hpt) = render::page_size(&pg);
            let (x, y, bw, bh) = render::region_px(&rect, wpt, hpt, scale);
            if bw <= 0 || bh <= 0 {
                return Err(AppError::invalid("Empty region"));
            }
            render::render_png(&pg, pw, ph, x, y, bw, bh)
        })
    }

    /// Is this a loadable PDF (magic bytes + PDFium load)? Used before storing downloads.
    /// Returns the page count.
    pub fn validate(&self, pdf: &Path) -> AppResult<u32> {
        let mut head = [0u8; 1024];
        let n = std::fs::File::open(pdf)?.read(&mut head)?;
        if !head[..n].windows(5).any(|w| w == b"%PDF-") {
            return Err(AppError::invalid("This file is not a PDF"));
        }
        let path = pdf.to_path_buf();
        self.inner.call(Priority::Normal, None, T_DOC, move |w| {
            let n = w.doc(&path)?.pages().len() as u32;
            if n == 0 { Err(AppError::invalid("This PDF has no pages")) } else { Ok(n) }
        })
    }

    /// Drop queued, not yet started non-visible work for `pdf` (reader closed, import
    /// cancelled). Returns how many jobs were dropped; their callers get `Cancelled`.
    pub fn cancel(&self, pdf: &Path) -> usize {
        self.inner.cancel(pdf)
    }
}

/// Page labels worth showing: one non-empty label per page, and not just the default
/// 1, 2, 3… sequence (a PDF without `/PageLabels`).
fn meaningful_page_labels(raw: Vec<Option<String>>) -> Option<Vec<String>> {
    if raw.is_empty() || raw.iter().any(|l| l.as_deref().is_none_or(|s| s.trim().is_empty())) {
        return None;
    }
    let labels: Vec<String> = raw.into_iter().map(Option::unwrap).collect();
    let default = labels.iter().enumerate().all(|(i, l)| *l == (i + 1).to_string());
    (!default).then_some(labels)
}

fn check_scale(scale: f32) -> AppResult<()> {
    if scale.is_finite() && (MIN_SCALE..=MAX_SCALE).contains(&scale) {
        Ok(())
    } else {
        Err(AppError::invalid("Bad scale").with_detail(scale.to_string()))
    }
}

/// "Microsoft Word - paper.docx", "main.dvi", "untitled": not a real title.
fn looks_like_filename(t: &str) -> bool {
    let l = t.to_lowercase();
    l.starts_with("microsoft word")
        || l == "untitled"
        || [".dvi", ".pdf", ".doc", ".docx", ".tex", ".ps"].iter().any(|e| l.ends_with(e))
        || t.chars().filter(|c| c.is_alphabetic()).count() < 4
}

fn read_xmp(pdf: &Path) -> xmp::Xmp {
    // XMP packets are small; papers rarely exceed tens of MB. Cap the read anyway.
    const CAP: u64 = 64 * 1024 * 1024;
    let Ok(f) = std::fs::File::open(pdf) else { return xmp::Xmp::default() };
    let mut bytes = Vec::new();
    if f.take(CAP).read_to_end(&mut bytes).is_err() {
        return xmp::Xmp::default();
    }
    xmp::parse(&bytes)
}

/// `sha256` of in-memory bytes → (full hex, `sha16`), same shape as [`hash_file`].
pub fn hash_bytes(bytes: &[u8]) -> (String, String) {
    let full = hex::encode(Sha256::digest(bytes));
    let short = full[..16].to_string();
    (full, short)
}

/// `sha256` of a file → (full hex, `sha16` = first 16 hex chars used for `library/pdf/<sha16>.pdf`).
pub fn hash_file(path: &Path) -> AppResult<(String, String)> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    let full = hex::encode(h.finalize());
    let short = full[..16].to_string();
    Ok((full, short))
}

/// Is `s` a valid `sha16` (16 lowercase hex chars)? Guards file paths built from URLs.
pub fn is_sha16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.pdf");
        std::fs::write(&p, b"abc").unwrap();
        let (full, short) = hash_file(&p).unwrap();
        assert_eq!(full, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(short, "ba7816bf8f01cfea");
        assert!(is_sha16(&short));
        assert!(!is_sha16("../../etc/passwd"));
        assert!(hash_file(&dir.path().join("missing.pdf")).is_err());
    }

    #[test]
    fn filename_titles_are_ignored() {
        assert!(looks_like_filename("Microsoft Word - draft3.docx"));
        assert!(looks_like_filename("main.dvi"));
        assert!(!looks_like_filename("External Interfaces Learned from Self-Labelled Text"));
    }

    #[test]
    fn default_or_missing_page_labels_are_none() {
        assert_eq!(meaningful_page_labels(vec![]), None);
        assert_eq!(meaningful_page_labels(vec![Some("1".into()), Some("2".into())]), None);
        assert_eq!(meaningful_page_labels(vec![Some("1".into()), None]), None);
        assert_eq!(meaningful_page_labels(vec![Some("".into()), Some("2".into())]), None);
        assert_eq!(
            meaningful_page_labels(vec![Some("i".into()), Some("ii".into())]),
            Some(vec!["i".into(), "ii".into()])
        );
        assert_eq!(
            meaningful_page_labels(vec![Some("Cover".into()), Some("2".into())]),
            Some(vec!["Cover".into(), "2".into()])
        );
    }

    #[test]
    fn scales_are_bounded() {
        assert!(check_scale(1.0).is_ok());
        assert!(check_scale(0.0).is_err());
        assert!(check_scale(f32::NAN).is_err());
        assert!(check_scale(100.0).is_err());
    }
}
