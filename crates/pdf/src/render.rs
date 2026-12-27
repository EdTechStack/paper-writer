//! PDFium calls (owner thread only): page loading, the page → display transform,
//! character extraction, bitmap rendering and PNG encoding.

use pdfium_render::prelude::*;
use sha2::{Digest, Sha256};
use tw_core::{AppError, AppResult};

use crate::layout::{Glyph, PageText, layout};
use crate::model::{PdfSection, Rect};

/// Largest bitmap edge we render (a 512 px tile never comes close; full pages at
/// absurd scales are refused instead of allocating gigabytes).
const MAX_EDGE: i32 = 16_384;

fn pdfium_err(what: &str) -> impl Fn(PdfiumError) -> AppError + '_ {
    move |e| AppError::internal(format!("Could not {what}")).with_detail(format!("{e:?}"))
}

pub fn load_page<'a>(doc: &'a PdfDocument<'_>, page: u32) -> AppResult<PdfPage<'a>> {
    let n = doc.pages().len();
    if page >= n as u32 {
        return Err(AppError::not_found("Page out of range").with_detail(format!("{page} of {n}")));
    }
    doc.pages().get(page as PdfPageIndex).map_err(pdfium_err("load the page"))
}

/// Page size as displayed (after /Rotate and the crop box), in points.
pub fn page_size(page: &PdfPage) -> (f32, f32) {
    (page.width().value, page.height().value)
}

/// Affine map from PDF user space (y up, crop box offset, unrotated) to display
/// points (top-left origin, rotated), derived from PDFium's own page → device mapping.
#[derive(Debug, Clone, Copy)]
pub struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Affine {
    pub fn of(page: &PdfPage) -> AppResult<Self> {
        // Device space at 8 px/pt keeps the integer rounding below 0.07 pt.
        const K: f32 = 8.0;
        let cfg = PdfRenderConfig::new().scale_page_by_factor(K);
        let map = |x: f32, y: f32| -> AppResult<(f32, f32)> {
            let (px, py) = page
                .points_to_pixels(PdfPoints::new(x), PdfPoints::new(y), &cfg)
                .map_err(pdfium_err("map page coordinates"))?;
            Ok((px as f32 / K, py as f32 / K))
        };
        const S: f32 = 1000.0;
        let (e, f) = map(0.0, 0.0)?;
        let (x1, y1) = map(S, 0.0)?;
        let (x2, y2) = map(0.0, S)?;
        Ok(Self { a: (x1 - e) / S, b: (y1 - f) / S, c: (x2 - e) / S, d: (y2 - f) / S, e, f })
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    /// Axis-aligned display box of a PDF-space rect.
    pub fn rect(&self, r: &PdfRect) -> (f32, f32, f32, f32) {
        let pts = [
            self.apply(r.left().value, r.bottom().value),
            self.apply(r.right().value, r.bottom().value),
            self.apply(r.left().value, r.top().value),
            self.apply(r.right().value, r.top().value),
        ];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in pts {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        (x0, y0, x1, y1)
    }

    /// Does the baseline direction `angle` (PDFium's char angle: radians, measured
    /// clockwise in PDF space) run left-to-right on screen?
    pub fn upright(&self, angle: f32) -> bool {
        let (dx, dy) = (angle.cos(), -angle.sin());
        let (sx, sy) = (self.a * dx + self.c * dy, self.b * dx + self.d * dy);
        let len = (sx * sx + sy * sy).sqrt().max(1e-6);
        sx / len > 0.95
    }
}

fn is_bold(ch: &PdfPageTextChar) -> bool {
    match ch.font_weight() {
        Some(
            PdfFontWeight::Weight600
            | PdfFontWeight::Weight700Bold
            | PdfFontWeight::Weight800
            | PdfFontWeight::Weight900,
        ) => true,
        Some(PdfFontWeight::Custom(w)) => w >= 600,
        _ => false,
    }
}

fn bold_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["bold", "black", "heavy", "semibold", "demi", ".b", "-b", "cmbx", "medi"].iter().any(|k| n.contains(k))
}

fn italic_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["italic", "oblique", "slanted", "cmti", "cmsl"].iter().any(|k| n.contains(k))
}

