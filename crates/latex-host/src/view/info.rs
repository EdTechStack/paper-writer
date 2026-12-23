//! `DocumentInfo` of a LaTeX build: outline, labels, citations, word count and
//! the zref markers our templates write (Issue 6 §3.2).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use engine_host::protocol::{DocumentInfo, HeadingInfo, LabelInfo, MarkerBox, MarkerKind, SourcePos};

use super::auxfile::{self, Aux, ZLabel};
use crate::synctex::SyncTex;

/// TeX scaled points per PDF point (65536 · 72.27 / 72).
const SP: f64 = 65781.76;

struct Project {
    root: PathBuf,
    shadow: PathBuf,
    build: PathBuf,
    main: String,
}

impl Project {
    fn of(pdf: &Path) -> Option<Self> {
        let build = pdf.parent()?.to_path_buf();
        let (root, shadow) = match build.parent().and_then(Path::file_name) {
            Some(name) if name == ".thesis" => {
                let root = build.parent()?.parent()?.to_path_buf();
                let shadow = build.join("src");
                (root, shadow)
            }
            _ => (build.clone(), build.join("src")),
        };
        let stem = pdf.file_stem()?.to_string_lossy();
        // `main.good.pdf` is the last good copy of `main.pdf`.
        let mut main = stem.strip_suffix(".good").unwrap_or(&stem).to_string();
        main.push_str(".tex");
        Some(Self { root, shadow, build, main })
    }

    fn text(&self, relative: &str) -> Option<String> {
        std::fs::read_to_string(self.shadow.join(relative))
            .or_else(|_| std::fs::read_to_string(self.root.join(relative)))
            .ok()
    }

    fn manifest_main(&self) -> Option<String> {
        let text = std::fs::read_to_string(self.root.join(tw_core::project::MANIFEST_FILE)).ok()?;
        let manifest = tw_core::project::Manifest::parse(&text).ok()?;
        Some(manifest.engine.main)
    }
}

/// Build the document info of `pdf`. Every field is best effort: no SyncTeX or
/// `.aux` still gives the page count and word count from the PDF.
pub fn document_info(pdf: &Path) -> DocumentInfo {
    let info = pdf::PdfEngine::global().info(pdf).ok();
    let page_count = info.as_ref().map(|i| i.page_count).unwrap_or(0);
    let page_sizes: Vec<(f64, f64)> =
        info.as_ref().map(|i| i.pages.iter().map(|p| (p.w as f64, p.h as f64)).collect()).unwrap_or_default();
    let Some(project) = Project::of(pdf) else {
        return DocumentInfo { page_count, ..Default::default() };
    };
    let main = project.manifest_main().unwrap_or_else(|| project.main.clone());
    let aux_text = std::fs::read_to_string(project.build.join(replace_ext(&main, "aux"))).unwrap_or_default();
    let aux = auxfile::parse(&aux_text);
    let synctex = SyncTex::load(pdf);
    let files = source_files(&project, &main);
    let zref: HashMap<&str, &ZLabel> = aux.zref.iter().map(|z| (z.name.as_str(), z)).collect();

    let headings = headings(&project, &files, &aux, synctex.as_ref(), page_sizes.len() as u32);
    let labels = labels(&project, &files, &aux, synctex.as_ref());
    let cited_keys = cited_keys(&project, &files, &aux);
    let front_page = zref_page("tw-front-matter-end", &zref, &project, &files, synctex.as_ref());
    let mut back_page = zref_page("tw-back-matter-start", &zref, &project, &files, synctex.as_ref());
    let mut markers = markers(&aux, page_count, &page_sizes, &project, &files, synctex.as_ref());
    // A document not built on our templates has no part labels: find its written
    // parts in the main file instead.
    if !markers.iter().any(|m| m.kind == MarkerKind::Part)
        && front_page.is_none()
        && back_page.is_none()
        && let Some(synctex) = synctex.as_ref()
    {
        let (parts, back) = written_parts(&project, &main, synctex, page_count, &page_sizes);
        markers.extend(parts);
        back_page = back;
    }
    let body_words = body_words(pdf, front_page, back_page, page_count, &project, &files);

    DocumentInfo {
        page_count,
        headings,
        labels,
        cited_keys,
        front_matter_pages: front_page.unwrap_or(0),
        body_words,
        markers,
        back_matter_page: back_page,
        ..Default::default()
    }
}

