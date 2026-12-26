//! PDF output: page PNGs with content hashes, text layer, document info, fonts (Issue 6 §3.2).
//!
//! All rendering goes through `crates/pdf` (one PDFium owner thread). Page hashes
//! come from the page objects, so an unchanged page keeps its hash across rebuilds
//! and only changed pages re-render in the preview cache.

mod auxfile;
mod info;

use std::path::Path;

use engine_host::protocol::{FontFamily, PageText, RenderedPage, TextRun};
use engine_host::{
    CursorBox, DocumentInfo, JumpTarget, PageMeta, RenderFormat, Response, SourcePos, protocol::RenderedFormat,
};
use pdf::PdfEngine;

use crate::synctex::SyncTex;

/// Pages of the last build, rendered as PNG at the requested scale.
pub fn render_pages(pdf: Option<&Path>, pages: &[u32], format: &RenderFormat) -> Response {
    let Some(pdf) = pdf else { return Response::Rendered(Vec::<RenderedPage>::new()) };
    let scale = match format {
        RenderFormat::Png { scale } => *scale,
        RenderFormat::Svg { fallback_scale } => *fallback_scale,
    };
    let engine = PdfEngine::global();
    let hashes = engine.page_signatures(pdf).unwrap_or_default();
    let mut out = Vec::new();
    for &page in pages {
        let hash = hashes.get(page as usize).copied().unwrap_or(0);
        match engine.render_page(pdf, page, scale, pdf::Priority::Visible) {
            Ok(bytes) => out.push(RenderedPage { page, hash, format: RenderedFormat::Png, bytes }),
            Err(e) => tracing::warn!(page, error = %e, "render preview page"),
        }
    }
    Response::Rendered(out)
}

pub fn render_thumbnail(pdf: Option<&Path>, page: u32, width_px: u32) -> Response {
    let Some(pdf) = pdf else { return Response::Error { message: "no build yet".into() } };
    let engine = PdfEngine::global();
    let info = match engine.info(pdf) {
        Ok(info) => info,
        Err(e) => return Response::Error { message: e.to_string() },
    };
    let Some(size) = info.pages.get(page as usize) else {
        return Response::Error { message: format!("page {page} is out of range") };
    };
    let scale = (width_px.max(1) as f32 / size.w.max(1.0)).clamp(pdf::MIN_SCALE, pdf::MAX_SCALE);
    match engine.render_page(pdf, page, scale, pdf::Priority::Normal) {
        Ok(png) => Response::Thumbnail {
            png,
            width: (size.w * scale).round().max(1.0) as u32,
            height: (size.h * scale).round().max(1.0) as u32,
        },
        Err(e) => Response::Error { message: e.to_string() },
    }
}

pub fn page_text(pdf: Option<&Path>, page: u32) -> Response {
    let Some(pdf) = pdf else { return Response::PageText(PageText { page, ..Default::default() }) };
    let engine = PdfEngine::global();
    let hash = engine.page_signatures(pdf).ok().and_then(|h| h.get(page as usize).copied()).unwrap_or(0);
    let layer = match engine.text_layer(pdf, page) {
        Ok(layer) => layer,
        Err(e) => {
            tracing::warn!(page, error = %e, "page text");
            return Response::PageText(PageText { page, hash, runs: Vec::new() });
        }
    };
    // One run per line, words joined by a space that reaches the next word: the word
    // spans then touch, so a drag through the gap between two words selects exactly
    // (and ⌘C copies the spaces), as with Typst's runs.
    let mut runs = Vec::new();
    for (line_index, line) in layer.lines.iter().enumerate() {
        let (Some(first), Some(last)) = (line.words.first(), line.words.last()) else { continue };
        let height = (line.y1 - line.y0).max(1.0);
        let mut text = String::new();
        let mut char_x = Vec::new();
        for (i, word) in line.words.iter().enumerate() {
            if i > 0 {
                text.push(' ');
                char_x.push(line.words[i - 1].x1.max(line.words[i - 1].x0) - first.x0);
            }
            let width = (word.x1 - word.x0).max(0.0);
            let chars = word.text.chars().count();
            let step = if chars > 0 { width / chars as f32 } else { 0.0 };
            text.push_str(&word.text);
            char_x.extend((0..chars).map(|k| word.x0 - first.x0 + step * k as f32));
        }
        runs.push(TextRun {
            text,
            x_pt: first.x0 as f64,
            y_pt: line.y0 as f64,
            width_pt: (last.x1 - first.x0).max(0.0) as f64,
            height_pt: height as f64,
            baseline_pt: (line.y1 - height * 0.2) as f64,
            size_pt: height as f64,
            char_x,
            line: line_index as u32,
            source: None,
        });
    }
    Response::PageText(PageText { page, hash, runs })
}