/// All characters of a page laid out into words and lines.
pub fn extract_text(page: &PdfPage, index: u32) -> AppResult<PageText> {
    let (w, h) = page_size(page);
    let affine = Affine::of(page)?;
    let text = page.text().map_err(pdfium_err("read the text"))?;
    let chars = text.chars();
    let mut glyphs = Vec::with_capacity(chars.len());
    let mut upright = true;
    for ch in chars.iter() {
        let Some(c) = ch.unicode_char() else { continue };
        if c == '\r' || c == '\n' || c.is_whitespace() {
            // Spaces and line breaks belong to the run they are in (upright text or a margin stamp).
            let generated = ch.is_generated().unwrap_or(false);
            glyphs.push(Glyph {
                c,
                x0: 0.0,
                y0: 0.0,
                x1: 0.0,
                y1: 0.0,
                size: 0.0,
                upright,
                bold: false,
                italic: false,
                generated,
            });
            continue;
        }
        // PDFium reports a line-final hyphen as U+0002.
        let c = if c == '\u{2}' { '-' } else { c };
        let Ok(b) = ch.loose_bounds() else { continue };
        let (x0, y0, x1, y1) = affine.rect(&b);
        // PDFium reports 0 for some rotated/odd text matrices: fall back to the box height.
        let size = match ch.scaled_font_size().value {
            s if s.is_finite() && s > 0.5 => s,
            _ => (y1 - y0).abs().max(1.0),
        };
        let angle = ch.angle_radians().unwrap_or(0.0);
        let font = ch.font_name();
        let bold = is_bold(&ch) || bold_name(&font);
        let italic = ch.font_is_italic() || italic_name(&font);
        upright = affine.upright(angle);
        glyphs.push(Glyph { c, x0, y0, x1, y1, size, upright, bold, italic, generated: false });
    }
    Ok(layout(index, w, h, &glyphs))
}

/// Render the page area `[ox, ox + bw) × [oy, oy + bh)` of the page scaled to
/// `pw × ph` device pixels into an RGB PNG.
pub fn render_png(page: &PdfPage, pw: i32, ph: i32, ox: i32, oy: i32, bw: i32, bh: i32) -> AppResult<Vec<u8>> {
    if bw <= 0 || bh <= 0 || bw > MAX_EDGE || bh > MAX_EDGE || pw <= 0 || ph <= 0 {
        return Err(AppError::invalid("Bad render size").with_detail(format!("{bw}×{bh} of {pw}×{ph}")));
    }
    let mut bitmap = PdfBitmap::empty(bw, bh, PdfBitmapFormat::BGRx).map_err(pdfium_err("allocate a bitmap"))?;
    let cfg = PdfRenderConfig::new()
        .set_target_width(pw)
        .set_target_height(ph)
        .set_origin(-ox, -oy)
        .clear_before_rendering(true)
        .set_clear_color(PdfColor::WHITE)
        .render_annotations(true)
        .render_form_data(true)
        .use_lcd_text_rendering(false)
        .set_reverse_byte_order(true);
    page.render_into_bitmap_with_config(&mut bitmap, &cfg).map_err(pdfium_err("render the page"))?;
    let raw = bitmap.as_raw_bytes();
    encode_png(&raw, bw as u32, bh as u32)
}

