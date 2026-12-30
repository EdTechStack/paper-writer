//! Issue 6b: adopt an existing LaTeX folder in place (`06b-agent-brief.md`, slice `adopt`).
//! Detection lives in `latex-tools::detect`; this module writes `thesis.toml`, starts
//! history, imports `.bib` entries and registers the folder.

use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use latex_tools::detect as tex;
use tw_core::{
    AppError, AppResult, ProjectId, fsutil,
    project::{
        BibTool, Chapter, EngineKind, EngineSpec, Language, LatexCompiler, LatexSpec, MANIFEST_FILE, Manifest, Outline,
        ProjectKind, ProjectStatus, ProjectSummary, TEX_SYSTEM_VERSION, TemplateRef, VcsConfig, read_manifest,
    },
};

use crate::commands::adopt::{AdoptDetection, AdoptParams, CompilerReason};
use crate::services::blocking;
use crate::state::AppState;

/// Detect main file, compiler, bibliography tool and chapters of a LaTeX folder.
pub async fn detect(state: &AppState, path: PathBuf) -> AppResult<Option<AdoptDetection>> {
    let mut found = match detect_folder(path).await? {
        Some(found) => found,
        None => return Ok(None),
    };
    found.registered = registered_project(state, Path::new(&found.path));
    Ok(Some(found))
}

/// State-free detection (also used by `services::overleaf` after unpacking/cloning).
pub async fn detect_folder(path: PathBuf) -> AppResult<Option<AdoptDetection>> {
    let root = match dunce::canonicalize(&path) {
        Ok(root) if root.is_dir() => root,
        _ => return Ok(None),
    };
    // A folder with `[engine.latex]` is already set up; Typst folders are not ours here.
    // A foreign LaTeX `thesis.toml` (kind = latex, no `[engine.latex]`) still needs setup.
    if root.join(MANIFEST_FILE).is_file() {
        let Ok(manifest) = read_manifest(&root) else { return Ok(None) };
        if manifest.engine.kind != EngineKind::Latex || manifest.engine.latex.is_some() {
            return Ok(None);
        }
    }
    let Some(found) = tex::detect(&root) else { return Ok(None) };
    Ok(Some(dto(&root, found)))
}

/// Detection for a fresh copy (Overleaf zip/git): like [`detect_folder`], but a copy of a
/// project this app made (its source zip carries `thesis.toml` with `[engine.latex]`) is
/// offered too, prefilled from that manifest. `apply` gives the copy its own id.
pub async fn detect_imported(path: PathBuf) -> AppResult<Option<AdoptDetection>> {
    let root = match dunce::canonicalize(&path) {
        Ok(root) if root.is_dir() => root,
        _ => return Ok(None),
    };
    let manifest = read_manifest(&root).ok().filter(|m| m.engine.kind == EngineKind::Latex);
    let Some(manifest) = manifest.filter(|m| m.engine.latex.is_some()) else { return detect_folder(root).await };
    let Some(found) = tex::detect(&root) else { return Ok(None) };
    let mut dto = dto(&root, found);
    if let Some(spec) = manifest.engine.latex {
        dto.compiler = spec.compiler;
        dto.bibliography = spec.bibliography;
    }
    if dto.main_candidates.contains(&manifest.engine.main) {
        dto.main = Some(manifest.engine.main.clone());
    }
    dto.title = manifest.title;
    dto.kind = manifest.kind;
    Ok(Some(dto))
}

/// The registry row for `path`, tolerating `/var` vs `/private/var` differences.
fn registered_project(state: &AppState, path: &Path) -> Option<ProjectId> {
    if let Ok(Some(project)) = state.store.project_by_path(path) {
        return Some(project.id);
    }
    state
        .store
        .all_projects()
        .ok()?
        .into_iter()
        .find(|p| dunce::canonicalize(&p.path).ok().as_deref() == Some(path))
        .map(|p| p.id)
}

