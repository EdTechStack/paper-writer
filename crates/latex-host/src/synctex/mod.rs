//! `.synctex.gz` parser: preview click → source, cursor → boxes.
//!
//! Own implementation (no GPL code). The format is line oriented:
//!
//! ```text
//! Input:1:/project/main.tex
//! Magnification:1000
//! Unit:1
//! Content:
//! {1
//! [1,12:4736286,45984660:27131904,41248374,0
//! (1,12:8275230,19862070:23592960,647495,0
//! h1,18:8799518,8865054:983040,0,0
//! ...
//! ```
//!
//! Records are `kind<tag>,<line>[,<column>]:<h>,<v>[:<width>,<height>,<depth>]`.
//! `h`/`v` are scaled points (sp) from the top-left of the paper; dividing by
//! 65781.76 (65536 · 72.27 / 72) gives PDF points. Boxes: a vbox's `v` is its
//! top edge, an hbox's `v` is its baseline.

use std::io::Read;
use std::path::{Component, Path, PathBuf};

const SP_PER_POINT: f64 = 65781.76;

/// One box of the last compile (0-based page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    VBox,
    HBox,
    VoidVBox,
    VoidHBox,
    Kern,
    Glue,
    Math,
}

impl Kind {
    fn is_box(self) -> bool {
        matches!(self, Self::VBox | Self::HBox | Self::VoidVBox | Self::VoidHBox)
    }
    fn from_char(c: char) -> Option<Self> {
        Some(match c {
            '[' => Self::VBox,
            '(' => Self::HBox,
            'v' => Self::VoidVBox,
            'h' => Self::VoidHBox,
            'k' => Self::Kern,
            'g' => Self::Glue,
            'x' | '$' => Self::Math,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
struct Node {
    page: u32,
    kind: Kind,
    tag: u32,
    line: u32,
    column: u32,
    /// Left edge, PDF points from the left.
    x: f64,
    /// v coordinate in PDF points from the top (baseline for hboxes, top for vboxes).
    v: f64,
    width: f64,
    height: f64,
    depth: f64,
    /// Index of the enclosing box in [`SyncTex::nodes`].
    parent: Option<usize>,
    /// A box whose content comes from other source lines (another file, or two
    /// other lines): page scaffolding built by the output routine, a float, a
    /// minipage. Only meaningful for boxes.
    container: bool,
    /// A box with content of which none carries its own source line: lines of a
    /// paragraph that a later line (`\section`, the next file) ended.
    borrowed: bool,
}

impl Node {
    /// Display rect `(left, top, right, bottom)` in PDF points.
    fn rect(&self) -> (f64, f64, f64, f64) {
        let left = self.x;
        let right = self.x + self.width.max(0.0);
        let (top, bottom) = match self.kind {
            Kind::VBox | Kind::VoidVBox => (self.v, self.v + self.height + self.depth),
            Kind::HBox | Kind::VoidHBox => (self.v - self.height, self.v + self.depth),
            _ => (self.v - 1.0, self.v + 1.0),
        };
        // Void boxes often carry height = depth = 0; keep them clickable.
        if bottom - top < 0.5 { (left, self.v - 1.0, right, self.v + 1.0) } else { (left, top, right, bottom) }
    }
}

/// A source location returned by a preview click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// Project-relative path (shadow-tree paths are mapped back).
    pub path: String,
    /// 1-based line.
    pub line: u32,
    /// 1-based column when SyncTeX recorded one, else 0.
    pub column: u32,
}

/// The block under the editor cursor, on one page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxHit {
    pub page: u32,
    pub x_pt: f64,
    pub top_pt: f64,
    pub bottom_pt: f64,
    pub cursor_x_pt: f64,
    pub cursor_y_pt: f64,
}

/// Parsed SyncTeX data of one build.
#[derive(Debug, Clone, Default)]
pub struct SyncTex {
    inputs: Vec<String>,
    nodes: Vec<Node>,
    /// sp → point conversion including `Unit` and `Magnification`.
    scale: f64,
    offset_x: f64,
    offset_y: f64,
}

impl SyncTex {
    /// Load `<pdf stem>.synctex.gz` (or `.synctex`) next to `pdf`. The last good
    /// copy served during a build (`main.good.pdf`) maps to `main`'s file: SyncTeX
    /// replaces it only when a pass completes.
    pub fn load(pdf: &Path) -> Option<Self> {
        let base = match pdf.file_stem().and_then(|s| s.to_str()).and_then(|s| s.strip_suffix(".good")) {
            Some(stem) => pdf.with_file_name(format!("{stem}.pdf")),
            None => pdf.to_path_buf(),
        };
        let gz = base.with_extension("synctex.gz");
        let raw = base.with_extension("synctex");
        let (bytes, compressed) =
            if let Ok(bytes) = std::fs::read(&gz) { (bytes, true) } else { (std::fs::read(&raw).ok()?, false) };
        let text = if compressed || bytes.starts_with(&[0x1f, 0x8b]) {
            let mut out = String::new();
            flate2::read::GzDecoder::new(bytes.as_slice()).read_to_string(&mut out).ok()?;
            out
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        Some(Self::parse(&text))
    }

    /// Parse the uncompressed SyncTeX text. Broken records are skipped; never panics.
    pub fn parse(text: &str) -> Self {
        let mut out = Self { scale: 1.0 / SP_PER_POINT, ..Default::default() };
        let mut unit = 1.0_f64;
        let mut magnification = 1000.0_f64;
        let mut in_content = false;
        let mut page: Option<u32> = None;
        // Open `[`/`(` boxes of the current page (`None` = a broken record).
        let mut open: Vec<Option<usize>> = Vec::new();

        for raw in text.lines() {
            let line = raw.trim_end_matches('\r');
            // `Input:` records may appear after `Content:` too (a file is declared
            // when it is first read during the page shipout).
            if let Some(v) = line.strip_prefix("Input:")
                && let Some((tag, path)) = v.split_once(':')
            {
                if let Ok(tag) = tag.parse::<usize>() {
                    if out.inputs.len() < tag {
                        out.inputs.resize(tag, String::new());
                    }
                    out.inputs[tag - 1] = path.to_string();
                }
                continue;
            }
            if !in_content {
                if line == "Content:" {
                    in_content = true;
                } else if let Some(v) = line.strip_prefix("Unit:") {
                    unit = v.trim().parse().unwrap_or(1.0);
                } else if let Some(v) = line.strip_prefix("Magnification:") {
                    magnification = v.trim().parse().unwrap_or(1000.0);
                } else if let Some(v) = line.strip_prefix("X Offset:") {
                    out.offset_x = v.trim().parse().unwrap_or(0.0);
                } else if let Some(v) = line.strip_prefix("Y Offset:") {
                    out.offset_y = v.trim().parse().unwrap_or(0.0);
                }
                continue;
            }
            if let Some(n) = line.strip_prefix('{') {
                page = n.trim().parse::<u32>().ok().map(|n| n.saturating_sub(1));
                open.clear();
                continue;
            }
            if line.starts_with('}') {
                page = None;
                open.clear();
                continue;
            }
            let Some(page) = page else { continue };
            if line.starts_with(']') || line.starts_with(')') {
                open.pop();
                continue;
            }
            let Some(kind) = line.chars().next().and_then(Kind::from_char) else { continue };
            let parent = open.iter().rev().find_map(|i| *i);
            let node = parse_node(kind, &line[1..], page, parent);
            if matches!(kind, Kind::VBox | Kind::HBox) {
                open.push(node.as_ref().map(|_| out.nodes.len()));
            }
            if let Some(node) = node {
                out.nodes.push(node);
            }
        }
        out.mark_containers();

        // `Unit` and `Magnification` were unknown while nodes were parsed: store raw
        // sp values and scale them afterwards in one pass.
        out.scale = (unit * magnification / 1000.0).max(f64::MIN_POSITIVE) / SP_PER_POINT;
        for node in &mut out.nodes {
            node.x = (node.x + out.offset_x) * out.scale;
            node.v = (node.v + out.offset_y) * out.scale;
            node.width *= out.scale;
            node.height *= out.scale;
            node.depth *= out.scale;
        }
        out
    }

    /// Flag boxes that hold other source lines ([`Node::container`]) or none of
    /// their own ([`Node::borrowed`]).
    fn mark_containers(&mut self) {
        let n = self.nodes.len();
        // Per box: the first other line of the same file found below it.
        let mut first: Vec<Option<(u32, u32)>> = vec![None; n];
        let mut owned = vec![false; n];
        let mut filled = vec![false; n];
        for j in 0..n {
            let (src, is_box) = ((self.nodes[j].tag, self.nodes[j].line), self.nodes[j].kind.is_box());
            let mut up = self.nodes[j].parent;
            while let Some(a) = up {
                filled[a] = true;
                let anc = (self.nodes[a].tag, self.nodes[a].line);
                if anc == src {
                    owned[a] = true;
                } else if anc.0 != src.0 {
                    self.nodes[a].container = true;
                } else if is_box {
                    match first[a] {
                        None => first[a] = Some(src),
                        Some(f) if f != src => self.nodes[a].container = true,
                        Some(_) => {}
                    }
                }
                up = self.nodes[a].parent;
            }
        }
        for (i, node) in self.nodes.iter_mut().enumerate() {
            node.borrowed = filled[i] && !owned[i];
        }
    }

    /// Whether box `i` does not show its own source line: it is borrowed, or it sits
    /// in a container of that line (the page shipped while TeX read the line tags
    /// its whole output routine with it).
    fn not_own_line(&self, i: usize) -> bool {
        self.nodes[i].borrowed || self.in_own_container(i)
    }

    /// Whether `i` sits in (or is) a container box tagged with its own source line:
    /// page scaffolding of a shipout on that line (header, body, footer).
    fn in_own_container(&self, i: usize) -> bool {
        let src = (self.nodes[i].tag, self.nodes[i].line);
        let mut at = Some(i);
        while let Some(a) = at {
            let n = &self.nodes[a];
            if n.container && (n.tag, n.line) == src {
                return true;
            }
            at = n.parent;
        }
        false
    }

    /// Preview point → source location. `root` maps absolute/shadow inputs back to
    /// project-relative paths.
    pub fn click(&self, page: u32, x_pt: f64, y_pt: f64, root: &Path) -> Option<Hit> {
        let mut best: Option<(f64, &Node)> = None;
        for node in self.nodes.iter().filter(|n| n.page == page && n.kind.is_box()) {
            let (left, top, right, bottom) = node.rect();
            let inside = x_pt >= left - 1.0 && x_pt <= right + 1.0 && y_pt >= top - 1.0 && y_pt <= bottom + 1.0;
            if !inside {
                continue;
            }
            let area = (right - left).max(1e-6) * (bottom - top).max(1e-6);
            if best.is_none_or(|(a, _)| area < a) {
                best = Some((area, node));
            }
        }
        // A click in a margin or gutter: nearest box on the page, within one line.
        let nearest = |limit: f64| {
            let mut best: Option<(f64, &Node)> = None;
            for node in self.nodes.iter().filter(|n| n.page == page && n.kind.is_box()) {
                let (left, top, right, bottom) = node.rect();
                let dx = (left - x_pt).max(0.0).max(x_pt - right);
                let dy = (top - y_pt).max(0.0).max(y_pt - bottom);
                let dist = dx + dy;
                if dist <= limit && best.is_none_or(|(d, _)| dist < d) {
                    best = Some((dist, node));
                }
            }
            best.map(|(_, n)| n)
        };
        let node = best.map(|(_, n)| n).or_else(|| nearest(20.0))?;
        if node.line == 0 {
            return None;
        }
        let path = self.input_path(node.tag, root)?;
        Some(Hit { path, line: node.line, column: node.column })
    }

    /// Editor cursor → boxes in the preview. `path` is project-relative.
    pub fn cursor(&self, path: &str, line: u32, column: u32, root: &Path) -> Vec<BoxHit> {
        let Some(want) = normalize_relative(Path::new(path)) else {
            return Vec::new();
        };
        let Some(tag) = self.inputs.iter().position(|raw| input_relative(raw, root).as_deref() == Some(want.as_str()))
        else {
            return Vec::new();
        };
        let tag = tag as u32 + 1;
        for delta in [0_i64, -1, 1] {
            let Some(line) = line.checked_add_signed(delta as i32) else { continue };
            let hits = self.cursor_at(tag, line, column);
            if !hits.is_empty() {
                return hits;
            }
        }
        Vec::new()
    }

    /// Like [`Self::cursor`] but only the exact source line. Label page lookups use
    /// this: the line before a `\newpage` belongs to the previous page.
    pub fn cursor_exact(&self, path: &str, line: u32, column: u32, root: &Path) -> Vec<BoxHit> {
        let Some(want) = normalize_relative(Path::new(path)) else {
            return Vec::new();
        };
        let Some(tag) = self.inputs.iter().position(|raw| input_relative(raw, root).as_deref() == Some(want.as_str()))
        else {
            return Vec::new();
        };
        self.cursor_at(tag as u32 + 1, line, column)
    }

    fn cursor_at(&self, tag: u32, line: u32, column: u32) -> Vec<BoxHit> {
        let matches = |n: &Node, boxes: bool| {
            n.tag == tag
                && n.line == line
                && (column == 0 || n.column == 0 || n.column == column)
                && (n.kind.is_box() == boxes)
        };
        let pick = |boxes: bool, own: bool| -> Vec<&Node> {
            (0..self.nodes.len())
                .filter(|&i| matches(&self.nodes[i], boxes) && (own || !self.not_own_line(i)))
                .map(|i| &self.nodes[i])
                .collect()
        };
        // `\label` / `\zsavepos` often produce only a kern/glue node; a line box is
        // preferred, but the marker still tells us the page. Page scaffolding of a
        // shipout on this line and paragraph lines it merely ended are dropped unless
        // nothing else is left.
        let nodes = [(true, false), (false, false), (true, true), (false, true)]
            .into_iter()
            .map(|(boxes, own)| pick(boxes, own))
            .find(|n| !n.is_empty())
            .unwrap_or_default();
        // One box per page: the widest line box of the matching source line.
        let mut out: Vec<BoxHit> = Vec::new();
        let mut widths: Vec<f64> = Vec::new();
        for node in nodes {
            let (left, top, right, bottom) = node.rect();
            let width = right - left;
            if let Some(i) = out.iter().position(|b| b.page == node.page) {
                if width > widths[i] {
                    widths[i] = width;
                    out[i].x_pt = left;
                    out[i].cursor_x_pt = node.x;
                    out[i].cursor_y_pt = node.v;
                }
                out[i].top_pt = out[i].top_pt.min(top);
                out[i].bottom_pt = out[i].bottom_pt.max(bottom);
            } else {
                out.push(BoxHit {
                    page: node.page,
                    x_pt: left,
                    top_pt: top,
                    bottom_pt: bottom,
                    cursor_x_pt: node.x,
                    cursor_y_pt: node.v,
                });
                widths.push(width);
            }
        }
        out
    }

    /// The printed lines of the source lines `first..=last` (a paragraph, a heading),
    /// one box per page spanning them: what the editor's sync bar marks, as Typst
    /// marks the block under the cursor. A paragraph's line boxes carry the line that
    /// ended it, so lines are found through their content (glyph-level records carry
    /// their real line). Empty when nothing of those lines was printed.
    pub fn block(&self, path: &str, first: u32, last: u32, root: &Path) -> Vec<BoxHit> {
        let Some(want) = normalize_relative(Path::new(path)) else { return Vec::new() };
        let Some(tag) = self.inputs.iter().position(|raw| input_relative(raw, root).as_deref() == Some(want.as_str()))
        else {
            return Vec::new();
        };
        let tag = tag as u32 + 1;
        let mut lines: Vec<usize> = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            if node.tag != tag || node.line < first || node.line > last {
                continue;
            }
            // The printed line holding this record: its nearest enclosing hbox.
            let mut at = if node.kind == Kind::HBox { Some(i) } else { node.parent };
            while let Some(a) = at {
                if self.nodes[a].kind == Kind::HBox {
                    break;
                }
                at = self.nodes[a].parent;
            }
            let Some(a) = at else { continue };
            // Page header/footer of a shipout inside the block (the page number carries the
            // shipout line). A paragraph's own lines carry the line that ended it, which may
            // be that of the shipout too when the next file ended it: those stay.
            let line_box = &self.nodes[a];
            let shipout_part =
                line_box.tag == tag && (first..=last).contains(&line_box.line) && self.in_own_container(a);
            if !lines.contains(&a) && !shipout_part {
                lines.push(a);
            }
        }
        let mut out: Vec<BoxHit> = Vec::new();
        for i in lines {
            let node = &self.nodes[i];
            let (left, top, _, bottom) = node.rect();
            match out.iter_mut().find(|b| b.page == node.page) {
                Some(b) => {
                    b.x_pt = b.x_pt.min(left);
                    b.top_pt = b.top_pt.min(top);
                    b.bottom_pt = b.bottom_pt.max(bottom);
                }
                None => out.push(BoxHit {
                    page: node.page,
                    x_pt: left,
                    top_pt: top,
                    bottom_pt: bottom,
                    cursor_x_pt: node.x,
                    cursor_y_pt: node.v,
                }),
            }
        }
        out.sort_by_key(|b| b.page);
        out
    }

    /// First page showing content of `path` (project-relative), page scaffolding
    /// and borrowed paragraph lines left out.
    pub fn first_page_of(&self, path: &str, root: &Path) -> Option<u32> {
        let want = normalize_relative(Path::new(path))?;
        let tag =
            self.inputs.iter().position(|raw| input_relative(raw, root).as_deref() == Some(want.as_str()))? as u32 + 1;
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].tag == tag && self.nodes[i].kind.is_box() && !self.not_own_line(i))
            .map(|i| self.nodes[i].page)
            .min()
    }

