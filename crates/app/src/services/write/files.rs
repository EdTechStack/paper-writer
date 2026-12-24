//! Project files for the Manuscript view: listing, "New file…", "Add figure…",
//! and `.thesis/ui.json` (the UI's opaque state blob, one-time hints, the
//! preview window's frame; layout in [`UiFile`]).

use std::path::{Path, PathBuf};

use tw_core::project::Manifest;
use tw_core::{AppError, AppResult, ProjectId};

use super::WriteSession;
use super::store::check_rel_path;
use crate::commands::write::{FigureInsert, FileKind, ProjectFile};
use crate::state::AppState;

/// Folders never listed (VCS, app state, build output, dependencies).
const SKIP_DIRS: &[&str] = &[".git", ".thesis", "exports", "node_modules", "target"];

pub fn ui_state_path(root: &Path) -> PathBuf {
    root.join(".thesis").join("ui.json")
}

/// `.thesis/ui.json` (overview §5.2). Issue 2 stored the UI's opaque blob as the
/// whole file; since Issue 2b the file is this envelope (marker `thesis_ui: 2`):
///
/// ```json
/// { "thesis_ui": 2, "ui_state": "<opaque blob from write_ui_state_set>",
///   "hints": ["preview-select"],
///   "preview_window": { "x": 1480, "y": 60, "width": 720, "height": 900, "zoom": null } }
/// ```
///
/// A file without the marker is a legacy Issue 2 blob and becomes `ui_state` on
/// the next write. Every read-modify-write goes through [`update_ui_file`] (one
/// process-wide lock), so the main window's blob, hints and the preview window's
/// frame never clobber each other.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UiFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_state: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_window: Option<crate::commands::files::PreviewWindowState>,
    /// Issue 3: the Notes window's frame (03D; `zoom` unused).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_window: Option<crate::commands::files::PreviewWindowState>,
}

const UI_FILE_MARKER: &str = "thesis_ui";
const UI_FILE_VERSION: u64 = 2;

static UI_FILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl UiFile {
    pub fn parse(text: &str) -> UiFile {
        if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text)
            && map.get(UI_FILE_MARKER).and_then(serde_json::Value::as_u64) == Some(UI_FILE_VERSION)
        {
            return serde_json::from_value(serde_json::Value::Object(map)).unwrap_or_default();
        }
        // Legacy (Issue 2): the whole file is the UI's blob.
        UiFile { ui_state: (!text.trim().is_empty()).then(|| text.to_string()), ..Default::default() }
    }

    pub fn to_json(&self) -> String {
        let mut v = serde_json::to_value(self).unwrap_or_else(|_| serde_json::json!({}));
        if let serde_json::Value::Object(map) = &mut v {
            map.insert(UI_FILE_MARKER.into(), UI_FILE_VERSION.into());
        }
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }
}

pub fn read_ui_file(root: &Path) -> UiFile {
    let _g = UI_FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::read_to_string(ui_state_path(root)).map(|t| UiFile::parse(&t)).unwrap_or_default()
}

/// Read-modify-write `.thesis/ui.json` under the process-wide lock.
pub fn update_ui_file<T>(root: &Path, f: impl FnOnce(&mut UiFile) -> T) -> AppResult<T> {
    let _g = UI_FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = ui_state_path(root);
    let mut file = std::fs::read_to_string(&path).map(|t| UiFile::parse(&t)).unwrap_or_default();
    let before = file.clone();
    let out = f(&mut file);
    if file != before {
        tw_core::fsutil::write_atomic(&path, file.to_json().as_bytes())?;
    }
    Ok(out)
}

/// All project files (relative, `/`-separated, sorted), skipping hidden/build dirs.
pub fn walk_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && name != ".gitignore" {
                continue;
            }
            let path = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) {
                    stack.push(path);
                }
            } else if ft.is_file()
                && let Ok(rel) = path.strip_prefix(root)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

pub fn file_kind(path: &str) -> FileKind {
    if doc_tools::Lang::is_prose_path(path) {
        return FileKind::Typ;
    }
    match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "bib" => FileKind::Bib,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "pdf" => FileKind::Image,
        _ => FileKind::Other,
    }
}

