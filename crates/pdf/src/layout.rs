//! Pure text layout: PDFium characters (already in display space: points, top-left
//! origin) → words and lines → the text layer, plain page text, find hits, the title
//! candidate and heading heuristics. No PDFium here, so everything is unit-testable.

use std::sync::LazyLock;

use regex::Regex;

use crate::model::{FindHit, PdfSection, Rect, TextLayer, TextLine, TextWord};
use crate::text::{collapse_ws, join_lines, normalize_char};

/// One character from PDFium, in display space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub c: char,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// Scaled font size (pt).
    pub size: f32,
    /// Runs left-to-right on the displayed page (rotated margin stamps such as arXiv's are not).
    pub upright: bool,
    /// Bold-ish font (weight ≥ 600 or a "Bold"/"Black"/"Heavy"/"Semibold" font name).
    pub bold: bool,
    /// Italic font (PDFium italic flag or an "Italic"/"Oblique"/"Slanted" font name).
    pub italic: bool,
    /// Inserted by PDFium (spaces it guessed), not in the content stream.
    pub generated: bool,
}

/// A run of text with one italic flag, for generated examples and styled copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleRun {
    pub text: String,
    pub italic: bool,
}

/// A word: normalized text plus the horizontal extent of every output character
/// (a ligature's box is split evenly), for find rects.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub x0: f32,
    pub x1: f32,
    pub text: String,
    pub xs: Vec<(f32, f32)>,
    /// Italic flag per character of `text` (same order and length).
    pub italics: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub y0: f32,
    pub y1: f32,
    pub words: Vec<Word>,
    /// Mean font size of the line's characters.
    pub size: f32,
    /// Most characters are bold.
    pub bold: bool,
}

impl Line {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// The laid-out text of one page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    pub page: u32,
    pub w: f32,
    pub h: f32,
    pub lines: Vec<Line>,
    /// Text that is not part of the layer (rotated margin stamps such as "arXiv:9912.10000v4").
    pub side_text: String,
}

#[derive(Default)]
struct LineBuilder {
    y0: f32,
    y1: f32,
    words: Vec<Word>,
    size_sum: f32,
    bold: usize,
    chars: usize,
    last_x1: f32,
    last_size: f32,
}

impl LineBuilder {
    fn is_empty(&self) -> bool {
        self.chars == 0
    }
}

/// Group characters into words and lines (PDFium's content order is kept; it is the
/// reading order for typical single- and two-column papers).
pub fn layout(page: u32, w: f32, h: f32, glyphs: &[Glyph]) -> PageText {
    let mut lines: Vec<Line> = Vec::new();
    let mut side = String::new();
    let mut cur = LineBuilder::default();
    let mut word: Option<Word> = None;
    let mut generated_space = false;

    fn end_word(cur: &mut LineBuilder, word: &mut Option<Word>) {
        if let Some(w) = word.take()
            && !w.text.is_empty()
        {
            cur.words.push(w);
        }
    }
    fn end_line(cur: &mut LineBuilder, word: &mut Option<Word>, lines: &mut Vec<Line>) {
        end_word(cur, word);
        if !cur.is_empty() && !cur.words.is_empty() {
            lines.push(Line {
                y0: cur.y0,
                y1: cur.y1,
                words: std::mem::take(&mut cur.words),
                size: cur.size_sum / cur.chars as f32,
                bold: cur.bold * 2 > cur.chars,
            });
        }
        *cur = LineBuilder::default();
    }

    for g in glyphs {
        if !g.upright {
            if g.c == '\r' || g.c == '\n' {
                side.push(' ');
            } else {
                normalize_char(g.c, &mut side);
            }
            continue;
        }
        // PDFium's (generated) line breaks are hints only: on rotated pages it breaks
        // inside words. Lines and words are decided geometrically below.
        if g.c == '\r' || g.c == '\n' {
            continue;
        }
        if g.c.is_whitespace() || g.c == '\u{00A0}' {
            // A generated space only counts when there is a gap between the letters
            // (a smaller one than kerning; italic overhang can shrink it a lot).
            if !g.generated {
                end_word(&mut cur, &mut word);
                generated_space = false;
            } else {
                generated_space = true;
            }
            continue;
        }
        if !(g.x1 >= g.x0 && g.y1 > g.y0) || !g.x0.is_finite() || !g.y0.is_finite() {
            continue;
        }
        let mut text = String::new();
        normalize_char(g.c, &mut text);
        if text.is_empty() {
            continue;
        }
        if !cur.is_empty() {
            // Same line = enough vertical overlap and no big jump back to the left.
            let overlap = g.y1.min(cur.y1) - g.y0.max(cur.y0);
            let min_h = (g.y1 - g.y0).min(cur.y1 - cur.y0).max(0.1);
            let back = g.x0 < cur.last_x1 - 2.0 * g.size.max(cur.last_size).max(1.0);
            if overlap < 0.3 * min_h || back {
                end_line(&mut cur, &mut word, &mut lines);
            } else {
                let gap = g.x0 - cur.last_x1;
                let size = g.size.max(cur.last_size).max(1.0);
                let limit = if generated_space { 0.01 } else { 0.15 } * size;
                if gap > limit {
                    // A visible gap between the letters: a real space, or an italic
                    // overhang after a PDFium-generated space that is still positive.
                    end_word(&mut cur, &mut word);
                }
            }
        }
        generated_space = false;
        if cur.is_empty() {
            cur.y0 = g.y0;
            cur.y1 = g.y1;
        } else {
            cur.y0 = cur.y0.min(g.y0);
            cur.y1 = cur.y1.max(g.y1);
        }
        cur.chars += 1;
        cur.size_sum += g.size;
        cur.bold += usize::from(g.bold);
        cur.last_x1 = g.x1;
        cur.last_size = g.size;

        let w = word.get_or_insert_with(|| Word {
            x0: g.x0,
            x1: g.x1,
            text: String::new(),
            xs: Vec::new(),
            italics: Vec::new(),
        });
        w.x0 = w.x0.min(g.x0);
        w.x1 = w.x1.max(g.x1);
        let n = text.chars().count() as f32;
        let step = (g.x1 - g.x0) / n;
        for (i, c) in text.chars().enumerate() {
            let a = g.x0 + step * i as f32;
            w.xs.push((a, a + step));
            w.italics.push(g.italic);
            w.text.push(c);
        }
    }
    end_line(&mut cur, &mut word, &mut lines);
    PageText { page, w, h, lines, side_text: collapse_ws(&side) }
}

