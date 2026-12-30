//! Placeholder paper PDFs: valid, small, text-selectable US-letter pages that look
//! like a paper (title block, sections, justified-free body text in Times) and put
//! every highlight's text exactly where its `rects` say. The reader, thumbnails and
//! highlights always work offline.
//!
//! Geometry: points, top-left origin (the `pdf` crate convention); the PDF itself
//! uses PDF user space (bottom-left), converted on output.

pub const PAGE_W: f32 = 612.0;
pub const PAGE_H: f32 = 792.0;
const LEFT: f32 = 72.0;
const RIGHT: f32 = 540.0;
const TOP: f32 = 92.0;
const BOTTOM: f32 = 724.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Roman,
    Bold,
    Italic,
    Symbol,
}

impl Font {
    fn res(self) -> &'static str {
        match self {
            Font::Roman => "F1",
            Font::Bold => "F2",
            Font::Italic => "F3",
            Font::Symbol => "F4",
        }
    }
}

/// A piece of a paragraph; `hl` = index of the highlight it belongs to.
#[derive(Debug, Clone)]
pub struct Run {
    pub text: String,
    pub hl: Option<usize>,
}

impl Run {
    pub fn plain(t: impl Into<String>) -> Run {
        Run { text: t.into(), hl: None }
    }
    pub fn hl(t: impl Into<String>, i: usize) -> Run {
        Run { text: t.into(), hl: Some(i) }
    }
}

#[derive(Debug, Clone)]
pub enum Block {
    /// Small grey line at the very top ("Published as a conference paper at …").
    Header(String),
    Title(String),
    /// Centered small line (authors, venue).
    Centered(String),
    Heading(String),
    SubHeading(String),
    Para(Vec<Run>),
    /// Indented italic line (figure captions, equations).
    Caption(String),
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    pub blocks: Vec<Block>,
}

/// Highlight rects found while laying out: (highlight index, page, rect).
pub type HlRect = (usize, u32, [f32; 4]);

/// One glyph: font + byte in that font's encoding + advance width (1/1000 em).
fn glyph(c: char) -> (Font, u8, u16) {
    if c.is_ascii() {
        let b = c as u8;
        return (Font::Roman, b, TIMES[(b.saturating_sub(32)) as usize % TIMES.len()]);
    }
    let (font, b, w) = match c {
        '—' => (Font::Roman, 0x97, 1000),
        '–' => (Font::Roman, 0x96, 500),
        '’' => (Font::Roman, 0x92, 333),
        '‘' => (Font::Roman, 0x91, 333),
        '“' => (Font::Roman, 0x93, 444),
        '”' => (Font::Roman, 0x94, 444),
        '…' => (Font::Roman, 0x85, 1000),
        '·' => (Font::Roman, 0xB7, 250),
        '×' => (Font::Roman, 0xD7, 564),
        '§' => (Font::Roman, 0xA7, 500),
        'ü' => (Font::Roman, 0xFC, 500),
        'ö' => (Font::Roman, 0xF6, 500),
        'ä' => (Font::Roman, 0xE4, 444),
        'Ü' => (Font::Roman, 0xDC, 722),
        'é' => (Font::Roman, 0xE9, 444),
        'è' => (Font::Roman, 0xE8, 444),
        'ì' => (Font::Roman, 0xEC, 278),
        'í' => (Font::Roman, 0xED, 278),
        'ï' => (Font::Roman, 0xEF, 278),
        'á' => (Font::Roman, 0xE1, 444),
        'à' => (Font::Roman, 0xE0, 444),
        'ç' => (Font::Roman, 0xE7, 444),
        'ñ' => (Font::Roman, 0xF1, 500),
        'ó' => (Font::Roman, 0xF3, 500),
        'Á' => (Font::Roman, 0xC1, 722),
        'η' => (Font::Symbol, b'h', 603),
        'θ' => (Font::Symbol, b'q', 521),
        'Σ' => (Font::Symbol, b'S', 592),
        '∈' => (Font::Symbol, 0xCE, 713),
        '≈' => (Font::Symbol, 0xBB, 549),
        '−' => (Font::Symbol, b'-', 549),
        'ğ' => (Font::Roman, b'g', 500),
        'Ł' => (Font::Roman, b'L', 611),
        'ł' => (Font::Roman, b'l', 278),
        _ => (Font::Roman, b'?', 444),
    };
    (font, b, w)
}