/// Outline, labels, cited keys, word count of the last build.
pub fn document_info(pdf: Option<&Path>) -> Response {
    match pdf {
        Some(pdf) => Response::DocumentInfo(info::document_info(pdf)),
        None => Response::DocumentInfo(DocumentInfo::default()),
    }
}

/// Font families for Document Settings typography.
pub fn list_fonts(pdf: Option<&Path>, font_dirs: &[std::path::PathBuf]) -> Response {
    let compiler = pdf.and_then(compiler_of).unwrap_or(tw_core::project::LatexCompiler::Pdflatex);
    let names = match compiler {
        tw_core::project::LatexCompiler::Pdflatex => latex_packages(),
        _ => fontspec_fonts(font_dirs),
    };
    Response::Fonts(names.into_iter().map(|name| FontFamily { name, variants: 1 }).collect())
}

fn compiler_of(pdf: &Path) -> Option<tw_core::project::LatexCompiler> {
    let build = pdf.parent()?;
    let root = build.parent()?.parent()?;
    let text = std::fs::read_to_string(root.join(tw_core::project::MANIFEST_FILE)).ok()?;
    let manifest = tw_core::project::Manifest::parse(&text).ok()?;
    manifest.engine.latex.map(|spec| spec.compiler)
}

/// Fixed font-package families for pdfLaTeX (fontspec is not available there).
fn latex_packages() -> Vec<String> {
    [
        "Latin Modern Roman",
        "Latin Modern Sans",
        "Latin Modern Mono",
        "Computer Modern",
        "Times (newtx)",
        "Palatino (newpx)",
        "Bookman",
        "Charter",
        "New Century Schoolbook",
        "Libertinus Serif",
        "TeX Gyre Termes",
        "TeX Gyre Pagella",
        "TeX Gyre Heros",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

/// Font families fontspec can see: the usual system font folders plus the
/// installed `fonts-thesis` component (exposed to TeX via `OSFONTDIR`).
fn fontspec_fonts(component_dirs: &[std::path::PathBuf]) -> Vec<String> {
    let mut names = system_fonts();
    let mut shipped = Vec::new();
    for dir in component_dirs {
        scan_font_dir(dir, &mut shipped, true);
    }
    for name in shipped {
        if !names.iter().any(|n| n == &name) {
            names.push(name);
        }
    }
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.truncate(400);
    names
}

/// Font families fontspec can see: the usual macOS/Linux font folders. Names are
/// the file stems, which is what fontspec accepts for the common cases.
fn system_fonts() -> Vec<String> {
    let mut dirs = vec![
        std::path::PathBuf::from("/System/Library/Fonts"),
        std::path::PathBuf::from("/System/Library/Fonts/Supplemental"),
        std::path::PathBuf::from("/Library/Fonts"),
        std::path::PathBuf::from("/usr/share/fonts"),
        std::path::PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join("Library/Fonts"));
    }
    let mut names: Vec<String> = Vec::new();
    for dir in &dirs {
        scan_font_dir(dir, &mut names, false);
    }
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.truncate(300);
    names
}

fn scan_font_dir(dir: &Path, names: &mut Vec<String>, component: bool) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        let name =
            if component { component_family(stem) } else { stem.split('-').next().unwrap_or(stem).trim().to_string() };
        if !name.is_empty() && !names.iter().any(|n| n == &name) {
            names.push(name);
        }
    }
}

/// File stems of the shipped component → the family names fontspec answers to.
fn component_family(stem: &str) -> String {
    let base = stem.split('-').next().unwrap_or(stem).trim();
    match base {
        "LibertinusSerif" => "Libertinus Serif".into(),
        "LibertinusSans" => "Libertinus Sans".into(),
        "LibertinusMono" => "Libertinus Mono".into(),
        "LibertinusMath" => "Libertinus Math".into(),
        "NewCM10" => "New Computer Modern".into(),
        "NewCMSans10" => "New Computer Modern Sans".into(),
        "NewCMMono10" => "New Computer Modern Mono".into(),
        "NewCMMath" => "New Computer Modern Math".into(),
        "NewCMSansMath" => "New Computer Modern Sans Math".into(),
        other => other.to_string(),
    }
}

