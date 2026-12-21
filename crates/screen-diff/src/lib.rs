//! Perceptual screenshot diff for the design harness (spec §1.1).
//!
//! Compares a real `--snapshot` render against the Paper "Window" export:
//! MSSIM (via `image-compare`), reported as DSSIM = 1 / SSIM − 1, with a
//! heatmap and optional normalized masks for screens whose copy intentionally
//! differs (Münster template, overview §1.4).

use std::collections::BTreeMap;
use std::path::Path;

use image::{GrayImage, ImageReader, Rgb, RgbImage, imageops::FilterType};
use serde::{Deserialize, Serialize};

/// Default DSSIM target from the spec (§1.1).
pub const DEFAULT_THRESHOLD: f64 = 0.02;

/// A rectangle in normalized image coordinates (0..1, origin top-left).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Mask {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Mask {
    /// Pixel bounds `(x0, y0, x1, y1)` clamped to a `width × height` image.
    pub fn pixels(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let x0 = (self.x * width as f64).floor().clamp(0.0, width as f64) as u32;
        let y0 = (self.y * height as f64).floor().clamp(0.0, height as f64) as u32;
        let x1 = ((self.x + self.w) * width as f64).ceil().clamp(0.0, width as f64) as u32;
        let y1 = ((self.y + self.h) * height as f64).ceil().clamp(0.0, height as f64) as u32;
        (x0, y0, x1, y1)
    }
}

/// One entry in `scripts/screens/exceptions.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CodeException {
    /// Why this screen is allowed to differ (shown in the report).
    #[serde(default)]
    pub reason: String,
    /// Optional per-screen DSSIM target.
    #[serde(default)]
    pub threshold: Option<f64>,
    /// Text regions that intentionally differ; reference pixels are copied over
    /// the actual image there before comparing.
    #[serde(default)]
    pub masks: Vec<Mask>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct ExceptionsFile {
    #[serde(default)]
    default: Defaults,
    #[serde(default)]
    exceptions: BTreeMap<String, CodeException>,
}

#[derive(Debug, Clone, Deserialize)]
struct Defaults {
    #[serde(default = "default_threshold")]
    threshold: f64,
    /// Masks applied to every screen (e.g. the traffic lights Paper draws but
    /// the native window draws itself, so `--snapshot` never captures them).
    #[serde(default)]
    masks: Vec<Mask>,
}

impl Default for Defaults {
    fn default() -> Self {
        Self { threshold: DEFAULT_THRESHOLD, masks: Vec::new() }
    }
}

fn default_threshold() -> f64 {
    DEFAULT_THRESHOLD
}

/// Threshold + exception metadata for a screen code.
#[derive(Debug, Clone)]
pub struct Policy {
    pub threshold: f64,
    pub reason: Option<String>,
    pub masks: Vec<Mask>,
}

impl Default for Policy {
    fn default() -> Self {
        Self { threshold: DEFAULT_THRESHOLD, reason: None, masks: Vec::new() }
    }
}

/// Load the policy for `code` from `exceptions.toml` (missing file = defaults).
pub fn load_policy(path: &Path, code: Option<&str>) -> Result<Policy, String> {
    if !path.exists() {
        return Ok(Policy::default());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file: ExceptionsFile = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut policy = Policy { threshold: file.default.threshold, reason: None, masks: file.default.masks };
    if let Some(code) = code
        && let Some(exception) = file.exceptions.get(code)
    {
        if let Some(t) = exception.threshold {
            policy.threshold = t;
        }
        policy.masks.extend(exception.masks.iter().copied());
        if !exception.reason.is_empty() {
            policy.reason = Some(exception.reason.clone());
        }
    }
    Ok(policy)
}

/// Result of one comparison, serialized as the per-screen report row.
#[derive(Debug, Clone, Serialize)]
pub struct DiffReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Mean structural similarity (1 = identical).
    pub ssim: f64,
    /// 1 / SSIM − 1 (0 = identical); the number the spec's target is about.
    pub dssim: f64,
    pub threshold: f64,
    pub pass: bool,
    /// Canonical image size both sides were scaled to.
    pub size: [u32; 2],
    /// Mean absolute RGB error (0..255), a quick "how far off" signal.
    pub mean_abs_error: f64,
    /// Fraction of pixels whose grayscale delta exceeds 8/255.
    pub changed_fraction: f64,
    pub masks: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exception: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heatmap: Option<String>,
}

