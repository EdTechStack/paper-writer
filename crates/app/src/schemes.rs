//! Custom URI schemes (overview §6): `twthumb://` (project thumbnails, avatars),
//! `twpreview://` (live preview pages by content hash, Issue 2), `twfile://` (images/PDFs of
//! the open project for the Folder pane viewer, Issue 2b), `twpdf://` (paper page tiles,
//! Issue 3) and `twthumb://paper/<project-id>/<sha>` (paper thumbnails, Issue 3).
//!
//! macOS/Linux deliver `twthumb://project/<id>?h=<rev>`; Windows (WebView2) delivers
//! `http://twthumb.localhost/project/<id>?h=<rev>`. Both are accepted.

use std::path::PathBuf;
use tauri::http::{Request, Response, StatusCode};

use crate::state::AppState;

/// Custom asset schemes the app registers (and the UI addresses).
pub const SCHEMES: [&str; 4] = ["twthumb", "twfile", "twpdf", "twpreview"];

/// What a `twthumb://` URL points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbTarget {
    /// `twthumb://project/<id>?h=<rev>` → `<project>/.thesis/thumb.png`
    Project(String),
    /// `twthumb://avatar/<login>` → `<data>/avatars/<login>.png`
    Avatar(String),
    /// `twthumb://template/…` (owned by the templates registry) or unknown.
    Other(String, String),
}

pub fn parse_thumb(uri: &str) -> Option<ThumbTarget> {
    let url = url::Url::parse(uri).ok()?;
    let mut segments: Vec<String> = url.path_segments()?.filter(|s| !s.is_empty()).map(str::to_string).collect();
    let kind = match url.host_str() {
        Some(h) if h == "twthumb.localhost" || h == "localhost" => {
            if segments.is_empty() {
                return None;
            }
            segments.remove(0)
        }
        Some(h) => h.to_string(),
        None => return None,
    };
    let rest = segments.join("/");
    if rest.is_empty() {
        return None;
    }
    Some(match kind.as_str() {
        "project" => ThumbTarget::Project(rest),
        "avatar" => ThumbTarget::Avatar(rest),
        _ => ThumbTarget::Other(kind, rest),
    })
}

/// Resolve a thumbnail URL to a file on disk.
pub fn resolve_thumb(state: &AppState, uri: &str) -> Option<PathBuf> {
    match parse_thumb(uri)? {
        ThumbTarget::Project(id) => {
            let project = state.store.get_project(id.parse().ok()?).ok()??;
            Some(templates::thumbnail_path(&project.path))
        }
        ThumbTarget::Avatar(login) => Some(state.github.avatar_path(&login)),
        // `twthumb://template/<id>/<variant>` → the template's generated preview.
        // `twthumb://paper/<project-id>/<sha>` → first-page thumbnail (rendered on first request).
        ThumbTarget::Other(kind, rest) if kind == "paper" => crate::services::reader::resolve_paper_thumb(state, &rest),
        ThumbTarget::Other(kind, rest) if kind == "template" => {
            let (id, variant) = rest.split_once('/').unwrap_or((rest.as_str(), "default"));
            let bytes = templates::preview_bytes(&state.paths.components, id, Some(variant))?;
            let dir = state.paths.cache.join("template-previews");
            std::fs::create_dir_all(&dir).ok()?;
            let path = dir.join(format!("{id}-{variant}.png"));
            // An app update can bring a new picture: compare, never keep the old one.
            if std::fs::read(&path).ok().as_deref() != Some(&bytes[..]) {
                tw_core::fsutil::write_atomic(&path, &bytes).ok()?;
            }
            Some(path)
        }
        ThumbTarget::Other(..) => None,
    }
}

pub fn twthumb(state: &AppState, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri().to_string();
    let target = parse_thumb(&uri);
    let cache = match target {
        // Project thumbnails are addressed by revision (`?h=`), paper thumbnails by content hash: immutable.
        Some(ThumbTarget::Project(_)) => "public, max-age=31536000, immutable",
        Some(ThumbTarget::Other(ref k, _)) if k == "paper" => "public, max-age=31536000, immutable",
        _ => "no-cache",
    };
    match resolve_thumb(state, &uri).and_then(|p| std::fs::read(p).ok()) {
        Some(bytes) => Response::builder()
            .header("Content-Type", "image/png")
            .header("Cache-Control", cache)
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        None => not_found(),
    }
}