fn push_run(out: &mut Vec<StyleRun>, text: &str, italic: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.italic == italic
    {
        last.text.push_str(text);
        return;
    }
    out.push(StyleRun { text: text.to_string(), italic });
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

impl PageText {
    /// The IPC text layer (coordinates rounded to 0.01 pt to keep the JSON compact).
    pub fn to_layer(&self) -> TextLayer {
        TextLayer {
            page: self.page,
            w: round2(self.w),
            h: round2(self.h),
            lines: self
                .lines
                .iter()
                .map(|l| TextLine {
                    y0: round2(l.y0),
                    y1: round2(l.y1),
                    words: l
                        .words
                        .iter()
                        .map(|w| TextWord { x0: round2(w.x0), x1: round2(w.x1), text: w.text.clone() })
                        .collect(),
                })
                .collect(),
        }
    }

    /// Plain text (hyphenated line breaks joined; a blank line between blocks that are
    /// far apart vertically).
    pub fn plain_text(&self) -> String {
        let mut rows: Vec<String> = Vec::with_capacity(self.lines.len() + 4);
        let mut prev: Option<&Line> = None;
        for l in &self.lines {
            if let Some(p) = prev {
                let gap = l.y0 - p.y1;
                let lh = (p.y1 - p.y0).max(1.0);
                if gap > 1.2 * lh || gap < -3.0 * lh {
                    rows.push(String::new());
                }
            }
            rows.push(l.text());
            prev = Some(l);
        }
        join_lines(&rows)
    }

    /// Lines as styled runs: spaces between words and padding use the normal style.
    pub fn styled_lines(&self) -> Vec<Vec<StyleRun>> {
        self.lines
            .iter()
            .map(|l| {
                let mut out: Vec<StyleRun> = Vec::new();
                for (wi, w) in l.words.iter().enumerate() {
                    if wi > 0 {
                        let prev = l.words[wi - 1].italics.last().copied().unwrap_or(false);
                        let next = w.italics.first().copied().unwrap_or(false);
                        // A space between two italic words belongs to the italic phrase.
                        push_run(&mut out, " ", prev && next);
                    }
                    for (c, italic) in w.text.chars().zip(w.italics.iter().copied()) {
                        let mut buf = String::new();
                        buf.push(c);
                        push_run(&mut out, &buf, italic);
                    }
                }
                out
            })
            .collect()
    }

    pub fn has_text(&self) -> bool {
        self.lines.iter().any(|l| l.words.iter().any(|w| w.text.chars().any(char::is_alphanumeric)))
    }

    /// Case-insensitive matches of `query` (whitespace-insensitive; matches may span
    /// words and lines, with hyphenated line breaks joined).
    pub fn find(&self, query: &str, max_hits: usize, out: &mut Vec<FindHit>) {
        let needle: Vec<char> = fold(&collapse_ws(query));
        if needle.is_empty() {
            return;
        }
        // Flatten into a folded char stream with positions: (line, word, char) or a separator.
        let mut hay: Vec<char> = Vec::new();
        let mut pos: Vec<Option<(usize, usize, usize)>> = Vec::new();
        for (li, l) in self.lines.iter().enumerate() {
            for (wi, w) in l.words.iter().enumerate() {
                let last_word = wi + 1 == l.words.len();
                let n = w.text.chars().count();
                for (ci, c) in w.text.chars().enumerate() {
                    // Drop a line-final hyphen when the next line continues the word.
                    if last_word && ci + 1 == n && c == '-' && n > 1 && self.next_starts_lowercase(li) {
                        continue;
                    }
                    for f in c.to_lowercase() {
                        hay.push(f);
                        pos.push(Some((li, wi, ci)));
                    }
                }
                let hyphen_join = last_word && w.text.ends_with('-') && n > 1 && self.next_starts_lowercase(li);
                if !hyphen_join {
                    hay.push(' ');
                    pos.push(None);
                }
            }
        }
        let mut i = 0;
        while i + needle.len() <= hay.len() {
            if hay[i..i + needle.len()] == needle[..] {
                let hit: Vec<(usize, usize, usize)> = pos[i..i + needle.len()].iter().flatten().copied().collect();
                if let (Some(first), Some(last)) = (hit.first(), hit.last()) {
                    out.push(FindHit {
                        page: self.page,
                        rects: self.rects_for(&hit),
                        context: self.context(first.0, last.0),
                    });
                    if out.len() >= max_hits {
                        return;
                    }
                }
                i += needle.len();
            } else {
                i += 1;
            }
        }
    }

    fn next_starts_lowercase(&self, li: usize) -> bool {
        self.lines
            .get(li + 1)
            .and_then(|l| l.words.first())
            .and_then(|w| w.text.chars().next())
            .is_some_and(char::is_lowercase)
    }

    /// One rect per line touched by the match.
    fn rects_for(&self, hit: &[(usize, usize, usize)]) -> Vec<Rect> {
        let mut rects: Vec<(usize, Rect)> = Vec::new();
        for &(li, wi, ci) in hit {
            let l = &self.lines[li];
            let (a, b) = l.words[wi].xs[ci];
            match rects.last_mut() {
                Some((pl, r)) if *pl == li => {
                    r.x0 = r.x0.min(a);
                    r.x1 = r.x1.max(b);
                }
                _ => rects.push((li, Rect { x0: a, y0: l.y0, x1: b, y1: l.y1 })),
            }
        }
        rects
            .into_iter()
            .map(|(_, r)| Rect { x0: round2(r.x0), y0: round2(r.y0), x1: round2(r.x1), y1: round2(r.y1) })
            .collect()
    }

    fn context(&self, first_line: usize, last_line: usize) -> String {
        let text: Vec<String> = self.lines[first_line..=last_line].iter().map(Line::text).collect();
        let s = join_lines(&text);
        let mut s: String = s.chars().take(160).collect();
        if s.len() < 160 && last_line + 1 < self.lines.len() && s.chars().count() < 60 {
            s.push(' ');
            s.push_str(&self.lines[last_line + 1].text());
        }
        s
    }
}

fn fold(s: &str) -> Vec<char> {
    let mut out = String::new();
    for c in s.chars() {
        normalize_char(c, &mut out);
    }
    out.chars().flat_map(char::to_lowercase).collect()
}

/// Title candidate on page 1: the contiguous run of lines set in the largest font
/// (upright text in the top 60 % of the page, at least 4 letters per line).
pub fn title_candidate(p: &PageText) -> Option<String> {
    let eligible = |l: &Line| {
        let t = l.text();
        l.y0 < p.h * 0.6
            && t.chars().filter(|c| c.is_alphabetic()).count() >= 4
            && !t.to_lowercase().starts_with("arxiv")
    };
    let max = p.lines.iter().filter(|l| eligible(l)).map(|l| l.size).fold(0.0f32, f32::max);
    if max <= 0.0 {
        return None;
    }
    let start = p.lines.iter().position(|l| eligible(l) && (l.size - max).abs() < 0.6)?;
    let mut rows = vec![p.lines[start].text()];
    let mut prev = &p.lines[start];
    for l in &p.lines[start + 1..] {
        if (l.size - max).abs() >= 0.6 || l.y0 - prev.y1 > 1.2 * max || l.y0 < prev.y0 - 1.0 {
            break;
        }
        rows.push(l.text());
        prev = l;
    }
    let t = collapse_ws(&join_lines(&rows));
    let t: String = t.chars().take(300).collect();
    (t.chars().filter(|c| c.is_alphabetic()).count() >= 4).then_some(t)
}

static NUMBERED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:[1-9]\d?|[A-Z])(?:\.\d{1,2}){0,3})\.?\s+(\p{Lu}.{1,90})$").unwrap());
const UNNUMBERED: &[&str] = &[
    "abstract",
    "introduction",
    "related work",
    "background",
    "method",
    "methods",
    "conclusion",
    "conclusions",
    "discussion",
    "references",
    "bibliography",
    "acknowledgements",
    "acknowledgments",
    "appendix",
    "limitations",
    "broader impact",
];