pub fn jump_from_click(pdf: Option<&Path>, page: u32, x_pt: f64, y_pt: f64) -> Response {
    let Some(pdf) = pdf else { return Response::Jump(None::<JumpTarget>) };
    let Some(project) = project_root(pdf) else { return Response::Jump(None) };
    let Some(synctex) = SyncTex::load(pdf) else { return Response::Jump(None) };
    let Some(hit) = synctex.click(page, x_pt, y_pt, &project) else {
        return Response::Jump(None::<JumpTarget>);
    };
    let offset = offset_of(&project, &hit.path, hit.line, hit.column).unwrap_or(0);
    Response::Jump(Some(JumpTarget::Source(SourcePos { path: hit.path, package: None, offset })))
}

pub fn jump_from_cursor(pdf: Option<&Path>, path: &str, offset: u32) -> Response {
    let Some(pdf) = pdf else { return Response::CursorBoxes(Vec::<CursorBox>::new()) };
    let Some(project) = project_root(pdf) else { return Response::CursorBoxes(Vec::new()) };
    let Some(synctex) = SyncTex::load(pdf) else { return Response::CursorBoxes(Vec::new()) };
    let text = source_text(&project, path).unwrap_or_default();
    let (line, column) = position_of(&text, offset as usize);
    // Like Typst: the whole paragraph (or heading) under the cursor; a line SyncTeX
    // cannot place that way falls back to its own records.
    let (first, last) = source_block(&text, line);
    let mut hits = synctex.block(path, first, last, &project);
    if hits.is_empty() {
        hits = synctex.cursor(path, line, column, &project);
    }
    let boxes = hits
        .into_iter()
        .map(|b| CursorBox {
            page: b.page,
            x_pt: b.x_pt,
            top_pt: b.top_pt,
            bottom_pt: b.bottom_pt,
            cursor_x_pt: b.cursor_x_pt,
            cursor_y_pt: b.cursor_y_pt,
        })
        .collect();
    Response::CursorBoxes(boxes)
}

/// Page count/sizes/hashes (compiled result). Falls back to a textual page count
/// when PDFium is unavailable.
pub(crate) fn page_meta(pdf: &Path) -> Vec<PageMeta> {
    let engine = PdfEngine::global();
    let info = engine.info(pdf).ok();
    let hashes = engine.page_signatures(pdf);
    let fallback_hash = || pdf::hash_file(pdf).map(|(full, _)| u128::from_str_radix(&full[..32], 16).unwrap_or(0)).ok();
    match info {
        Some(info) if info.page_count > 0 => (0..info.page_count)
            .map(|i| PageMeta {
                hash: hashes.as_ref().ok().and_then(|h| h.get(i as usize).copied()).or_else(fallback_hash).unwrap_or(0),
                width_pt: info.pages.get(i as usize).map(|p| p.w as f64).unwrap_or(595.276),
                height_pt: info.pages.get(i as usize).map(|p| p.h as f64).unwrap_or(841.89),
            })
            .collect(),
        _ => {
            let count = textual_page_count(pdf);
            let hash = fallback_hash().unwrap_or(0);
            (0..count).map(|_| PageMeta { hash, width_pt: 595.276, height_pt: 841.89 }).collect()
        }
    }
}

pub(crate) fn textual_page_count(pdf: &Path) -> u32 {
    let bytes = std::fs::read(pdf).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let count = text.matches("/Type /Page").count().saturating_sub(text.matches("/Type /Pages").count());
    count.max(1) as u32
}

/// Project root of a build PDF (`<root>/.thesis/build/<main>.pdf`), else the PDF's folder.
fn project_root(pdf: &Path) -> Option<std::path::PathBuf> {
    let build = pdf.parent()?;
    match build.parent().and_then(Path::file_name) {
        Some(name) if name == ".thesis" => build.parent()?.parent().map(Path::to_path_buf),
        _ => Some(build.to_path_buf()),
    }
}