/// `twpdf://<project-id>/<sha>/<page>/<scale>/<tx>_<ty>.png` and
/// `twpdf://<project-id>/<sha>/<page>/low.png` (Issue 3; Windows: `http://twpdf.localhost/…`).
/// Tiles are immutable (content-addressed PDF): `Cache-Control: immutable`.
/// Owner: slice `pdf` (`services::reader::serve_pdf_uri`).
pub fn twpdf(state: &AppState, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri().to_string();
    match crate::services::reader::serve_pdf_uri(state, &uri) {
        Some(bytes) => Response::builder()
            .header("Content-Type", "image/png")
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        None => not_found(),
    }
}

/// What a `twpdf://` URL asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfTarget {
    pub project_id: tw_core::ProjectId,
    /// sha16 of the PDF (`library/pdf/<sha>.pdf`).
    pub sha: String,
    /// 0-based.
    pub page: u32,
    pub image: PdfImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfImage {
    /// `…/<page>/low.png` (whole page at `pdf::LOW_RES_SCALE`).
    Low,
    /// `…/<page>/<scale>/<x>_<y>.png`; `scale` = zoom × dpr × 100, rounded.
    Tile { scale: u32, x: u32, y: u32 },
}

pub fn parse_pdf(uri: &str) -> Option<PdfTarget> {
    let url = url::Url::parse(uri).ok()?;
    let mut segments: Vec<String> = url.path_segments()?.filter(|s| !s.is_empty()).map(str::to_string).collect();
    let project = match url.host_str() {
        Some(h) if h == "twpdf.localhost" || h == "localhost" => {
            if segments.is_empty() {
                return None;
            }
            segments.remove(0)
        }
        Some(h) => h.to_string(),
        None => return None,
    };
    let project_id = project.to_ascii_uppercase().parse().ok()?;
    let (sha, page, image) = match segments.as_slice() {
        [sha, page, low] if low == "low.png" => (sha, page, PdfImage::Low),
        [sha, page, scale, tile] => {
            let scale: f32 = scale.parse().ok()?;
            if !scale.is_finite() || !(pdf::MIN_SCALE..=pdf::MAX_SCALE).contains(&scale) {
                return None;
            }
            let (x, y) = tile.strip_suffix(".png")?.split_once('_')?;
            (
                sha,
                page,
                PdfImage::Tile { scale: (scale * 100.0).round() as u32, x: x.parse().ok()?, y: y.parse().ok()? },
            )
        }
        _ => return None,
    };
    let sha = sha.to_ascii_lowercase();
    if !pdf::is_sha16(&sha) {
        return None;
    }
    Some(PdfTarget { project_id, sha, page: page.parse().ok()?, image })
}

/// `twpreview://<project-id>/<page>.svg?h=<hash>` (Windows:
/// `http://twpreview.localhost/<project-id>/<page>.svg?h=<hash>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewTarget {
    pub project_id: tw_core::ProjectId,
    /// 0-based.
    pub page: u32,
    pub hash: u128,
    /// `.png` / `f=png`: raster instead of SVG (off-main-thread decode).
    pub png: bool,
}

pub fn parse_preview(uri: &str) -> Option<PreviewTarget> {
    let url = url::Url::parse(uri).ok()?;
    let mut segments: Vec<String> = url.path_segments()?.filter(|s| !s.is_empty()).map(str::to_string).collect();
    let project = match url.host_str() {
        Some(h) if h == "twpreview.localhost" || h == "localhost" => {
            if segments.is_empty() {
                return None;
            }
            segments.remove(0)
        }
        Some(h) => h.to_string(),
        None => return None,
    };
    let [file] = segments.as_slice() else { return None };
    let png = file.ends_with(".png") || url.query_pairs().any(|(k, v)| k == "f" && (v == "png" || v == "raster"));
    let page = file.strip_suffix(".svg").or_else(|| file.strip_suffix(".png")).unwrap_or(file).parse().ok()?;
    let hash = url.query_pairs().find(|(k, _)| k == "h").map(|(_, v)| v.to_string())?;
    if hash.len() != 32 {
        return None;
    }
    Some(PreviewTarget {
        project_id: project.to_ascii_uppercase().parse().ok()?,
        page,
        hash: crate::commands::engine::parse_hash_hex(&hash).ok()?,
        png,
    })
}