    fn input_path(&self, tag: u32, root: &Path) -> Option<String> {
        let raw = self.inputs.get(tag.checked_sub(1)? as usize)?;
        input_relative(raw, root)
    }
}

fn parse_node(kind: Kind, rest: &str, page: u32, parent: Option<usize>) -> Option<Node> {
    let (src, dims) = match rest.split_once(':') {
        Some((src, dims)) => (src, Some(dims)),
        None => (rest, None),
    };
    let mut src = src.split(',');
    let tag = src.next()?.trim().parse().ok()?;
    let line = src.next()?.trim().parse().ok()?;
    let column = src.next().and_then(|c| c.trim().parse().ok()).unwrap_or(0);
    let dims = dims?;
    let (pos, size) = match dims.split_once(':') {
        Some((pos, size)) => (pos, Some(size)),
        None => (dims, None),
    };
    let mut pos = pos.split(',');
    let h = pos.next()?.trim().parse().ok()?;
    let v = pos.next()?.trim().parse().ok()?;
    let (width, height, depth) = match size {
        Some(size) => {
            let mut size = size.split(',');
            let w = size.next().and_then(|n| n.trim().parse().ok()).unwrap_or(0.0);
            let h = size.next().and_then(|n| n.trim().parse().ok()).unwrap_or(0.0);
            let d = size.next().and_then(|n| n.trim().parse().ok()).unwrap_or(0.0);
            (w, h, d)
        }
        None => (0.0, 0.0, 0.0),
    };
    Some(Node {
        page,
        kind,
        tag,
        line,
        column,
        x: h,
        v,
        width,
        height,
        depth,
        parent,
        container: false,
        borrowed: false,
    })
}