fn source_text(root: &Path, path: &str) -> Option<String> {
    std::fs::read_to_string(root.join(".thesis").join("build").join("src").join(path))
        .or_else(|_| std::fs::read_to_string(root.join(path)))
        .ok()
}

/// Source lines (1-based, inclusive) of the block around `line`: a paragraph runs
/// between blank lines; a heading, `\begin`/`\end` line or comment stands alone, and an
/// `\item` starts a block of its own.
fn source_block(text: &str, line: u32) -> (u32, u32) {
    const HEADINGS: &[&str] =
        &["\\part", "\\chapter", "\\section", "\\subsection", "\\subsubsection", "\\paragraph", "\\subparagraph"];
    let lines: Vec<&str> = text.lines().collect();
    let Some(at) = (line as usize).checked_sub(1).filter(|i| *i < lines.len()) else { return (line, line) };
    let alone = |l: &str| {
        let t = l.trim_start();
        t.starts_with('%')
            || t.starts_with("\\begin{")
            || t.starts_with("\\end{")
            || HEADINGS.iter().any(|h| t.strip_prefix(h).is_some_and(|r| r.starts_with(['{', '*', '['])))
    };
    let stop = |l: &str| l.trim().is_empty() || alone(l);
    let item = |l: &str| l.trim_start().starts_with("\\item");
    if stop(lines[at]) {
        return (line, line);
    }
    let mut start = at;
    while start > 0 && !item(lines[start]) && !stop(lines[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end + 1 < lines.len() && !stop(lines[end + 1]) && !item(lines[end + 1]) {
        end += 1;
    }
    (start as u32 + 1, end as u32 + 1)
}

fn position_of(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let before = &text[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
    let column = before.rsplit('\n').next().map(|l| l.chars().count() as u32 + 1).unwrap_or(1);
    (line, column)
}

fn offset_of(root: &Path, path: &str, line: u32, column: u32) -> Option<u32> {
    let text = source_text(root, path)?;
    let mut offset = 0usize;
    for _ in 1..line.max(1) {
        let next = text[offset..].find('\n')?;
        offset += next + 1;
    }
    let current = text[offset..].lines().next().unwrap_or("");
    let add = column.saturating_sub(1) as usize;
    let byte = current.char_indices().nth(add).map(|(i, _)| i).unwrap_or(current.len());
    Some((offset + byte).min(text.len()) as u32)
}

#[cfg(test)]
mod tests {

    #[test]
    fn source_block_is_the_paragraph_or_the_heading_line() {
        let text = "\\section{Intro}\\label{s}\nFirst line\nsecond line\nthird.\n\nNext paragraph\n\\begin{itemize}\n\\item one\ncontinued\n\\item two\n\\end{itemize}\n% note\n";
        assert_eq!(source_block(text, 1), (1, 1), "a heading alone");
        assert_eq!(source_block(text, 3), (2, 4), "its paragraph");
        assert_eq!(source_block(text, 6), (6, 6));
        assert_eq!(source_block(text, 9), (8, 9), "an item with its continuation");
        assert_eq!(source_block(text, 10), (10, 10));
        assert_eq!(source_block(text, 5), (5, 5), "a blank line");
        assert_eq!(source_block(text, 99), (99, 99));
    }

    use super::*;

    #[test]
    fn line_and_column_round_trip() {
        let text = "one\ntwo\nthree\n";
        assert_eq!(position_of(text, 0), (1, 1));
        assert_eq!(position_of(text, 4), (2, 1));
        assert_eq!(position_of(text, 10), (3, 3));
    }

    #[test]
    fn pdf_latex_fonts_are_a_fixed_list() {
        let Response::Fonts(fonts) = list_fonts(None, &[]) else { panic!("fonts") };
        assert!(fonts.iter().any(|f| f.name == "Latin Modern Roman"));
    }

    #[test]
    fn fontspec_fonts_include_the_thesis_component() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("LibertinusSerif-Regular.otf"), b"font").unwrap();
        std::fs::write(dir.path().join("NewCM10-Bold.otf"), b"font").unwrap();
        let names = fontspec_fonts(&[dir.path().to_path_buf()]);
        assert!(names.iter().any(|n| n == "Libertinus Serif"), "{names:?}");
        assert!(names.iter().any(|n| n == "New Computer Modern"), "{names:?}");
    }
}