fn dto(root: &Path, found: tex::Detection) -> AdoptDetection {
    AdoptDetection {
        path: root.display().to_string(),
        path_display: tw_core::paths::display(root),
        registered: None,
        title: found.title,
        kind: match found.kind {
            tex::Kind::Thesis => ProjectKind::MastersThesis,
            tex::Kind::Paper => ProjectKind::Paper,
        },
        main_candidates: found.main_candidates,
        main: found.main,
        compiler: match found.compiler {
            tex::Compiler::Pdflatex => LatexCompiler::Pdflatex,
            tex::Compiler::Xelatex => LatexCompiler::Xelatex,
            tex::Compiler::Lualatex => LatexCompiler::Lualatex,
        },
        compiler_reason: match found.compiler_reason {
            tex::CompilerReason::MagicComment => CompilerReason::MagicComment,
            tex::CompilerReason::Fontspec => CompilerReason::Fontspec,
            tex::CompilerReason::Default => CompilerReason::Default,
        },
        bibliography: bib_tool(found.bibliography),
        chapters: found.chapters.into_iter().map(|c| c.file).collect(),
        bib_files: found.bib_files,
        bib_entries: found.bib_entries,
    }
}

fn bib_tool(tool: tex::BibTool) -> BibTool {
    match tool {
        tex::BibTool::Biber => BibTool::Biber,
        tex::BibTool::Bibtex => BibTool::Bibtex,
        tex::BibTool::None => BibTool::None,
    }
}

/// Write `thesis.toml` (+ `.gitignore` if none), start history, import `.bib` entries, register.
pub async fn apply(state: &AppState, params: AdoptParams) -> AppResult<ProjectSummary> {
    let store = state.store.clone();
    let author = crate::services::vcs::author(state);
    let now = state.now();
    let version = if state.settings().latex.use_system.is_some() {
        TEX_SYSTEM_VERSION.to_string()
    } else {
        crate::services::latex::PINNED_VERSION.to_string()
    };
    let (summary, bib_files, root) = blocking(move || {
        let root =
            dunce::canonicalize(PathBuf::from(&params.path)).map_err(|_| AppError::not_found("Folder not found"))?;
        if !root.is_dir() {
            return Err(AppError::invalid("Choose a folder"));
        }
        let main = validate_main(&root, &params.main)?;
        let found = tex::detect(&root)
            .ok_or_else(|| AppError::invalid("No file with \\documentclass found in this folder."))?;
        let chapters = if found.main.as_deref() == Some(main.as_str()) {
            found.chapters.clone()
        } else {
            tex::chapters(&root, &main)
        };
        let spec = LatexSpec { compiler: params.compiler, bibliography: params.bibliography, shell_escape: false };

        let existing = root.join(MANIFEST_FILE).is_file();
        let manifest = if existing {
            let mut manifest = read_manifest(&root)?;
            if manifest.engine.kind != EngineKind::Latex {
                return Err(AppError::invalid("That folder is already a different project"));
            }
            // A copy (Overleaf round trip of our source zip) must not share the original's id.
            if let Some(other) = store.get_project(manifest.id)?
                && dunce::canonicalize(&other.path).ok().as_deref() != Some(root.as_path())
                && other.path.join(MANIFEST_FILE).is_file()
            {
                manifest.id = ProjectId::new();
            }
            manifest.title = clean_title(&params.title)?;
            manifest.kind = params.kind;
            if manifest.outline.chapters.is_empty() {
                manifest.outline = Outline { chapters: outline(&chapters) };
            }
            manifest.engine = engine(main, version.clone(), spec);
            manifest
        } else {
            Manifest {
                schema: 1,
                id: ProjectId::new(),
                title: clean_title(&params.title)?,
                short_title: None,
                kind: params.kind,
                status: ProjectStatus::Writing,
                language: Language::En,
                field: None,
                due: None,
                page_limit: None,
                created: now,
                engine: engine(main, version.clone(), spec),
                template: TemplateRef { id: "custom".into(), version: "0".into(), variant: None },
                outline: Outline { chapters: outline(&chapters) },
                vcs: VcsConfig::default(),
                export: Default::default(),
                writing: Default::default(),
                collections: Vec::new(),
                extra: Default::default(),
            }
        };

        if existing {
            fsutil::write_toml_atomic_backup(&root.join(MANIFEST_FILE), &manifest)?;
        } else {
            fsutil::write_toml_atomic(&root.join(MANIFEST_FILE), &manifest)?;
        }
        // Never touch an existing `.gitignore`; only add one when the folder has none.
        tw_core::project::fs::write_gitignore(&root)?;
        vcs::init(&root, &author)?;
        let summary = store.reindex_and_upsert(&root)?;
        store.touch_project(summary.id, now)?;
        let summary = store.require_project(summary.id)?;
        Ok((summary, found.bib_files, root))
    })
    .await?;

    if !bib_files.is_empty() {
        let paths: Vec<String> = bib_files.iter().map(|f| root.join(f).display().to_string()).collect();
        match crate::services::import::paths(state, summary.id, paths).await {
            Ok(batch) => tracing::info!(project = %summary.id, rows = batch.items.len(), "adopt: bib import started"),
            Err(e) => tracing::warn!(project = %summary.id, error = %e, "adopt: bib import failed"),
        }
    }
    state.projects_changed();
    Ok(summary)
}