/// One image loaded and flattened to RGB8 (alpha blended onto white).
fn load_rgb(path: &Path) -> Result<RgbImage, String> {
    let img = ImageReader::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("{}: {e}", path.display()))?
        .decode()
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8();
    let mut out = RgbImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let a = p[3] as u32;
        let blend = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        out.put_pixel(x, y, Rgb([blend(p[0]), blend(p[1]), blend(p[2])]));
    }
    Ok(out)
}

/// Resize to exactly `width × height` (Lanczos for photos, still deterministic).
pub fn fit(img: &RgbImage, width: u32, height: u32) -> RgbImage {
    if img.width() == width && img.height() == height {
        return img.clone();
    }
    image::imageops::resize(img, width, height, FilterType::Lanczos3)
}

/// Copy reference pixels over `actual` inside `mask`, grown by `pad` pixels.
/// This makes the comparison blind to that region (text copy, title page).
pub fn apply_mask(actual: &mut RgbImage, reference: &RgbImage, mask: Mask, pad: u32) {
    let (w, h) = (actual.width().min(reference.width()), actual.height().min(reference.height()));
    let (x0, y0, x1, y1) = mask.pixels(w, h);
    let x0 = x0.saturating_sub(pad);
    let y0 = y0.saturating_sub(pad);
    let x1 = (x1 + pad).min(w);
    let y1 = (y1 + pad).min(h);
    for y in y0..y1 {
        for x in x0..x1 {
            actual.put_pixel(x, y, *reference.get_pixel(x, y));
        }
    }
}

/// Heatmap: amplified per-pixel absolute difference, red on black.
pub fn heatmap(actual: &RgbImage, reference: &RgbImage) -> RgbImage {
    let mut out = RgbImage::new(actual.width(), actual.height());
    for (x, y, a) in actual.enumerate_pixels() {
        let r = reference.get_pixel(x, y);
        let d = (0..3).map(|i| (a[i] as i32 - r[i] as i32).unsigned_abs()).max().unwrap_or(0);
        let v = (d * 4).min(255) as u8;
        out.put_pixel(x, y, Rgb([v, v / 4, 0]));
    }
    out
}