pub fn project_files(session: &WriteSession, manifest: &Manifest) -> Vec<ProjectFile> {
    let mut files: Vec<ProjectFile> = walk_files(session.root())
        .into_iter()
        .map(|path| ProjectFile {
            kind: file_kind(&path),
            chapter: manifest.outline.chapters.iter().any(|c| c.file == path),
            path,
        })
        .collect();
    // Entry file first, then chapters in outline order, then the rest.
    let rank = |f: &ProjectFile| -> (u8, usize) {
        if f.path == manifest.engine.main {
            (0, 0)
        } else if let Some(i) = manifest.outline.chapters.iter().position(|c| c.file == f.path) {
            (1, i)
        } else {
            (2, 0)
        }
    };
    files.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.path.cmp(&b.path)));
    files
}

pub async fn set_ui_state(state: &AppState, project_id: ProjectId, ui_state: String) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    update_ui_file(session.root(), |f| f.ui_state = Some(ui_state))?;
    Ok(())
}

pub async fn list_files(state: &AppState, project_id: ProjectId) -> AppResult<Vec<ProjectFile>> {
    let session = state.write.get(state, project_id)?;
    Ok(project_files(&session, &session.manifest()?))
}

pub async fn doc_create_file(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    content: Option<String>,
) -> AppResult<ProjectFile> {
    check_rel_path(path)?;
    if path.split('/').next().is_some_and(|first| first.starts_with('.') || first == "exports") {
        return Err(AppError::invalid("Files can't be created there"));
    }
    let session = state.write.get(state, project_id)?;
    tw_core::names::check_new(session.root(), path)?;
    let abs = session.abs(path);
    if abs.exists() {
        return Err(AppError::conflict("A file with this name already exists").with_detail(path.to_string()));
    }
    tw_core::fsutil::write_atomic(&abs, content.unwrap_or_default().as_bytes())?;
    let chapter = session.manifest().map(|m| m.outline.chapters.iter().any(|c| c.file == path)).unwrap_or(false);
    Ok(ProjectFile { path: path.to_string(), kind: file_kind(path), chapter })
}

/// Copy an image into `figures/` (unique name) and return the snippet.
pub async fn doc_add_figure(state: &AppState, project_id: ProjectId, source: &str) -> AppResult<FigureInsert> {
    let session = state.write.get(state, project_id)?;
    let src = PathBuf::from(source);
    if !src.is_file() {
        return Err(AppError::not_found("Image not found").with_detail(source.to_string()));
    }
    let rel = add_figure(session.root(), &src)?;
    let lang = session
        .manifest()
        .map(|m| doc_tools::Lang::of_path(&m.engine.main).unwrap_or(doc_tools::Lang::Typst))
        .unwrap_or(doc_tools::Lang::Typst);
    Ok(FigureInsert { snippet: figure_snippet(lang, &rel), path: rel })
}

/// The figure block of the project's language. Typst uses a root-relative
/// `/figures/x.png` (works from any chapter); LaTeX a normal `figure`.
pub fn figure_snippet(lang: doc_tools::Lang, rel: &str) -> String {
    match lang {
        doc_tools::Lang::Typst => format!("#figure(image(\"/{rel}\"), caption: [])"),
        doc_tools::Lang::Latex => {
            let stem = rel.rsplit('/').next().unwrap_or(rel);
            let stem = stem.split_once('.').map(|(s, _)| s).unwrap_or(stem);
            let label = tw_core::project::fs::folder_slug(stem, "figure");
            format!(
                "\\begin{{figure}}[htbp]\n  \\centering\n  \\includegraphics[width=\\linewidth]{{{rel}}}\n  \\caption{{}}\n  \\label{{fig:{label}}}\n\\end{{figure}}"
            )
        }
    }
}

pub fn add_figure(root: &Path, src: &Path) -> AppResult<String> {
    if file_kind(&src.to_string_lossy()) != FileKind::Image {
        return Err(AppError::invalid("Choose a PNG, JPEG, GIF, SVG, WebP or PDF image"));
    }
    let dir = root.join("figures");
    std::fs::create_dir_all(&dir)?;
    // Already inside figures/: reuse it.
    if let (Ok(src_c), Ok(dir_c)) = (dunce::canonicalize(src), dunce::canonicalize(&dir))
        && let Ok(rel) = src_c.strip_prefix(&dir_c)
    {
        return Ok(format!("figures/{}", rel.to_string_lossy().replace('\\', "/")));
    }
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("figure");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("png").to_ascii_lowercase();
    let base = tw_core::project::fs::folder_slug(stem, "figure");
    let mut name = format!("{base}.{ext}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{base}-{n}.{ext}");
        n += 1;
    }
    std::fs::copy(src, dir.join(&name))?;
    Ok(format!("figures/{name}"))
}