fn replace_ext(path: &str, ext: &str) -> String {
    Path::new(path).with_extension(ext).to_string_lossy().into_owned()
}

/// Main file first, then every (recursively) included file, without duplicates.
fn source_files(project: &Project, main: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut queue = vec![main.to_string()];
    while let Some(path) = queue.pop() {
        let path = if Path::new(&path).extension().is_some() { path } else { format!("{path}.tex") };
        if out.contains(&path) {
            continue;
        }
        let Some(text) = project.text(&path) else { continue };
        out.push(path.clone());
        for include in latex_tools::includes(&text) {
            let mut inc = include.path;
            if Path::new(&inc).extension().is_none() {
                inc.push_str(".tex");
            }
            queue.push(inc);
        }
    }
    out
}

fn headings(
    project: &Project,
    files: &[String],
    aux: &Aux,
    synctex: Option<&SyncTex>,
    page_count: u32,
) -> Vec<HeadingInfo> {
    let aux_pages: HashMap<&str, u32> = aux.labels.iter().map(|(name, page)| (name.as_str(), *page)).collect();
    let mut all: Vec<SrcHeading> = Vec::new();
    if let Some((path, text)) = files.first().and_then(|p| project.text(p).map(|t| (p, t))) {
        let mut visited = HashSet::new();
        collect_headings(project, path, &text, &mut all, &mut visited, 0);
    }
    let base = all.iter().filter(|h| h.heading.level > 0).map(|h| h.heading.level).min().unwrap_or(1);
    let mut counters: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    for SrcHeading { path, text, heading } in all {
        let level = if heading.level == 0 { 1 } else { heading.level - base + 1 } as u32;
        let number = if heading.starred {
            None
        } else {
            let index = level.saturating_sub(1) as usize;
            if counters.len() <= index {
                counters.resize(index + 1, 0);
            }
            counters[index] += 1;
            counters.truncate(index + 1);
            Some(counters.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
        };
        let line = line_of(&text, heading.range.start);
        let page = heading
            .label
            .as_deref()
            .and_then(|label| aux_pages.get(label).map(|p| p.saturating_sub(1)))
            .or_else(|| page_of_line(synctex, &path, line, &project.root))
            .filter(|p| *p < page_count)
            .unwrap_or(0);
        out.push(HeadingInfo {
            level,
            text: latex_tools::plain_text(&heading.text),
            number,
            page,
            span: Some(SourcePos { path, package: None, offset: heading.range.start as u32 }),
        });
    }
    out
}

struct SrcHeading {
    path: String,
    text: String,
    heading: latex_tools::Heading,
}

/// Headings in reading order: a file's headings, with an included file's headings
/// spliced in at the `\include`/`\input` command.
fn collect_headings(
    project: &Project,
    path: &str,
    text: &str,
    out: &mut Vec<SrcHeading>,
    visited: &mut HashSet<String>,
    depth: usize,
) {
    if depth > 16 || !visited.insert(path.to_string()) {
        return;
    }
    let mut includes = latex_tools::includes(text);
    includes.sort_by_key(|i| i.range.start);
    let mut cursor = 0usize;
    for include in includes {
        let start = include.range.start.min(text.len());
        let end = include.range.end.min(text.len()).max(start);
        push_segment(path, text, cursor, start, out);
        let mut child = include.path;
        if Path::new(&child).extension().is_none() {
            child.push_str(".tex");
        }
        if let Some(child_text) = project.text(&child) {
            collect_headings(project, &child, &child_text, out, visited, depth + 1);
        }
        cursor = end;
    }
    push_segment(path, text, cursor, text.len(), out);
    visited.remove(path);
}

fn push_segment(path: &str, text: &str, from: usize, to: usize, out: &mut Vec<SrcHeading>) {
    if from >= to || !text.is_char_boundary(from) || !text.is_char_boundary(to) {
        return;
    }
    let segment = &text[from..to];
    for mut heading in latex_tools::headings(segment) {
        heading.range = from + heading.range.start..from + heading.range.end;
        out.push(SrcHeading { path: path.to_string(), text: text.to_string(), heading });
    }
}

fn labels(project: &Project, files: &[String], aux: &Aux, synctex: Option<&SyncTex>) -> Vec<LabelInfo> {
    let aux_pages: HashMap<&str, u32> = aux.labels.iter().map(|(name, page)| (name.as_str(), *page)).collect();
    let mut out = Vec::new();
    for path in files {
        let Some(text) = project.text(path) else { continue };
        let heading_labels: HashSet<String> =
            latex_tools::headings(&text).into_iter().filter_map(|h| h.label).collect();
        for label in latex_tools::labels(&text) {
            if label.name.starts_with("tw-") {
                continue;
            }
            let line = line_of(&text, label.range.start);
            let page = aux_pages
                .get(label.name.as_str())
                .map(|p| p.saturating_sub(1))
                .or_else(|| page_of_line(synctex, path, line, &project.root));
            let kind = label_kind(&text, label.range.start, &heading_labels, &label.name);
            out.push(LabelInfo { name: label.name, kind: kind.to_string(), page });
        }
    }
    out
}

fn label_kind(text: &str, start: usize, heading_labels: &HashSet<String>, name: &str) -> &'static str {
    if heading_labels.contains(name) {
        return "heading";
    }
    let before = &text[..start.min(text.len())];
    let Some(at) = before.rfind("\\begin{") else { return "label" };
    let env: String = before[at + "\\begin{".len()..].chars().take_while(|c| *c != '}').collect();
    match env.as_str() {
        "figure" | "figure*" => "figure",
        "table" | "table*" | "longtable" => "table",
        "equation" | "equation*" | "align" | "align*" | "gather" | "gather*" => "equation",
        _ => "label",
    }
}