/// Font size most characters are set in (the body text size), rounded to 0.5 pt.
pub fn body_size(pages: &[&PageText]) -> f32 {
    let mut hist: std::collections::HashMap<i32, usize> = std::collections::HashMap::new();
    for p in pages {
        for l in &p.lines {
            let n: usize = l.words.iter().map(|w| w.text.len()).sum();
            *hist.entry((l.size * 2.0).round() as i32).or_default() += n;
        }
    }
    hist.into_iter().max_by_key(|&(k, n)| (n, -k)).map(|(k, _)| k as f32 / 2.0).unwrap_or(10.0)
}

/// Heading heuristic (when the PDF has no outline): short lines set larger or bolder
/// than the body that look like "2 Methods", "2.1 Lattice-Token", "Abstract", "References".
pub fn heading_sections(pages: &[&PageText]) -> Vec<PdfSection> {
    let body = body_size(pages);
    let mut out = Vec::new();
    for p in pages {
        for l in &p.lines {
            if l.size < body - 0.25 || l.words.len() > 12 {
                continue;
            }
            let emphasized = l.size >= body + 0.9 || l.bold;
            if !emphasized {
                continue;
            }
            let text = collapse_ws(&l.text());
            if text.ends_with(['.', ',', ';', ':']) && !text.ends_with("..") {
                continue;
            }
            if let Some(c) = NUMBERED.captures(&text) {
                let num = &c[1];
                let title = c[2].trim();
                // Lettered headings ("A Experimental Details") only in the appendix.
                let lettered = num.starts_with(|c: char| c.is_ascii_uppercase());
                let in_appendix = out.iter().any(|s: &PdfSection| {
                    let t = s.title.to_lowercase();
                    t.contains("references") || t.contains("appendix") || t.contains("bibliography")
                });
                if lettered && !in_appendix {
                    continue;
                }
                out.push(PdfSection {
                    title: format!("§{num} {title}"),
                    level: num.split('.').count() as u32,
                    page: p.page,
                    y: round2(l.y0),
                });
            } else if UNNUMBERED.contains(&text.to_lowercase().as_str()) {
                out.push(PdfSection { title: text, level: 1, page: p.page, y: round2(l.y0) });
            }
        }
    }
    out
}

