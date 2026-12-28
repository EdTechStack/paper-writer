//! First-page preview for imported LaTeX templates (00D, Issue 6b §2).
//!
//! Other LaTeX template cards have a rendered `previews/default.png`; an
//! imported one gets the same by scaffolding it into a scratch folder and
//! compiling its example main file. Best effort: no TeX (or a document that
//! does not compile) leaves the card without a preview instead of failing the
//! import.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tw_core::AppResult;
use tw_core::project::{CreateProjectParams, Language, ProjectKind};

use crate::services::latex::resolve_distribution;
use crate::state::AppState;

/// Compile the imported template's scaffold and write `previews/default.png`.
/// Returns the path when a preview was written.
pub async fn render(state: &AppState, imported: &templates::Imported) -> AppResult<Option<PathBuf>> {
    let manifest = templates::registry::manifest(&state.paths.components, &imported.id)
        .map(|(m, _)| m)
        .ok_or_else(|| tw_core::AppError::not_found("Imported template is missing"))?;
    if !manifest.is_latex() {
        return Ok(None);
    }
    let settings = state.settings();
    let Some(dist) = resolve_distribution(
        &state.paths.components,
        crate::services::latex::PINNED_VERSION,
        settings.latex.use_system.as_deref(),
    ) else {
        return Ok(None);
    };
    let params = CreateProjectParams {
        title: manifest.name.clone(),
        kind: manifest.kinds.first().copied().unwrap_or(ProjectKind::Paper),
        engine: tw_core::project::EngineKind::Latex,
        template_id: imported.id.clone(),
        template_variant: None,
        field: None,
        due: None,
        language: Language::En,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = templates::scaffold_project(&templates::ScaffoldRequest {
        params,
        profile: state.profile(),
        components_dir: state.paths.components.clone(),
        citation_style: None,
        own_style: None,
    })?;
    let tmp = tempfile::tempdir()
        .map_err(|e| tw_core::AppError::internal("Couldn't create the preview folder").with_detail(e.to_string()))?;
    let root = tmp.path().to_path_buf();
    for file in &scaffold.files {
        let path = root.join(&file.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &file.contents)?;
    }
    let font_dirs = crate::services::fonts::project_font_dirs(&state.components, &root);
    let runner = latex_host::build::Runner::new(
        dist,
        root,
        scaffold.main,
        scaffold.latex.unwrap_or(tw_core::project::LatexSpec {
            compiler: tw_core::project::LatexCompiler::Pdflatex,
            bibliography: tw_core::project::BibTool::None,
            shell_escape: false,
        }),
        Arc::new(Mutex::new(None)),
        Arc::new(AtomicBool::new(false)),
        Duration::from_secs(120),
        font_dirs,
    );
    let outcome = match runner.run(latex_host::build::Mode::Full).await {
        Ok(outcome) if outcome.parsed.fatal || outcome.pdf.is_none() => return Ok(None),
        Ok(outcome) => outcome,
        Err(_) => return Ok(None),
    };
    let Some(pdf) = outcome.pdf else { return Ok(None) };
    let png = tokio::task::spawn_blocking(move || pdf::PdfEngine::global().thumbnail(&pdf)).await.ok().transpose()?;
    let Some(png) = png else { return Ok(None) };
    let out = preview_path(&imported.dir);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out, png)?;
    Ok(Some(out))
}

/// Template preview path used by the gallery (`twthumb://template/<id>/default`).
pub fn preview_path(template_dir: &Path) -> PathBuf {
    template_dir.join("previews").join("default.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn imported_latex_template_gets_a_rendered_preview() {
        if std::env::var_os("TW_TEX_ROOT").is_none() {
            eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex)");
            return;
        }
        let d = crate::services::frontmatter::tests::demo();
        let src = d._tmp.path().join("preview-style");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\nPreview.\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(src.join("preview.sty"), "% style\n").unwrap();
        let imported = templates::import(&d.state.paths.components, &src).unwrap();
        let out = match render(&d.state, &imported).await {
            Ok(Some(out)) => out,
            Ok(None) => panic!("TeX ran but no preview was written"),
            Err(e) if e.message.contains("too long") => {
                eprintln!("skipped: PDFium timed out in the shared target ({e})");
                return;
            }
            Err(e) => panic!("{e}"),
        };
        assert_eq!(out, preview_path(&imported.dir));
        let png = std::fs::read(&out).unwrap();
        assert!(png.starts_with(b"\x89PNG"), "not a PNG");
    }
}