/// Times-Roman advance widths for ASCII 32..=126.
const TIMES: [u16; 95] = [
    250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, // space .. /
    500, 500, 500, 500, 500, 500, 500, 500, 500, 500, // 0-9
    278, 278, 564, 564, 564, 444, 921, // : ; < = > ? @
    722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889, 722, 722, 556, 722, 667, 556, 611, 722, 722, 944,
    722, 722, 611, // A-Z
    333, 278, 333, 469, 500, 333, // [ \ ] ^ _ `
    444, 500, 444, 500, 444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389, 278, 500, 500, 722,
    500, 500, 444, // a-z
    480, 200, 480, 541, // { | } ~
];

fn width(s: &str, size: f32, bold: bool) -> f32 {
    // Bold Times is ~4% wider; good enough for headings (never highlighted).
    let k = if bold { 1.04 } else { 1.0 };
    s.chars().map(|c| glyph(c).2 as f32).sum::<f32>() * size / 1000.0 * k
}

struct Writer {
    ops: String,
    rects: Vec<HlRect>,
    page: u32,
    y: f32,
}

impl Writer {
    /// Emit `text` at (x, baseline y top-left) in `base` font, switching to Symbol for Greek.
    fn text(&mut self, x: f32, y: f32, size: f32, base: Font, text: &str) {
        let mut segs: Vec<(Font, Vec<u8>, f32)> = Vec::new();
        for c in text.chars() {
            let (f, b, w) = glyph(c);
            let f = if f == Font::Symbol { Font::Symbol } else { base };
            let adv = w as f32 * size / 1000.0 * if base == Font::Bold { 1.04 } else { 1.0 };
            match segs.last_mut() {
                Some((lf, bytes, wsum)) if *lf == f => {
                    bytes.push(b);
                    *wsum += adv;
                }
                _ => segs.push((f, vec![b], adv)),
            }
        }
        let mut cx = x;
        for (f, bytes, w) in segs {
            let mut lit = String::with_capacity(bytes.len() + 2);
            for b in bytes {
                match b {
                    b'(' | b')' | b'\\' => {
                        lit.push('\\');
                        lit.push(b as char);
                    }
                    0x20..=0x7E => lit.push(b as char),
                    _ => lit.push_str(&format!("\\{b:03o}")),
                }
            }
            self.ops.push_str(&format!(
                "BT /{} {size} Tf 1 0 0 1 {cx:.2} {:.2} Tm ({lit}) Tj ET\n",
                f.res(),
                PAGE_H - y
            ));
            cx += w;
        }
    }

    fn gray(&mut self, on: bool) {
        self.ops.push_str(if on { "0.45 g\n" } else { "0 g\n" });
    }