fn cited_keys(project: &Project, files: &[String], aux: &Aux) -> Vec<String> {
    if !aux.cited.is_empty() {
        return aux.cited.clone();
    }
    if let Some(bcf) = project
        .build
        .read_dir()
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "bcf"))
        .and_then(|p| std::fs::read_to_string(p).ok())
    {
        let keys = auxfile::bcf_cite_keys(&bcf);
        if !keys.is_empty() {
            return keys;
        }
    }
    let mut out = Vec::new();
    for path in files {
        if let Some(text) = project.text(path) {
            for cite in latex_tools::scan_citations(&text) {
                if !out.contains(&cite.key) {
                    out.push(cite.key);
                }
            }
        }
    }
    out
}

fn zref_page(
    name: &str,
    zref: &HashMap<&str, &ZLabel>,
    project: &Project,
    files: &[String],
    synctex: Option<&SyncTex>,
) -> Option<u32> {
    let label = zref.get(name)?;
    if let Some(page) = label.page {
        return Some(page.saturating_sub(1));
    }
    page_of_label(project, files, name, synctex)
}

fn markers(
    aux: &Aux,
    page_count: u32,
    page_sizes: &[(f64, f64)],
    project: &Project,
    files: &[String],
    synctex: Option<&SyncTex>,
) -> Vec<MarkerBox> {
    let mut out = Vec::new();
    for label in &aux.zref {
        let (kind, key) = if let Some(key) = label.name.strip_prefix("tw-field:") {
            (MarkerKind::Field, key)
        } else if let Some(key) = label.name.strip_prefix("tw-part:") {
            (MarkerKind::Part, key)
        } else {
            continue;
        };
        let page =
            label.page.map(|p| p.saturating_sub(1)).or_else(|| page_of_label(project, files, &label.name, synctex));
        let Some(page) = page.filter(|p| *p < page_count) else { continue };
        let (width, height) = page_sizes.get(page as usize).copied().unwrap_or((595.276, 841.89));
        let (x, y, w, h) = match kind {
            MarkerKind::Part => (0.0, 0.0, width, height),
            _ => (
                label.x_sp.map(|v| v / SP).unwrap_or(0.0),
                label.y_sp.map(|v| (height - v / SP).max(0.0)).unwrap_or(0.0),
                0.0,
                0.0,
            ),
        };
        out.push(MarkerBox { kind, key: key.to_string(), page, x_pt: x, y_pt: y, width_pt: w, height_pt: h });
    }
    out
}