/// Register a cloned folder that has a LaTeX main file but no `thesis.toml`.
/// Returns `None` when this is not a LaTeX project (the clone is then refused).
pub fn write_needs_setup(root: &Path, now: DateTime<Utc>) -> AppResult<bool> {
    if root.join(MANIFEST_FILE).is_file() {
        return Ok(false);
    }
    let Some(found) = tex::detect(root) else { return Ok(false) };
    let Some(main) = found.main else { return Ok(false) };
    let manifest = Manifest {
        schema: 1,
        id: ProjectId::new(),
        title: found.title,
        short_title: None,
        kind: match found.kind {
            tex::Kind::Thesis => ProjectKind::MastersThesis,
            tex::Kind::Paper => ProjectKind::Paper,
        },
        status: ProjectStatus::Writing,
        language: Language::En,
        field: None,
        due: None,
        page_limit: None,
        created: now,
        engine: EngineSpec {
            kind: EngineKind::Latex,
            version: crate::services::latex::PINNED_VERSION.to_string(),
            main,
            latex: None,
        },
        template: TemplateRef { id: "custom".into(), version: "0".into(), variant: None },
        outline: Outline { chapters: outline(&found.chapters) },
        vcs: VcsConfig::default(),
        export: Default::default(),
        writing: Default::default(),
        collections: Vec::new(),
        extra: Default::default(),
    };
    fsutil::write_toml_atomic(&root.join(MANIFEST_FILE), &manifest)?;
    Ok(true)
}

fn engine(main: String, version: String, latex: LatexSpec) -> EngineSpec {
    EngineSpec { kind: EngineKind::Latex, version, main, latex: Some(latex) }
}

fn clean_title(title: &str) -> AppResult<String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::invalid("Please enter a working title"));
    }
    Ok(title.to_string())
}

fn outline(chapters: &[tex::Chapter]) -> Vec<Chapter> {
    chapters
        .iter()
        .map(|c| Chapter { file: c.file.clone(), title: c.title.clone(), target_words: None, done: false })
        .collect()
}

/// The main file the sheet picked: project-relative, inside the folder, a real main.
fn validate_main(root: &Path, main: &str) -> AppResult<String> {
    let rel = Path::new(main);
    if rel.as_os_str().is_empty()
        || rel.is_absolute()
        || rel.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(AppError::invalid("Choose a main file from this folder"));
    }
    let path = root.join(rel);
    let text = std::fs::read_to_string(&path).map_err(|_| AppError::invalid("Choose a main file from this folder"))?;
    if !latex_tools::is_main_file(&text) {
        return Err(AppError::invalid("The main file needs \\documentclass and \\begin{document}"));
    }
    let mut parts = Vec::new();
    for part in rel.components() {
        if let Component::Normal(name) = part {
            parts.push(name.to_string_lossy().into_owned());
        }
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
#[path = "adopt_tests.rs"]
mod tests;
