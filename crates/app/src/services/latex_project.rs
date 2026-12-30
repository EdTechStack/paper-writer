//! Per-project LaTeX settings (Document Settings › Compiler, Issue 6 §4).
//! Owned by the `write-latex` slice.

use std::path::Path;

use tw_core::project::{EngineKind, LatexSpec, MANIFEST_FILE, Manifest, read_manifest};
use tw_core::{AppError, AppResult, ProjectId, fsutil};

use crate::commands::frontmatter::FrontMatterForm;
use crate::state::AppState;

/// Write `[engine.latex]` + the pinned TeX version. Refused for foreign
/// (read-only) LaTeX folders, so adopting stays a 6b flow.
pub(crate) fn write_compiler(root: &Path, spec: LatexSpec, version: &str) -> AppResult<Manifest> {
    if version != tw_core::project::TEX_SYSTEM_VERSION && !version.starts_with("tex-") {
        return Err(AppError::invalid("Unknown TeX Live version").with_detail(version.to_string()));
    }
    let mut manifest = read_manifest(root)?;
    if manifest.engine.kind != EngineKind::Latex || manifest.engine.latex.is_none() {
        return Err(AppError::invalid("This LaTeX project is read-only; its compiler is set by its own files"));
    }
    manifest.engine.latex = Some(spec);
    manifest.engine.version = version.to_string();
    fsutil::write_toml_atomic_backup(&root.join(MANIFEST_FILE), &manifest)?;
    Ok(manifest)
}

/// `frontmatter_set_compiler`: save, restart the project's LaTeX host, return the form.
pub async fn set_compiler(
    state: &AppState,
    project_id: ProjectId,
    spec: LatexSpec,
    version: String,
) -> AppResult<FrontMatterForm> {
    let session = state.write.get(state, project_id)?;
    write_compiler(session.root(), spec, &version)?;
    // The registry caches engine + version (project cards, Settings › LaTeX).
    state.store.reindex_and_upsert(session.root())?;
    state.projects_changed();
    // A running host kept the old compiler/version in its config: stop it first.
    session.stop_engine().await;
    if let Err(e) = session.compile_now().await {
        tracing::warn!(error = %e, "compiler restart failed");
    }
    crate::services::frontmatter::get(state, project_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::{BibTool, CreateProjectParams, Language, LatexCompiler, Project, ProjectFiles, ProjectKind};

    fn project() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let params = CreateProjectParams {
            title: "LaTeX".into(),
            kind: ProjectKind::Paper,
            engine: EngineKind::Latex,
            template_id: "latex-thesis".into(),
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
        let files = ProjectFiles {
            files: vec![(
                "main.tex".into(),
                b"\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n".to_vec(),
            )],
            chapters: vec![],
            template_version: "1".into(),
            engine_version: "tex-2026".into(),
            main: "main.tex".into(),
            latex: Some(LatexSpec {
                compiler: LatexCompiler::Lualatex,
                bibliography: BibTool::Biber,
                shell_escape: false,
            }),
        };
        let p = Project::create(&params, files, tmp.path(), chrono::Utc::now()).unwrap();
        (tmp, p.root)
    }

    #[test]
    fn writes_the_compiler_and_version() {
        let (_t, root) = project();
        let spec = LatexSpec { compiler: LatexCompiler::Xelatex, bibliography: BibTool::Bibtex, shell_escape: true };
        let m = write_compiler(&root, spec, "system").unwrap();
        assert_eq!(m.engine.latex, Some(spec));
        assert_eq!(m.engine.version, "system");
        let disk = read_manifest(&root).unwrap();
        assert_eq!(disk.engine.latex, Some(spec));
    }

    #[test]
    fn refuses_foreign_latex_and_unknown_versions() {
        let (_t, root) = project();
        let mut m = read_manifest(&root).unwrap();
        m.engine.latex = None;
        fsutil::write_toml_atomic_backup(&root.join(MANIFEST_FILE), &m).unwrap();
        let spec = LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::None, shell_escape: false };
        let e = write_compiler(&root, spec, "tex-2026").unwrap_err();
        assert_eq!(e.kind, tw_core::ErrorKind::Invalid);
        assert!(e.message.contains("read-only"), "{e}");
    }

    #[test]
    fn rejects_a_bogus_version() {
        let (_t, root) = project();
        let spec = LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::None, shell_escape: false };
        assert!(write_compiler(&root, spec, "TeX 2026").is_err());
        assert_eq!(read_manifest(&root).unwrap().engine.version, "tex-2026");
    }
}