/// Part markers (one per enabled part, on its first page) and the first page of
/// the parts after the main text, for a main file without our labels.
fn written_parts(
    project: &Project,
    main: &str,
    synctex: &SyncTex,
    page_count: u32,
    page_sizes: &[(f64, f64)],
) -> (Vec<MarkerBox>, Option<u32>) {
    use latex_tools::parts::{PartKind, detect, main_text_start};
    let Some(text) = project.text(main) else { return (Vec::new(), None) };
    let Some(main_start) = main_text_start(&text) else { return (Vec::new(), None) };
    let root = &project.root;
    let mut out = Vec::new();
    let mut back: Option<u32> = None;
    for part in detect(&text).into_iter().filter(|p| p.enabled) {
        // `\appendix` prints nothing: its first included file shows where it starts.
        let page = if part.kind == PartKind::Appendix {
            latex_tools::includes(&text[part.range.clone()]).first().and_then(|inc| {
                let mut path = inc.path.clone();
                if Path::new(&path).extension().is_none() {
                    path.push_str(".tex");
                }
                synctex.first_page_of(&path, root)
            })
        } else {
            // Typeset lists carry the line that ends their last paragraph: the next one.
            let lines = line_of(&text, part.range.start)..=line_of(&text, part.range.end.saturating_sub(1)) + 1;
            lines.into_iter().find_map(|line| synctex.cursor_exact(main, line, 0, root).first().map(|b| b.page))
        };
        let Some(page) = page.filter(|p| *p < page_count) else { continue };
        if part.range.start > main_start {
            back = Some(back.map_or(page, |b| b.min(page)));
        }
        let (width, height) = page_sizes.get(page as usize).copied().unwrap_or((595.276, 841.89));
        out.push(MarkerBox {
            kind: MarkerKind::Part,
            key: part.kind.key().to_string(),
            page,
            x_pt: 0.0,
            y_pt: 0.0,
            width_pt: width,
            height_pt: height,
        });
    }
    (out, back)
}

fn body_words(
    pdf: &Path,
    front: Option<u32>,
    back: Option<u32>,
    page_count: u32,
    project: &Project,
    files: &[String],
) -> u32 {
    let start = front.unwrap_or(0).min(page_count);
    let end = back.unwrap_or(page_count).clamp(start, page_count);
    if let Ok(texts) = pdf::PdfEngine::global().full_text(pdf)
        && !texts.is_empty()
    {
        return texts[start as usize..end as usize].iter().map(|t| t.split_whitespace().count() as u32).sum();
    }
    files.iter().filter_map(|f| project.text(f)).map(|text| latex_tools::count_words(&text)).sum()
}

fn page_of_label(project: &Project, files: &[String], name: &str, synctex: Option<&SyncTex>) -> Option<u32> {
    for path in files {
        let Some(text) = project.text(path) else { continue };
        if let Some(at) = text.find(name) {
            let line = line_of(&text, at);
            if let Some(synctex) = synctex {
                if let Some(page) = synctex.cursor_exact(path, line, 0, &project.root).first() {
                    return Some(page.page);
                }
                // A `\zsavepos` right after `\newpage` (our templates put the part and
                // matter markers there) has no box of its own: take the next line with
                // layout, e.g. the first heading of the new page.
                for delta in 2..40 {
                    if let Some(page) = synctex.cursor(path, line + delta, 0, &project.root).first() {
                        return Some(page.page);
                    }
                }
            }
        }
    }
    None
}

fn page_of_line(synctex: Option<&SyncTex>, path: &str, line: u32, root: &Path) -> Option<u32> {
    synctex?.cursor(path, line, 0, root).first().map(|b| b.page)
}

fn line_of(text: &str, offset: usize) -> u32 {
    text.as_bytes()[..offset.min(text.len())].iter().filter(|b| **b == b'\n').count() as u32 + 1
}
