//! Project-level helpers: build the engine's `Open` request from a project's
//! `thesis.toml`, and render the first-page thumbnail to `.thesis/thumb.png`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use engine_protocol::{CompileResult, LocalPackage, OpenProject, PackageNamespace, Request, Response};
use tw_core::project::{MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult};

use crate::host::{EngineHost, HostError};

/// Thumbnail width (00B hero tile is 360 px wide; 2× for Retina).
pub const THUMBNAIL_WIDTH_PX: u32 = 720;

/// Default `sys.inputs` for previews/thumbnails (Issue 1 §6.1 hooks).
pub fn default_inputs() -> BTreeMap<String, String> {
    BTreeMap::from([("tw-mode".to_string(), "final".to_string())])
}

/// Typst import spec for a template version (`@tw/<id>:<x.y.z>`); the `+tw.N`
/// adapter revision is pinned in `thesis.toml` and mapped in [`open_for_project`].
pub use templates::tw_package_spec;

/// Build the `Open` request for a project folder.
///
/// - fonts: `font_dirs` (the installed `fonts-thesis` component), system fonts only if asked
/// - packages: `<components>/packages` cache, downloads allowed (allow-listed in the engine)
/// - `@tw/<id>:<x.y.z>` → `<components>/templates/<id>/<pinned version>/` from `thesis.toml`
pub fn open_for_project(
    project_root: &Path,
    components_dir: &Path,
    font_dirs: Vec<PathBuf>,
    system_fonts: bool,
    inputs: BTreeMap<String, String>,
) -> AppResult<OpenProject> {
    let manifest = Manifest::parse(&std::fs::read_to_string(project_root.join(MANIFEST_FILE))?)?;
    let templates_dir = components_dir.join("templates");
    let local_packages = vec![LocalPackage {
        spec: tw_package_spec(&manifest.template.id, &manifest.template.version),
        path: templates_dir.join(&manifest.template.id).join(&manifest.template.version),
    }];
    Ok(OpenProject {
        root: project_root.to_path_buf(),
        main: manifest.engine.main.clone(),
        inputs,
        font_dirs,
        system_fonts,
        package_cache: Some(components_dir.join("packages")),
        allow_package_downloads: true,
        local_packages,
        package_namespaces: vec![PackageNamespace { namespace: "tw".into(), dir: templates_dir }],
    })
}

/// Open + compile + render page 1 to `out` (PNG, atomic write). Returns the
/// compile result; no file is written when the document has errors and no
/// earlier successful build.
pub async fn render_thumbnail(
    host: &EngineHost,
    open: OpenProject,
    out: &Path,
    width_px: u32,
) -> AppResult<CompileResult> {
    host.call(Request::Open(open)).await?;
    let compiled = match host.call(Request::Compile { rev: 0 }).await? {
        Response::Compiled(c) => c,
        other => return Err(unexpected(other)),
    };
    if compiled.page_count == 0 {
        return Ok(compiled);
    }
    match host.call(Request::RenderThumbnail { page: 0, width_px }).await? {
        Response::Thumbnail { png, .. } => {
            tw_core::fsutil::write_atomic(out, &png)?;
            Ok(compiled)
        }
        other => Err(unexpected(other)),
    }
}

/// Render a project's first page to `templates::thumbnail_path(project_root)`
/// (`<project>/.thesis/thumb.png`, served by the projects slice via `twthumb://`).
pub async fn render_project_thumbnail(
    host: &EngineHost,
    project_root: &Path,
    components_dir: &Path,
    font_dirs: Vec<PathBuf>,
) -> AppResult<CompileResult> {
    let open = open_for_project(project_root, components_dir, font_dirs, false, default_inputs())?;
    let out = templates::thumbnail_path(project_root);
    render_thumbnail(host, open, &out, THUMBNAIL_WIDTH_PX).await
}

fn unexpected(r: Response) -> AppError {
    HostError::Engine(format!("unexpected engine response: {r:?}")).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_spec_strips_build_metadata() {
        assert_eq!(tw_package_spec("uni-ms-thesis", "0.1.0+tw.1"), "@tw/uni-ms-thesis:0.1.0");
        assert_eq!(tw_package_spec("plain-report", "1.0.0"), "@tw/plain-report:1.0.0");
    }
}