/// RGBx rows (any stride) → RGB PNG with fast compression.
pub fn encode_png(raw: &[u8], w: u32, h: u32) -> AppResult<Vec<u8>> {
    let stride = raw.len() / h.max(1) as usize;
    if stride < w as usize * 4 {
        return Err(AppError::internal("Unexpected bitmap layout"));
    }
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for row in raw.chunks_exact(stride).take(h as usize) {
        let (px, _) = row[..w as usize * 4].as_chunks::<4>();
        for p in px {
            rgb.extend_from_slice(&p[..3]);
        }
    }
    let mut out = Vec::with_capacity(rgb.len() / 4);
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut wr =
            enc.write_header().map_err(|e| AppError::internal("PNG encoding failed").with_detail(e.to_string()))?;
        wr.write_image_data(&rgb).map_err(|e| AppError::internal("PNG encoding failed").with_detail(e.to_string()))?;
    }
    Ok(out)
}

/// Device pixel size of a page at `scale`.
/// Visual content hash of a page (Issue 6 §3.2): page size, font names and every
/// page object (position, text, image bytes). Stable across rebuilds when the page
/// did not change, different when it did. Cheap next to rasterizing the page.
pub fn page_signature(page: &PdfPage) -> u128 {
    fn put(h: &mut Sha256, value: f32) {
        h.update(value.to_bits().to_le_bytes());
    }
    let mut h = Sha256::new();
    put(&mut h, page.width().value);
    put(&mut h, page.height().value);
    let mut fonts: Vec<String> = page.fonts().into_iter().map(|f| f.name()).collect();
    fonts.sort();
    fonts.dedup();
    for name in &fonts {
        h.update(name.as_bytes());
        h.update([0]);
    }
    for object in page.objects().iter() {
        h.update(format!("{:?}", object.object_type()).as_bytes());
        if let Ok(b) = object.bounds() {
            for v in [b.left(), b.right(), b.bottom(), b.top()] {
                put(&mut h, v.value);
            }
        }
        if let Some(text) = object.as_text_object() {
            h.update(text.text().as_bytes());
            put(&mut h, text.scaled_font_size().value);
            h.update(text.font().name().as_bytes());
        }
        if let Some(image) = object.as_image_object()
            && let Ok(data) = image.get_raw_image_data()
        {
            h.update((data.len() as u64).to_le_bytes());
            h.update(&data);
        }
    }
    let digest = h.finalize();
    u128::from_be_bytes(digest[..16].try_into().expect("16 bytes"))
}

pub fn scaled_size(page: &PdfPage, scale: f32) -> AppResult<(i32, i32)> {
    let (w, h) = page_size(page);
    let pw = (w * scale).round() as i64;
    let ph = (h * scale).round() as i64;
    if pw <= 0 || ph <= 0 || pw > 200_000 || ph > 200_000 {
        return Err(AppError::invalid("Bad scale").with_detail(format!("{scale}")));
    }
    Ok((pw as i32, ph as i32))
}

/// The document outline (bookmarks) as sections; `y` = top of the target on the page.
pub fn outline(doc: &PdfDocument) -> Vec<PdfSection> {
    let mut out = Vec::new();
    let Some(root) = doc.bookmarks().root() else { return out };
    let mut affines: std::collections::HashMap<u32, Affine> = std::collections::HashMap::new();
    // Untrusted outlines may be cyclic or huge: bound every walk.
    const MAX_NODES: usize = 2_000;
    let mut stack: Vec<(PdfBookmark, u32)> = siblings(root, MAX_NODES).into_iter().map(|b| (b, 1)).collect();
    stack.reverse();
    let mut visited = 0;
    while let Some((b, level)) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || out.len() >= 500 {
            break;
        }
        let target = match b.destination() {
            Some(d) => dest_target(&d),
            None => b.action().and_then(|a| {
                a.as_local_destination_action().and_then(|l| l.destination().ok().and_then(|d| dest_target(&d)))
            }),
        };
        if let (Some(title), Some((page, y_pdf))) = (b.title(), target) {
            let y = match y_pdf {
                Some(yp) => {
                    if let std::collections::hash_map::Entry::Vacant(e) = affines.entry(page)
                        && let Ok(p) = load_page(doc, page)
                        && let Ok(a) = Affine::of(&p)
                    {
                        e.insert(a);
                    }
                    affines.get(&page).map(|a| a.apply(0.0, yp).1.max(0.0)).unwrap_or(0.0)
                }
                None => 0.0,
            };
            let title = crate::text::collapse_ws(&crate::text::normalize_text(&title));
            if !title.is_empty() {
                out.push(PdfSection { title: section_label(&title), level, page, y: (y * 100.0).round() / 100.0 });
            }
        }
        if level < 6 {
            let children = b.first_child().map(|c| siblings(c, MAX_NODES)).unwrap_or_default();
            for c in children.into_iter().rev() {
                stack.push((c, level + 1));
            }
        }
    }
    out
}