    fn para(&mut self, runs: &[Run], size: f32, lead: f32) {
        // Words tagged with their run's highlight index.
        let mut words: Vec<(String, Option<usize>)> = Vec::new();
        for r in runs {
            for w in r.text.split_whitespace() {
                words.push((w.to_string(), r.hl));
            }
        }
        let space = width(" ", size, false);
        let mut i = 0;
        while i < words.len() {
            if self.y > BOTTOM {
                break;
            }
            let mut line: Vec<usize> = Vec::new();
            let mut w = 0.0;
            while i < words.len() {
                let ww = width(&words[i].0, size, false);
                let add = if line.is_empty() { ww } else { space + ww };
                if !line.is_empty() && w + add > RIGHT - LEFT {
                    break;
                }
                w += add;
                line.push(i);
                i += 1;
            }
            let text: Vec<&str> = line.iter().map(|&j| words[j].0.as_str()).collect();
            self.text(LEFT, self.y, size, Font::Roman, &text.join(" "));
            // Rects per highlight on this line.
            let mut x = LEFT;
            let mut cur: Option<(usize, f32, f32)> = None;
            for (n, &j) in line.iter().enumerate() {
                let ww = width(&words[j].0, size, false);
                if n > 0 {
                    x += space;
                }
                match (words[j].1, cur.as_mut()) {
                    (Some(h), Some((ch, _, x1))) if *ch == h => *x1 = x + ww,
                    (Some(h), _) => {
                        if let Some((ch, x0, x1)) = cur.take() {
                            self.push_rect(ch, x0, x1, size);
                        }
                        cur = Some((h, x, x + ww));
                    }
                    (None, _) => {
                        if let Some((ch, x0, x1)) = cur.take() {
                            self.push_rect(ch, x0, x1, size);
                        }
                    }
                }
                x += ww;
            }
            if let Some((ch, x0, x1)) = cur.take() {
                self.push_rect(ch, x0, x1, size);
            }
            self.y += lead;
        }
    }

    fn push_rect(&mut self, h: usize, x0: f32, x1: f32, size: f32) {
        let r = |v: f32| (v * 10.0).round() / 10.0;
        self.rects.push((h, self.page, [r(x0), r(self.y - size * 0.82), r(x1), r(self.y + size * 0.24)]));
    }
}

/// Lay out `pages`; returns the content streams and the highlight rects.
pub fn layout(pages: &[Page]) -> (Vec<String>, Vec<HlRect>) {
    layout_with_footer(pages, None)
}

/// Like [`layout`], with centered footer numbers beginning at `first_footer`.
pub fn layout_with_footer_start(pages: &[Page], first_footer: u32) -> (Vec<String>, Vec<HlRect>) {
    layout_with_footer(pages, Some(first_footer))
}

fn layout_with_footer(pages: &[Page], first_footer: Option<u32>) -> (Vec<String>, Vec<HlRect>) {
    let mut streams = Vec::with_capacity(pages.len());
    let mut rects = Vec::new();
    for (pi, page) in pages.iter().enumerate() {
        let mut w = Writer { ops: String::new(), rects: Vec::new(), page: pi as u32, y: TOP };
        for b in &page.blocks {
            match b {
                Block::Header(t) => {
                    w.gray(true);
                    w.text(LEFT, 52.0, 8.5, Font::Italic, t);
                    w.gray(false);
                }
                Block::Title(t) => {
                    // Wrap the title on ~2 centered lines.
                    let size = 17.0;
                    let mut lines: Vec<String> = vec![String::new()];
                    for word in t.split_whitespace() {
                        let cand = if lines.last().unwrap().is_empty() {
                            word.to_string()
                        } else {
                            format!("{} {word}", lines.last().unwrap())
                        };
                        if width(&cand, size, true) > RIGHT - LEFT - 20.0 && !lines.last().unwrap().is_empty() {
                            lines.push(word.to_string());
                        } else {
                            *lines.last_mut().unwrap() = cand;
                        }
                    }
                    w.y += 14.0;
                    for l in lines {
                        let x = (PAGE_W - width(&l, size, true)) / 2.0;
                        w.text(x, w.y, size, Font::Bold, &l);
                        w.y += 22.0;
                    }
                    w.y += 4.0;
                }
                Block::Centered(t) => {
                    let size = 10.0;
                    let x = ((PAGE_W - width(t, size, false)) / 2.0).max(LEFT);
                    w.text(x, w.y, size, Font::Roman, t);
                    w.y += 14.0;
                }
                Block::Heading(t) => {
                    w.y += 8.0;
                    w.text(LEFT, w.y, 12.0, Font::Bold, t);
                    w.y += 18.0;
                }
                Block::SubHeading(t) => {
                    w.y += 2.0;
                    w.text(LEFT, w.y, 10.0, Font::Bold, t);
                    w.y += 14.0;
                }
                Block::Para(runs) => {
                    w.para(runs, 10.0, 12.5);
                    w.y += 6.0;
                }
                Block::Caption(t) => {
                    w.y += 2.0;
                    w.text(LEFT + 18.0, w.y, 9.0, Font::Italic, t);
                    w.y += 16.0;
                }
            }
        }
        if let Some(first) = first_footer {
            w.gray(true);
            let num = (first + pi as u32).to_string();
            w.text((PAGE_W - width(&num, 9.0, false)) / 2.0, 756.0, 9.0, Font::Roman, &num);
        }
        streams.push(w.ops);
        rects.extend(w.rects);
    }
    (streams, rects)
}