/// A rendered-diff page (Issue 4): `twpreview://<project-id>~diff~<base>~<target>/<page>.svg?h=<hash>`
/// (Windows: `http://twpreview.localhost/<key>/<page>.svg?h=<hash>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffPreviewTarget {
    /// Lowercase diff key (`RenderedDiffDto::key`).
    pub key: String,
    pub page: u32,
    pub hash: u128,
}

pub fn parse_diff_preview(uri: &str) -> Option<DiffPreviewTarget> {
    let url = url::Url::parse(uri).ok()?;
    let mut segments: Vec<String> = url.path_segments()?.filter(|s| !s.is_empty()).map(str::to_string).collect();
    let key = match url.host_str() {
        Some(h) if h == "twpreview.localhost" || h == "localhost" => {
            if segments.is_empty() {
                return None;
            }
            segments.remove(0)
        }
        Some(h) => h.to_string(),
        None => return None,
    };
    let key = key.to_ascii_lowercase();
    if !key.contains("~diff~") {
        return None;
    }
    let [file] = segments.as_slice() else { return None };
    let page = file.strip_suffix(".svg").or_else(|| file.strip_suffix(".png")).unwrap_or(file).parse().ok()?;
    let hash = url.query_pairs().find(|(k, _)| k == "h").map(|(_, v)| v.to_string())?;
    if hash.len() != 32 {
        return None;
    }
    Some(DiffPreviewTarget { key, page, hash: crate::commands::engine::parse_hash_hex(&hash).ok()? })
}

/// A New Project sample page: `twpreview://new-project/<page>.svg?h=<hash>&s=<px per pt>`
/// (Windows: `http://twpreview.localhost/new-project/…`). Returns hash and scale.
pub fn parse_new_project_preview(uri: &str) -> Option<(u128, f32)> {
    let url = url::Url::parse(uri).ok()?;
    let first = url.path_segments()?.next().unwrap_or_default().to_string();
    let host = url.host_str()?;
    let key = if host == "twpreview.localhost" || host == "localhost" { first.as_str() } else { host };
    if key != "new-project" {
        return None;
    }
    let query = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.to_string());
    let hash = query("h").filter(|h| h.len() == 32)?;
    let scale = query("s").and_then(|s| s.parse::<f32>().ok()).filter(|s| s.is_finite()).unwrap_or(2.0);
    Some((crate::commands::engine::parse_hash_hex(&hash).ok()?, scale.clamp(1.0, 6.0)))
}

/// Serve a preview page by content hash (immutable): app-side cache, else the
/// project's engine. A page whose hash no longer exists is a 404, never a
/// different (stale) image.
pub async fn twpreview(state: &AppState, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri().to_string();
    let page = if let Some(d) = parse_diff_preview(&uri) {
        crate::services::diff::page(state, &d.key, d.page, d.hash)
            .await
            .map(|p| crate::services::write::engine::RenderedPage { png: p.png, bytes: p.bytes })
    } else if let Some((hash, scale)) = parse_new_project_preview(&uri) {
        crate::services::new_project_preview::page(state, hash, scale).await
    } else {
        let Some(t) = parse_preview(&uri) else { return not_found() };
        let Some(session) = state.write.existing(t.project_id) else { return not_found() };
        session.rendered_page(t.page, t.hash, t.png).await
    };
    match page {
        Some(page) => Response::builder()
            .header("Content-Type", if page.png { "image/png" } else { "image/svg+xml" })
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .header("Access-Control-Allow-Origin", "*")
            .body(page.bytes.as_ref().clone())
            .unwrap_or_else(|_| not_found()),
        None => not_found(),
    }
}

/// `twfile://<project-id>/<path>` (Windows: `http://twfile.localhost/<project-id>/<path>`):
/// images and PDFs of an **open** project (one with a write session), read-only,
/// for the Folder pane's viewer (Issue 2b §B4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTarget {
    pub project_id: tw_core::ProjectId,
    /// Project-relative, `/`-separated, percent-decoded.
    pub path: String,
}

pub fn parse_file(uri: &str) -> Option<FileTarget> {
    let url = url::Url::parse(uri).ok()?;
    let mut segments: Vec<String> =
        url.path_segments()?.filter(|s| !s.is_empty()).map(percent_decode).collect::<Option<Vec<_>>>()?;
    let project = match url.host_str() {
        Some(h) if h == "twfile.localhost" || h == "localhost" => {
            if segments.is_empty() {
                return None;
            }
            segments.remove(0)
        }
        Some(h) => h.to_string(),
        None => return None,
    };
    if segments.is_empty() || segments.iter().any(|s| s.contains('/') || s.contains('\\')) {
        return None;
    }
    Some(FileTarget { project_id: project.to_ascii_uppercase().parse().ok()?, path: segments.join("/") })
}

fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Content type of a file `twfile://` may serve (`None` = refused).
pub fn file_content_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "heic" => "image/heic",
        "pdf" => "application/pdf",
        _ => return None,
    })
}

/// Serve an image/PDF of an open project. The path must stay inside the
/// project root (no `..`, no hidden segments, symlinks resolved).
pub fn twfile(state: &AppState, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri().to_string();
    let Some(t) = parse_file(&uri) else { return not_found() };
    let Some(content_type) = file_content_type(&t.path) else { return not_found() };
    let Some(session) = state.write.existing(t.project_id) else { return not_found() };
    let Ok(abs) = crate::services::files::resolve(session.root(), &t.path) else { return not_found() };
    // Final check on the real path (the file itself may be a symlink).
    let (Ok(real), Ok(root)) = (dunce::canonicalize(&abs), dunce::canonicalize(session.root())) else {
        return not_found();
    };
    if !real.starts_with(&root) || !real.is_file() {
        return not_found();
    }
    match std::fs::read(&real) {
        Ok(bytes) => Response::builder()
            .header("Content-Type", content_type)
            .header("Cache-Control", "no-cache")
            .header("X-Content-Type-Options", "nosniff")
            // SVGs shown in a frame must not run scripts.
            .header("Content-Security-Policy", "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'")
            .body(bytes)
            .unwrap_or_else(|_| not_found()),
        Err(_) => not_found(),
    }
}