/// Section containing the point (`page`, `y`): the last one starting at or before it.
pub fn section_at(sections: &[PdfSection], page: u32, y: f32) -> Option<&PdfSection> {
    sections.iter().rev().find(|s| (s.page, s.y) <= (page, y + 0.5))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Synthetic glyphs: one per char of `text`, monospaced 0.5×size wide, at baseline row `y`.
    pub fn row(text: &str, x: f32, y: f32, size: f32, bold: bool) -> Vec<Glyph> {
        let mut out = Vec::new();
        let mut cx = x;
        for c in text.chars() {
            let w = size * 0.5;
            out.push(Glyph {
                c,
                x0: cx,
                y0: y,
                x1: cx + w,
                y1: y + size,
                size,
                upright: true,
                bold,
                italic: false,
                generated: false,
            });
            cx += w;
        }
        out.push(Glyph {
            c: '\r',
            x0: cx,
            y0: y,
            x1: cx,
            y1: y + size,
            size,
            upright: true,
            bold,
            italic: false,
            generated: false,
        });
        out.push(Glyph {
            c: '\n',
            x0: cx,
            y0: y,
            x1: cx,
            y1: y + size,
            size,
            upright: true,
            bold,
            italic: false,
            generated: false,
        });
        out
    }

    fn sample() -> PageText {
        let mut g = Vec::new();
        // Rotated arXiv stamp in the margin, set large.
        for c in "arXiv:9912.10000v4 [cs.CL]".chars() {
            g.push(Glyph {
                c,
                x0: 10.0,
                y0: 300.0,
                x1: 30.0,
                y1: 310.0,
                size: 20.0,
                upright: false,
                bold: false,
                italic: false,
                generated: false,
            });
        }
        g.extend(row("Selecting Evidence before", 100.0, 80.0, 17.0, true));
        g.extend(row("Writing Grounded Answers", 100.0, 100.0, 17.0, true));
        g.extend(row("Dario Abernathy, Sven Ferraro", 100.0, 140.0, 10.0, false));
        g.extend(row("1 Introduction", 100.0, 200.0, 12.0, true));
        g.extend(row("Pre-trained neural lan-", 100.0, 220.0, 10.0, false));
        g.extend(row("guage models learn a", 100.0, 232.0, 10.0, false));
        g.extend(row("\u{FB01}ne amount of knowledge.", 100.0, 244.0, 10.0, false));
        layout(0, 612.0, 792.0, &g)
    }

    #[test]
    fn groups_words_and_lines() {
        let p = sample();
        assert_eq!(p.lines.len(), 7);
        assert_eq!(p.lines[0].text(), "Selecting Evidence before");
        assert_eq!(p.lines[0].words.len(), 3);
        assert_eq!(p.lines[6].words[0].text, "fine", "ligature expanded");
        assert_eq!(p.lines[6].words[0].xs.len(), 4);
        assert_eq!(p.side_text, "arXiv:9912.10000v4 [cs.CL]");
        let layer = p.to_layer();
        assert_eq!(layer.lines[1].words[0].text, "Writing");
        assert_eq!(layer.lines[1].y0, 100.0);
        assert_eq!(layer.lines[1].y1, 117.0);
        assert!(p.has_text());
    }

    #[test]
    fn plain_text_joins_hyphens() {
        let t = sample().plain_text();
        assert!(t.contains("Pre-trained neural language models learn a fine amount"), "{t}");
    }

    #[test]
    fn title_is_the_largest_font_run() {
        assert_eq!(title_candidate(&sample()).as_deref(), Some("Selecting Evidence before Writing Grounded Answers"));
        assert_eq!(title_candidate(&layout(0, 612.0, 792.0, &[])), None);
    }

    #[test]
    fn finds_across_words_lines_and_hyphens() {
        let p = sample();
        let mut hits = Vec::new();
        p.find("LANGUAGE models", 100, &mut hits);
        assert_eq!(hits.len(), 1);
        // "lan-" on one line + "guage models" on the next → two rects.
        assert_eq!(hits[0].rects.len(), 2);
        assert_eq!(hits[0].rects[0].y0, 220.0);
        assert_eq!(hits[0].rects[1].y0, 232.0);
        let mut hits = Vec::new();
        p.find("fine", 100, &mut hits);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rects[0].x0, 100.0);
        let mut hits = Vec::new();
        p.find("e", 2, &mut hits);
        assert_eq!(hits.len(), 2, "max hits");
        let mut hits = Vec::new();
        p.find("   ", 10, &mut hits);
        assert!(hits.is_empty());
    }

    #[test]
    fn headings_by_font_heuristic() {
        let p = sample();
        let s = heading_sections(&[&p]);
        let titles: Vec<&str> = s.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["§1 Introduction"]);
        assert_eq!(s[0].y, 200.0);
        assert_eq!(section_at(&s, 0, 230.0).map(|s| s.title.as_str()), Some("§1 Introduction"));
        assert_eq!(section_at(&s, 0, 100.0), None);
        assert_eq!(section_at(&s, 3, 0.0).map(|s| s.level), Some(1));
    }

    #[test]
    fn scanned_page_is_empty() {
        let p = layout(2, 612.0, 792.0, &[]);
        assert!(!p.has_text());
        assert_eq!(p.to_layer(), TextLayer { page: 2, w: 612.0, h: 792.0, lines: vec![] });
        assert_eq!(p.plain_text(), "");
    }
}