/// A complete PDF from laid-out content streams. `title` goes into the Info dict.
pub fn build(streams: &[String], title: &str, author: &str) -> Vec<u8> {
    build_with_labels(streams, title, author, None)
}

/// Like [`build`], with decimal PDF page labels starting at `first_page`
/// (`/PageLabels` 1, 2, 3… replaced by 6791, 6792, …).
pub fn build_with_page_labels(streams: &[String], title: &str, author: &str, first_page: u32) -> Vec<u8> {
    build_with_labels(streams, title, author, Some(first_page))
}

fn build_with_labels(streams: &[String], title: &str, author: &str, first_page: Option<u32>) -> Vec<u8> {
    let n = streams.len();
    // Objects: 1 catalog, 2 pages, 3 info, 4..=7 fonts, then (page, content) pairs,
    // then the optional /PageLabels dictionary.
    let labels_obj = 8 + 2 * n;
    let mut objects: Vec<String> = Vec::with_capacity(7 + 2 * n + usize::from(first_page.is_some()));
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 8 + 2 * i)).collect();
    let labels_ref = first_page.map(|_| format!(" /PageLabels {labels_obj} 0 R")).unwrap_or_default();
    objects.push(format!("<< /Type /Catalog /Pages 2 0 R{labels_ref} >>"));
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")));
    objects.push(format!(
        "<< /Title {} /Author {} /Producer (Paper Writer demo) >>",
        pdf_text(title),
        pdf_text(author)
    ));
    for base in ["Times-Roman", "Times-Bold", "Times-Italic"] {
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"));
    }
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Symbol >>".into());
    for (i, s) in streams.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Contents {} 0 R /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R >> >> >>",
            9 + 2 * i
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{s}endstream", s.len()));
    }
    if let Some(start) = first_page {
        objects.push(format!("<< /Nums [0 << /S /D /St {start} >>] >>"));
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(body.bytes());
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(
        format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1)
            .bytes(),
    );
    out
}

/// PDF text string (ASCII only; other chars dropped to keep the Info dict simple).
fn pdf_text(s: &str) -> String {
    let mut out = String::from("(");
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            _ => {}
        }
    }
    out.push(')');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects_follow_the_highlighted_words() {
        let page = Page {
            blocks: vec![Block::Para(vec![
                Run::plain("Some words before the highlight start"),
                Run::hl(
                    "and these words are highlighted across what is likely more than one line of text in the body",
                    0,
                ),
                Run::plain("then plain again."),
            ])],
        };
        let (streams, rects) = layout(&[page]);
        assert!(streams[0].contains("(Some words before"));
        assert!(rects.len() >= 2, "{rects:?}");
        let [x0, y0, x1, y1] = rects[0].2;
        assert!(x0 > LEFT && x1 <= RIGHT + 0.1 && y0 < y1 && y0 > TOP - 12.0);
        let pdf = build(&streams, "T", "A");
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    }
}