/// `root`-relative path of an `Input:` entry. Relative entries are already
/// project-relative; absolute ones below `<root>/.thesis/build/src` (the shadow
/// tree) or `<root>` are mapped back.
fn input_relative(raw: &str, root: &Path) -> Option<String> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return normalize_relative(path);
    }
    let shadow = root.join(".thesis").join("build").join("src");
    if let Some(rel) = strip_prefix_normalized(path, &shadow) {
        return Some(rel);
    }
    strip_prefix_normalized(path, root)
}

fn strip_prefix_normalized(path: &Path, prefix: &Path) -> Option<String> {
    let path = normalize_path(path)?;
    let prefix = normalize_path(prefix)?;
    let rel = path.strip_prefix(prefix).ok()?;
    normalize_relative(rel)
}

fn normalize_path(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(std::path::MAIN_SEPARATOR.to_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(part) => out.push(part),
        }
    }
    Some(out)
}

fn normalize_relative(path: &Path) -> Option<String> {
    let p = normalize_path(path)?;
    let rel = p.strip_prefix(std::path::MAIN_SEPARATOR.to_string()).unwrap_or(&p);
    (!rel.as_os_str().is_empty()).then(|| rel.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_project_and_shadow_inputs_back() {
        let drive = if cfg!(windows) { "C:" } else { "" };
        let project = format!("{drive}/project");
        let root = Path::new(&project);
        assert_eq!(input_relative("chapters/02.tex", root).as_deref(), Some("chapters/02.tex"));
        assert_eq!(input_relative(&format!("{project}/main.tex"), root).as_deref(), Some("main.tex"));
        assert_eq!(
            input_relative(&format!("{project}/.thesis/build/src/chapters/02.tex"), root).as_deref(),
            Some("chapters/02.tex")
        );
        assert_eq!(input_relative(&format!("{drive}/usr/local/texlive/article.cls"), root), None);
    }

    #[test]
    fn parses_a_minimal_record_set() {
        let text = "SyncTeX Version:1\nInput:1:main.tex\nUnit:1\nMagnification:1000\nX Offset:0\nY Offset:0\nContent:\n{1\n[1,1:0,0:100,10,0\n(1,2:10,20:50,5,2\nh1,2:10,20:10,0,0\n]\n}1\n";
        let s = SyncTex::parse(text);
        assert_eq!(s.nodes.len(), 3);
        // 65781.76 sp = 1 pt: 100 sp ≈ 0.00152 pt, not 100 pt.
        assert!((s.nodes[0].width - 100.0 / SP_PER_POINT).abs() < 1e-9);
        // Click inside the hbox (which is nested in the vbox): the deepest box wins.
        let hit = s.click(0, 10.0 / SP_PER_POINT, 20.0 / SP_PER_POINT, Path::new("/project")).unwrap();
        assert_eq!(hit.path, "main.tex");
        assert_eq!(hit.line, 2);
    }

    #[test]
    fn committed_fixture_has_body_nodes_and_cursor_boxes() {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seminar/build/main.pdf");
        let synctex = SyncTex::load(&pdf).expect("fixture synctex");
        let tag = synctex
            .inputs
            .iter()
            .position(|p| p == "chapters/body.tex")
            .unwrap_or_else(|| panic!("body input: {:?}", synctex.inputs)) as u32
            + 1;
        assert!(synctex.nodes.iter().any(|n| n.tag == tag && n.line == 1), "no body line 1 nodes");
        let boxes = synctex.cursor("chapters/body.tex", 1, 0, Path::new("/project"));
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        assert_eq!(boxes[0].page, 1);
    }

    #[test]
    fn page_scaffolding_of_a_shipout_line_is_not_its_box() {
        // Page 1 was shipped while TeX read conclusion.tex line 1: its output routine
        // (page box, header, body wrapper, footer) carries that tag. The heading itself
        // sits on page 2.
        let text = "Input:1:comparison.tex\nInput:2:conclusion.tex\nContent:\n\
            {1\n[2,1:0,0:100,200,0\n(2,1:0,10:100,5,0\n)\n[2,1:0,20:100,150,0\n\
            (1,40:0,50:100,10,0\n)\n(1,41:0,70:100,10,0\n)\n]\n(2,1:0,190:100,5,0\nx2,1:50,190\n)\n]\n}1\n\
            {2\n[2,30:0,0:100,200,0\n[2,30:0,20:100,150,0\n(2,1:0,40:100,12,0\n)\n(2,3:0,60:100,10,0\n)\n\
            (2,4:0,72:100,10,0\n)\n]\n]\n}2\n";
        let s = SyncTex::parse(text);
        let boxes = s.cursor("conclusion.tex", 1, 0, Path::new("/project"));
        assert_eq!(boxes.iter().map(|b| b.page).collect::<Vec<_>>(), vec![1], "{boxes:?}");
        // A paragraph of comparison.tex ended by conclusion.tex line 9: its lines carry
        // line 9 but hold only line 50 content.
        let text = "Input:1:comparison.tex\nInput:2:conclusion.tex\nContent:\n{1\n\
            (2,9:0,40:100,10,0\nx1,50:10,40\n)\n(2,9:0,60:100,12,0\nx2,9:10,60\n)\n}1\n";
        let p = SyncTex::parse(text);
        let b = p.cursor("conclusion.tex", 9, 0, Path::new("/project"));
        assert_eq!(b.iter().map(|b| b.cursor_y_pt).collect::<Vec<_>>(), vec![60.0 / SP_PER_POINT], "{b:?}");
        // Page 2's own scaffolding (line 30) is still found when nothing else is.
        assert_eq!(s.cursor_exact("conclusion.tex", 30, 0, Path::new("/project")).len(), 1);
    }

    #[test]
    fn a_block_is_its_printed_lines_also_when_the_next_file_ended_it() {
        // Page 1 shipped while TeX read conclusion.tex:1, which also ended the last
        // paragraph of comparison.tex (lines 48–50): its line boxes carry conclusion:1,
        // its glyphs their real lines. The footer's page number carries conclusion:1 too.
        let text = "Input:1:comparison.tex\nInput:2:conclusion.tex\nContent:\n\
            {1\n[2,1:0,0:100,200,0\n[2,1:0,20:100,150,0\n(2,1:0,100:100,10,0\nx1,48:10,100\n)\n(2,1:0,120:100,10,0\nx1,50:10,120\n)\n]\n\
            (2,1:0,190:100,5,0\nx2,1:50,190\n)\n]\n}1\n\
            {2\n[2,30:0,0:100,200,0\n(2,1:0,40:100,12,0\nx2,1:5,40\n)\n(2,9:0,60:100,10,0\nx2,3:5,60\n)\n]\n}2\n";
        let s = SyncTex::parse(text);
        let drive = if cfg!(windows) { "C:" } else { "" };
        let project = format!("{drive}/project");
        let root = Path::new(&project);
        let para = s.block("comparison.tex", 48, 50, root);
        assert_eq!(para.len(), 1, "{para:?}");
        // (sub-point test boxes get the ±1 pt minimum height)
        let pt = |sp: f64| sp / SP_PER_POINT;
        assert_eq!(para[0].page, 0);
        assert!((para[0].top_pt - (pt(100.0) - 1.0)).abs() < 1e-6, "{para:?}");
        assert!((para[0].bottom_pt - (pt(120.0) + 1.0)).abs() < 1e-6, "both lines, not the footer: {para:?}");
        // The heading: page 2 only, not page 1's footer.
        let heading = s.block("conclusion.tex", 1, 1, root);
        assert_eq!(heading.iter().map(|b| b.page).collect::<Vec<_>>(), vec![1], "{heading:?}");
    }

    #[test]
    fn the_last_good_pdf_reads_the_synctex_of_its_build() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.synctex"), "Input:1:main.tex\nContent:\n{1\n(1,3:0,10:100,5,0\n)\n}1\n")
            .unwrap();
        let s = SyncTex::load(&dir.path().join("main.good.pdf")).expect("main.synctex");
        assert_eq!(s.cursor("main.tex", 3, 0, Path::new("/project")).len(), 1);
    }

    #[test]
    fn broken_input_is_ignored() {
        let s = SyncTex::parse("Content:\n{1\n[not,a,record\n(1,2:oops\nh\n}1\n");
        assert!(s.nodes.is_empty());
        assert!(s.click(0, 0.0, 0.0, Path::new("/project")).is_none());
    }
}