fn not_found() -> Response<Vec<u8>> {
    let mut r = Response::new(Vec::new());
    *r.status_mut() = StatusCode::NOT_FOUND;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_url_forms() {
        let id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1";
        assert_eq!(parse_thumb(&format!("twthumb://project/{id}?h=abc")), Some(ThumbTarget::Project(id.into())));
        assert_eq!(
            parse_thumb(&format!("http://twthumb.localhost/project/{id}?h=abc")),
            Some(ThumbTarget::Project(id.into()))
        );
        assert_eq!(parse_thumb("twthumb://avatar/lenahoffmann"), Some(ThumbTarget::Avatar("lenahoffmann".into())));
        assert_eq!(
            parse_thumb("twthumb://template/uni-ms-thesis/master"),
            Some(ThumbTarget::Other("template".into(), "uni-ms-thesis/master".into()))
        );
        assert_eq!(parse_thumb("twthumb://project/"), None);
        assert_eq!(parse_thumb("garbage"), None);
    }

    #[test]
    fn parses_pdf_urls() {
        let id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1";
        let sha = "3f9a1c00e2aa0b11";
        let tile = |scale, x, y| PdfImage::Tile { scale, x, y };
        let want = |page, image| Some(PdfTarget { project_id: id.parse().unwrap(), sha: sha.into(), page, image });
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/3/2.20/1_0.png")), want(3, tile(220, 1, 0)));
        assert_eq!(parse_pdf(&format!("twpdf://{}/{sha}/3/2.2/1_0.png", id.to_lowercase())), want(3, tile(220, 1, 0)));
        assert_eq!(parse_pdf(&format!("http://twpdf.localhost/{id}/{sha}/0/low.png")), want(0, PdfImage::Low));
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/0/low.png")), want(0, PdfImage::Low));
        assert_eq!(parse_pdf(&format!("twpdf://{id}/../../etc/0/low.png")), None);
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/x/low.png")), None);
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/0/0/0_0.png")), None, "scale 0");
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/0/NaN/0_0.png")), None);
        assert_eq!(parse_pdf(&format!("twpdf://{id}/{sha}/0/1.00/0-0.png")), None);
        assert_eq!(parse_pdf(&format!("twpdf://nope/{sha}/0/low.png")), None);
        assert_eq!(
            parse_thumb(&format!("twthumb://paper/{id}/{sha}")),
            Some(ThumbTarget::Other("paper".into(), format!("{id}/{sha}")))
        );
    }

    #[test]
    fn parses_preview_urls() {
        let id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1";
        let hash = "000000000000000000000000000000ff";
        let want = Some(PreviewTarget { project_id: id.parse().unwrap(), page: 3, hash: 255, png: false });
        assert_eq!(parse_preview(&format!("twpreview://{id}/3.svg?h={hash}")), want);
        assert_eq!(parse_preview(&format!("twpreview://{}/3.svg?h={hash}", id.to_lowercase())), want);
        assert_eq!(parse_preview(&format!("http://twpreview.localhost/{id}/3.svg?h={hash}")), want);
        // Pane pages ask for the raster rendering (decode off the main thread).
        let raster = Some(PreviewTarget { png: true, ..want.clone().unwrap() });
        assert_eq!(parse_preview(&format!("twpreview://{id}/3.png?h={hash}")), raster);
        assert_eq!(parse_preview(&format!("twpreview://{id}/3.svg?h={hash}&f=png")), raster);
        assert_eq!(parse_preview(&format!("twpreview://{id}/3.svg")), None, "hash required");
        assert_eq!(parse_preview(&format!("twpreview://{id}/x.svg?h={hash}")), None);
        assert_eq!(parse_preview(&format!("twpreview://{id}/3.svg?h=zz")), None);
        assert_eq!(parse_preview("twpreview://not-an-id/0.svg?h=000000000000000000000000000000ff"), None);
    }

    #[test]
    fn parses_new_project_preview_urls() {
        let hash = "000000000000000000000000000000ff";
        assert_eq!(parse_new_project_preview(&format!("twpreview://new-project/3.svg?h={hash}&s=4")), Some((255, 4.0)));
        assert_eq!(
            parse_new_project_preview(&format!("http://twpreview.localhost/new-project/3.svg?h={hash}")),
            Some((255, 2.0))
        );
        assert_eq!(
            parse_new_project_preview(&format!("twpreview://new-project/3.svg?h={hash}&s=900")),
            Some((255, 6.0))
        );
        assert_eq!(parse_new_project_preview("twpreview://new-project/3.svg?h=ff"), None);
        assert_eq!(parse_new_project_preview(&format!("twpreview://01JC8ZK6Q3MZ2T5YH0A1B2C3D1/3.svg?h={hash}")), None);
    }

    #[test]
    fn parses_diff_preview_urls() {
        let key = "01jc8zk6q3mz2t5yh0a1b2c3d1~diff~8f2c0a1b2c~now-0a1b2c3d";
        let hash = "000000000000000000000000000000ff";
        let want = Some(DiffPreviewTarget { key: key.into(), page: 22, hash: 255 });
        assert_eq!(parse_diff_preview(&format!("twpreview://{key}/22.svg?h={hash}")), want);
        assert_eq!(parse_diff_preview(&format!("http://twpreview.localhost/{key}/22.svg?h={hash}")), want);
        assert_eq!(parse_diff_preview(&format!("twpreview://{}/22.svg?h={hash}", key.to_uppercase())), want);
        // Plain preview URLs are not diff URLs (and vice versa).
        assert_eq!(parse_diff_preview(&format!("twpreview://01JC8ZK6Q3MZ2T5YH0A1B2C3D1/3.svg?h={hash}")), None);
        assert_eq!(parse_preview(&format!("twpreview://{key}/22.svg?h={hash}")), None);
    }

    #[test]
    fn parses_file_urls_and_refuses_escapes() {
        let id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1";
        let want = |p: &str| Some(FileTarget { project_id: id.parse().unwrap(), path: p.into() });
        assert_eq!(parse_file(&format!("twfile://{id}/figures/plot.png")), want("figures/plot.png"));
        assert_eq!(parse_file(&format!("twfile://{}/figures/plot.png", id.to_lowercase())), want("figures/plot.png"));
        assert_eq!(parse_file(&format!("http://twfile.localhost/{id}/figures/plot.png")), want("figures/plot.png"));
        assert_eq!(parse_file(&format!("twfile://{id}/figures/My%20Plot.png")), want("figures/My Plot.png"));
        // `..` is normalised away by the URL parser; encoded slashes are refused.
        assert_eq!(parse_file(&format!("twfile://{id}/../secret.png")), want("secret.png"));
        assert_eq!(parse_file(&format!("twfile://{id}/a%2F..%2F..%2Fx.png")), None);
        assert_eq!(parse_file(&format!("twfile://{id}/")), None);
        assert_eq!(parse_file("twfile://nope/a.png"), None);
        assert_eq!(file_content_type("a/b.PDF"), Some("application/pdf"));
        assert_eq!(file_content_type("main.typ"), None);
    }
}