/// `first` and its following siblings (at most `max`).
fn siblings<'a>(first: PdfBookmark<'a>, max: usize) -> Vec<PdfBookmark<'a>> {
    let mut out = Vec::new();
    let mut cur = Some(first);
    while let Some(b) = cur {
        if out.len() >= max {
            break;
        }
        cur = b.next_sibling();
        out.push(b);
    }
    out
}

/// Page and (PDF-space) top y of a destination.
fn dest_target(dest: &PdfDestination) -> Option<(u32, Option<f32>)> {
    let page = dest.page_index().ok()? as u32;
    let y = match dest.view_settings() {
        Ok(PdfDestinationViewSettings::SpecificCoordinatesAndZoom(_, Some(y), _))
        | Ok(PdfDestinationViewSettings::FitPageHorizontallyToWindow(Some(y)))
        | Ok(PdfDestinationViewSettings::FitBoundsHorizontallyToWindow(Some(y))) => Some(y.value),
        _ => None,
    };
    Some((page, y))
}

/// "2 Methods" → "§2 Methods"; "2.1. Lattice-Token" → "§2.1 Lattice-Token"; others unchanged.
pub fn section_label(title: &str) -> String {
    let (num, rest) = title.split_once(char::is_whitespace).unwrap_or((title, ""));
    let num = num.trim_end_matches('.');
    let numbered = !num.is_empty()
        && num.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && !rest.trim().is_empty();
    if numbered { format!("§{num} {}", rest.trim()) } else { title.to_string() }
}

/// Clamp a rect to the page and convert to device pixels at `scale`.
pub fn region_px(r: &Rect, w: f32, h: f32, scale: f32) -> (i32, i32, i32, i32) {
    let x0 = r.x0.clamp(0.0, w);
    let y0 = r.y0.clamp(0.0, h);
    let x1 = r.x1.clamp(0.0, w);
    let y1 = r.y1.clamp(0.0, h);
    let px0 = (x0 * scale).floor() as i32;
    let py0 = (y0 * scale).floor() as i32;
    let px1 = (x1 * scale).ceil() as i32;
    let py1 = (y1 * scale).ceil() as i32;
    (px0, py0, px1 - px0, py1 - py0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(section_label("2 Methods"), "§2 Methods");
        assert_eq!(section_label("2.1. Lattice-Token"), "§2.1 Lattice-Token");
        assert_eq!(section_label("Abstract"), "Abstract");
        assert_eq!(section_label("2020"), "2020");
        assert_eq!(section_label("A Appendix"), "A Appendix");
    }

    #[test]
    fn png_roundtrip() {
        // 3×2 RGBx with a stride of 16 bytes.
        let mut raw = vec![0u8; 32];
        raw[0..4].copy_from_slice(&[255, 0, 0, 255]);
        let png = encode_png(&raw, 3, 2).unwrap();
        let dec = png::Decoder::new(std::io::Cursor::new(png));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(&buf[0..3], &[255, 0, 0]);
    }

    #[test]
    fn regions_clamp() {
        let r = Rect { x0: -5.0, y0: 10.0, x1: 50.5, y1: 900.0 };
        assert_eq!(region_px(&r, 612.0, 792.0, 2.0), (0, 20, 101, 1564));
    }
}