/// Load two images at the same size, apply masks, and save the heatmap PNG.
pub fn save_heatmap(
    actual: &Path,
    reference: &Path,
    size: (u32, u32),
    masks: &[Mask],
    out: &Path,
) -> Result<(), String> {
    let mut a = fit(&load_rgb(actual)?, size.0, size.1);
    let b = fit(&load_rgb(reference)?, size.0, size.1);
    for mask in masks {
        apply_mask(&mut a, &b, *mask, 8);
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    heatmap(&a, &b).save(out).map_err(|e| format!("{}: {e}", out.display()))
}

/// Compare two images. `actual` is scaled to `reference`'s size unless
/// `size` is given.
pub fn compare(actual: &Path, reference: &Path, opts: &CompareOptions) -> Result<DiffReport, String> {
    let mut actual = load_rgb(actual)?;
    let mut reference = load_rgb(reference)?;
    let (w, h) = opts.size.unwrap_or((reference.width(), reference.height()));
    if w == 0 || h == 0 {
        return Err("empty image".into());
    }
    actual = fit(&actual, w, h);
    reference = fit(&reference, w, h);

    for mask in &opts.masks {
        // 8 px grows past the SSIM window size so masked windows compare equal.
        apply_mask(&mut actual, &reference, *mask, 8);
    }

    let a = image::imageops::colorops::grayscale(&actual);
    let b: GrayImage = image::imageops::colorops::grayscale(&reference);
    let similarity = image_compare::gray_similarity_structure(&image_compare::Algorithm::MSSIMSimple, &a, &b)
        .map_err(|e| e.to_string())?;
    let ssim = similarity.score.clamp(-1.0, 1.0);
    let dssim = if ssim > 1e-6 { 1.0 / ssim - 1.0 } else { 9.99e6 };

    let mut sum = 0u64;
    let mut changed = 0u64;
    for (x, y, pa) in actual.enumerate_pixels() {
        let pr = reference.get_pixel(x, y);
        let d = (0..3).map(|i| (pa[i] as i32 - pr[i] as i32).unsigned_abs() as u64).sum::<u64>();
        sum += d;
        if d / 3 > 8 {
            changed += 1;
        }
    }
    let pixels = (w as u64 * h as u64).max(1);

    let report = DiffReport {
        code: opts.code.clone(),
        ssim,
        dssim,
        threshold: opts.threshold,
        pass: dssim <= opts.threshold,
        size: [w, h],
        mean_abs_error: sum as f64 / (pixels * 3) as f64,
        changed_fraction: changed as f64 / pixels as f64,
        masks: opts.masks.len(),
        exception: opts.reason.clone(),
        heatmap: None,
    };
    Ok(report)
}

/// Inputs for [`compare`].
#[derive(Debug, Clone, Default)]
pub struct CompareOptions {
    pub code: Option<String>,
    pub threshold: f64,
    pub reason: Option<String>,
    pub masks: Vec<Mask>,
    /// Canonical size; `None` = reference size.
    pub size: Option<(u32, u32)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn white(w: u32, h: u32) -> RgbImage {
        RgbImage::from_pixel(w, h, Rgb([255, 255, 255]))
    }

    fn square(img: &mut RgbImage, x: u32, y: u32, size: u32) {
        for dy in 0..size {
            for dx in 0..size {
                img.put_pixel(x + dx, y + dy, Rgb([0, 0, 0]));
            }
        }
    }

    fn tmp(name: &str, img: &RgbImage) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("screen-diff-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        img.save(&path).unwrap();
        path
    }

    #[test]
    fn identical_images_are_zero() {
        let img = white(120, 80);
        let a = tmp("identical-a.png", &img);
        let b = tmp("identical-b.png", &img);
        let r = compare(&a, &b, &CompareOptions { threshold: DEFAULT_THRESHOLD, ..Default::default() }).unwrap();
        assert_eq!(r.ssim, 1.0);
        assert_eq!(r.dssim, 0.0);
        assert!(r.pass);
        assert_eq!(r.changed_fraction, 0.0);
    }

    #[test]
    fn known_shift_scores_above_zero() {
        let mut a = white(160, 120);
        let mut b = white(160, 120);
        square(&mut a, 20, 20, 20);
        square(&mut b, 45, 20, 20);
        let ra = tmp("shift-a.png", &a);
        let rb = tmp("shift-b.png", &b);
        let r = compare(&ra, &rb, &CompareOptions { threshold: DEFAULT_THRESHOLD, ..Default::default() }).unwrap();
        assert!(r.dssim > 0.0, "dssim {} should be > 0", r.dssim);
        assert!(r.changed_fraction > 0.0);
        assert!(!r.pass, "20 px shift must miss the 0.02 target");
    }

    #[test]
    fn mask_ignores_region() {
        let mut a = white(160, 120);
        let mut b = white(160, 120);
        square(&mut a, 20, 20, 20);
        square(&mut b, 45, 20, 20);
        let ra = tmp("mask-a.png", &a);
        let rb = tmp("mask-b.png", &b);
        let unmasked =
            compare(&ra, &rb, &CompareOptions { threshold: DEFAULT_THRESHOLD, ..Default::default() }).unwrap();
        let masked = compare(
            &ra,
            &rb,
            &CompareOptions {
                threshold: DEFAULT_THRESHOLD,
                masks: vec![Mask { x: 0.05, y: 0.05, w: 0.45, h: 0.45 }],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(masked.dssim < unmasked.dssim / 10.0, "mask must hide the moved square");
        assert!(masked.pass, "masked diff {} should pass", masked.dssim);
    }

    #[test]
    fn loads_policy_and_masks() {
        let dir = std::env::temp_dir().join(format!("screen-diff-policy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("exceptions.toml");
        std::fs::write(
            &path,
            r#"
[default]
threshold = 0.03
masks = [[0.0, 0.0, 0.1, 0.03]]

[exceptions."11B"]
reason = "Münster copy"
masks = [[0.1, 0.2, 0.3, 0.4]]
"#,
        )
        .unwrap();
        let p = load_policy(&path, Some("11B")).unwrap();
        assert_eq!(p.threshold, 0.03);
        assert_eq!(p.reason.as_deref(), Some("Münster copy"));
        assert_eq!(p.masks.len(), 2, "default masks apply to every screen");
        assert_eq!(p.masks[0], Mask { x: 0.0, y: 0.0, w: 0.1, h: 0.03 });
        assert_eq!(p.masks[1], Mask { x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
        let other = load_policy(&path, Some("00A")).unwrap();
        assert_eq!(other.threshold, 0.03);
        assert_eq!(other.masks.len(), 1, "screens without an exception get the default mask");
    }
}
