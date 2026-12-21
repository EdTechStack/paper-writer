//! Page rendering: SVG via typst-svg, PNG via typst-render.

use typst::utils::Scalar;
use typst_svg::SvgOptions;

use super::Document;

/// SVG of one page (`None` if the page doesn't exist).
pub fn svg(doc: &Document, page: usize) -> Option<String> {
    let page = doc.pages().get(page)?;
    Some(typst_svg::svg(page, &SvgOptions { render_bleed: false, pretty: false }))
}

pub struct Png {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// PNG of one page at `pixel_per_pt`.
pub fn png(doc: &Document, page: usize, pixel_per_pt: f64) -> Result<Png, String> {
    let page = doc.pages().get(page).ok_or_else(|| format!("page {page} does not exist"))?;
    if !(pixel_per_pt.is_finite() && pixel_per_pt > 0.0) {
        return Err(format!("invalid scale {pixel_per_pt}"));
    }
    let opts = typst_render::RenderOptions { pixel_per_pt: Scalar::new(pixel_per_pt), render_bleed: false };
    let pixmap = typst_render::render(page, &opts);
    let bytes = pixmap.encode_png().map_err(|e| format!("png encoding failed: {e}"))?;
    Ok(Png { bytes, width: pixmap.width(), height: pixmap.height() })
}

/// Page width in pt (for thumbnails: pixel-per-pt from a target width).
pub fn page_width_pt(doc: &Document, page: usize) -> Option<f64> {
    doc.pages().get(page).map(|p| p.frame.width().to_pt())
}