/// `doc_replace_text` (Issue 3 shared research actions): replace UTF-16 `from..to` of
/// `path` (both `None` = append at the end; `to: None` = insert at `from`) with `text`
/// through the `DocumentStore` (journal, save, compile, `doc://patched` → one undoable
/// transaction in open editors). Opens the file in the store if needed.
pub async fn doc_replace_text(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    from: Option<u32>,
    to: Option<u32>,
    text: &str,
) -> AppResult<crate::commands::write::TextReplaced> {
    use super::store::{ByteEdit, str_byte_to_utf16, str_line_col, str_utf16_to_byte};
    check_rel_path(path)?;
    let session = state.write.get(state, project_id)?;
    let before = session.open_doc(path).await?.text;
    let end16 = str_byte_to_utf16(&before, before.len());
    let from16 = from.unwrap_or(end16).min(end16);
    let to16 = to.unwrap_or(from16).clamp(from16, end16);
    let bad = || AppError::invalid("Position is outside the file");
    let start = str_utf16_to_byte(&before, from16).ok_or_else(bad)?;
    let end = str_utf16_to_byte(&before, to16).ok_or_else(bad)?;
    let rev = session
        .apply_edits(path, vec![ByteEdit { range: start..end, text: text.to_string() }], super::EditOrigin::Research)
        .await?;
    let (line, _) = str_line_col(&before, start);
    Ok(crate::commands::write::TextReplaced {
        path: path.to_string(),
        from: from16,
        to: from16 + text.encode_utf16().count() as u32,
        line,
        rev,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_and_classifies() {
        let t = tempfile::tempdir().unwrap();
        for f in [
            "main.typ",
            "refs.bib",
            "chapters/01.typ",
            "figures/a.png",
            ".thesis/ui.json",
            ".git/HEAD",
            "exports/x.pdf",
        ] {
            let p = t.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        assert_eq!(walk_files(t.path()), ["chapters/01.typ", "figures/a.png", "main.typ", "refs.bib"]);
        assert_eq!(file_kind("figures/a.PNG"), FileKind::Image);
        assert_eq!(file_kind("refs.bib"), FileKind::Bib);
    }

    #[test]
    fn ui_file_keeps_legacy_blob_and_sections() {
        let t = tempfile::tempdir().unwrap();
        let path = ui_state_path(t.path());
        let legacy = r#"{"tabs":["main.typ"],"split":0.5}"#;
        // Issue 2 layout: the whole file is the UI's blob.
        tw_core::fsutil::write_atomic(&path, legacy.as_bytes()).unwrap();
        assert_eq!(read_ui_file(t.path()).ui_state.as_deref(), Some(legacy));
        update_ui_file(t.path(), |f| f.hints.push("preview-select".into())).unwrap();
        let f = read_ui_file(t.path());
        assert_eq!(f.ui_state.as_deref(), Some(legacy), "blob survives");
        assert_eq!(f.hints, ["preview-select"]);
        // The blob setter doesn't clobber hints.
        update_ui_file(t.path(), |f| f.ui_state = Some(r#"{"split":0.4}"#.into())).unwrap();
        let f = read_ui_file(t.path());
        assert_eq!(f.hints, ["preview-select"]);
        assert_eq!(f.ui_state.as_deref(), Some(r#"{"split":0.4}"#));
        assert!(std::fs::read_to_string(&path).unwrap().contains(r#""thesis_ui": 2"#));
        // A legacy blob that happens to have a `hints` key stays a blob.
        assert!(UiFile::parse(r#"{"hints":["x"]}"#).hints.is_empty());
        assert_eq!(UiFile::parse("").ui_state, None);
    }

    #[test]
    fn adds_figures_with_unique_names() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("My Plot.PNG");
        std::fs::write(&src, "png").unwrap();
        let root = t.path().join("p");
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(add_figure(&root, &src).unwrap(), "figures/my-plot.png");
        assert_eq!(add_figure(&root, &src).unwrap(), "figures/my-plot-2.png");
        assert_eq!(
            figure_snippet(doc_tools::Lang::Typst, "figures/my-plot.png"),
            "#figure(image(\"/figures/my-plot.png\"), caption: [])"
        );
        let latex = figure_snippet(doc_tools::Lang::Latex, "figures/my-plot.png");
        assert!(
            latex.contains("\\begin{figure}[htbp]")
                && latex.contains("\\includegraphics[width=\\linewidth]{figures/my-plot.png}"),
            "{latex}"
        );
        assert!(latex.contains("\\caption{}") && latex.contains("\\label{fig:my-plot}"), "{latex}");
        assert!(add_figure(&root, &t.path().join("x.txt")).is_err());
    }
}
