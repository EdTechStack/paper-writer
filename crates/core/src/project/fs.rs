//! Project folders on disk (overview §5.2): `Project::create` materializes a new
//! project from template files, `Project::open` validates an existing one.
//!
//! `tw-core` cannot depend on the `templates` crate, so the template output is
//! passed in as plain [`ProjectFiles`] (the app converts `templates::Scaffold`).

use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};

use super::{
    COLLECTIONS_FILE, CollectionsFile, CreateProjectParams, EngineKind, EngineSpec, GITATTRIBUTES, GITIGNORE,
    LatexSpec, MANIFEST_FILE, Manifest, Outline, ProjectKind, ProjectStatus, ProjectSummary, TemplateRef, VcsConfig,
    WritingConfig,
};
use crate::{AppError, AppResult, ProjectId, fsutil, product};

/// Max length of the slug part of a new project folder name.
const MAX_SLUG_LEN: usize = 48;

/// Template output, engine-agnostic: the files to write plus what goes into `thesis.toml`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectFiles {
    /// Paths relative to the project root (`main.typ`, `chapters/01-introduction.typ`, …).
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// Outline chapters `(file, title)` in order.
    pub chapters: Vec<(String, String)>,
    /// Exact template version pinned in `[template]`.
    pub template_version: String,
    /// Engine version pinned in `[engine]` (`0.15.1`, `tex-2026`, `system`).
    pub engine_version: String,
    /// Main file (`main.typ`, `main.tex`).
    pub main: String,
    /// `[engine.latex]` for a LaTeX project (`None` for Typst).
    pub latex: Option<LatexSpec>,
}

/// An existing project folder with its parsed manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub root: PathBuf,
    pub manifest: Manifest,
}

impl Project {
    /// Create a new project folder under `parent` (usually `Settings.general.default_project_location`
    /// or `Paths.projects_default`). The folder name is the slugified title, deduplicated with
    /// `-2`, `-3`, … The folder is assembled in a hidden staging dir and renamed into place,
    /// so a failure never leaves a half-written project behind.
    pub fn create(
        params: &CreateProjectParams,
        files: ProjectFiles,
        parent: &Path,
        now: DateTime<Utc>,
    ) -> AppResult<Project> {
        Self::create_with_writing(params, files, parent, now, WritingConfig::default())
    }

    /// Like [`Self::create`], with the project's `[writing]` part filled (Issue 13 §4).
    pub fn create_with_writing(
        params: &CreateProjectParams,
        files: ProjectFiles,
        parent: &Path,
        now: DateTime<Utc>,
        writing: WritingConfig,
    ) -> AppResult<Project> {
        let title = params.title.trim();
        if title.is_empty() {
            return Err(AppError::invalid("Please enter a working title"));
        }
        if params.page_limit == Some(0) {
            return Err(AppError::invalid("Page limit must be at least 1"));
        }
        match (params.engine, files.latex) {
            (EngineKind::Latex, Some(_)) if files.main.ends_with(".tex") => {}
            (EngineKind::Typst, None) if files.main.ends_with(".typ") => {}
            (EngineKind::Latex, _) => {
                return Err(AppError::invalid("A LaTeX project needs [engine.latex] and a .tex main file"));
            }
            (EngineKind::Typst, _) => return Err(AppError::invalid("A Typst project needs a .typ main file")),
        }
        std::fs::create_dir_all(parent)?;
        let root = new_project_dir(parent, title, params.kind);
        let folder = root.file_name().and_then(|n| n.to_str()).unwrap_or(params.kind.slug()).to_string();
        let staging = parent.join(format!(".{folder}.creating-{}", std::process::id()));
        if staging.exists() {
            std::fs::remove_dir_all(&staging)?;
        }

        let manifest = Manifest {
            schema: 1,
            id: ProjectId::new(),
            title: title.to_string(),
            short_title: None,
            kind: params.kind,
            status: ProjectStatus::Writing,
            language: params.language,
            field: params.field.clone().filter(|f| !f.trim().is_empty()),
            due: params.due,
            page_limit: params.page_limit,
            created: now,
            engine: EngineSpec {
                kind: params.engine,
                version: files.engine_version.clone(),
                main: files.main.clone(),
                latex: files.latex,
            },
            template: TemplateRef {
                id: params.template_id.clone(),
                version: files.template_version.clone(),
                variant: params.template_variant.clone(),
            },
            outline: Outline {
                chapters: files
                    .chapters
                    .iter()
                    .map(|(file, title)| super::Chapter {
                        file: file.clone(),
                        title: title.clone(),
                        target_words: None,
                        done: false,
                    })
                    .collect(),
            },
            vcs: VcsConfig::default(),
            export: Default::default(),
            writing,
            collections: Vec::new(),
            extra: toml::Table::new(),
        };

        let result = (|| -> AppResult<()> {
            std::fs::create_dir_all(&staging)?;
            for (rel, bytes) in &files.files {
                let path = safe_join(&staging, rel)?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(&path, bytes)?;
            }
            write_gitignore(&staging)?;
            std::fs::write(staging.join(".gitattributes"), GITATTRIBUTES)?;
            let collections = staging.join(COLLECTIONS_FILE);
            if let Some(dir) = collections.parent() {
                std::fs::create_dir_all(dir)?;
            }
            fsutil::write_atomic(&collections, CollectionsFile::default().to_toml()?.as_bytes())?;
            fsutil::write_atomic(&staging.join(MANIFEST_FILE), manifest.to_toml()?.as_bytes())?;
            crate::fsutil::rename(&staging, &root)?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
        tracing::info!(path = %root.display(), id = %manifest.id, "project created");
        Ok(Project { root, manifest })
    }

    /// Open and validate an existing project folder (must contain `thesis.toml`).
    pub fn open(path: &Path) -> AppResult<Project> {
        if !path.is_dir() {
            return Err(AppError::not_found(format!("Project folder not found: {}", path.display())));
        }
        let manifest_path = path.join(MANIFEST_FILE);
        let manifest = read_manifest(path).map_err(|e| {
            if std::fs::read_to_string(&manifest_path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
                AppError::invalid(format!("This folder is not a {} project (no thesis.toml)", product::NAME))
                    .with_detail(path.display().to_string())
            } else {
                e
            }
        })?;
        if manifest.schema > 1 {
            return Err(AppError::invalid(format!("This project was created by a newer version of {}", product::NAME))
                .with_detail(format!("schema = {}", manifest.schema)));
        }
        Ok(Project { root: path.to_path_buf(), manifest })
    }

    /// Foreign LaTeX folders (no app-written `[engine.latex]`) are read-only until the
    /// Set up sheet writes one (Issue 6b).
    pub fn read_only(&self) -> bool {
        self.manifest.engine.kind == EngineKind::Latex && self.manifest.engine.latex.is_none()
    }

    /// Persist the (edited) manifest atomically, keeping the last good copy as `thesis.toml.bak`.
    pub fn save_manifest(&self) -> AppResult<()> {
        fsutil::write_toml_atomic_backup(&self.root.join(MANIFEST_FILE), &self.manifest)
    }

    /// The manifest-derived part of a summary. Registry-only fields (last opened, counts,
    /// thumbnail) are filled in by the store.
    pub fn summary(&self) -> ProjectSummary {
        let m = &self.manifest;
        ProjectSummary {
            id: m.id,
            path: self.root.clone(),
            title: m.title.clone(),
            short_title: m.short_title.clone(),
            kind: m.kind,
            status: m.status,
            engine: m.engine.kind,
            engine_version: m.engine.version.clone(),
            template_id: m.template.id.clone(),
            template_variant: m.template.variant.clone(),
            language: m.language,
            field: m.field.clone(),
            due: m.due,
            last_opened: None,
            last_edited: None,
            word_count: None,
            page_count: None,
            chapter_progress: vec![],
            current_chapter: None,
            thumbnail_url: None,
            missing: false,
            archived: m.status == ProjectStatus::Archived,
            read_only: self.read_only(),
        }
    }
}

/// Read `thesis.toml`, restoring the last good `.bak` if it is damaged. A repair
/// is recorded under `.thesis/recovery/` so the UI can show its repair banner.
pub fn read_manifest(root: &Path) -> AppResult<Manifest> {
    let path = root.join(MANIFEST_FILE);
    let (manifest, repaired) = fsutil::read_toml_recovering::<Manifest>(&path)?;
    if let Some(recovered) = repaired
        && let Err(e) = crate::recovery::record(
            root,
            &crate::recovery::RepairNote::new(
                crate::recovery::RepairKind::Manifest,
                MANIFEST_FILE,
                recovered.backup_name(),
                recovered.damaged_name(),
            ),
        )
    {
        tracing::warn!(error = %e, "could not record the thesis.toml repair");
    }
    Ok(manifest)
}

/// Write the generated `.gitignore` only when the folder has none (adopt keeps the
/// user's file byte-identical).
pub fn write_gitignore(root: &Path) -> AppResult<()> {
    let path = root.join(".gitignore");
    if !path.exists() {
        std::fs::write(path, GITIGNORE)?;
    }
    Ok(())
}

/// Add the generated ignore lines an older `.gitignore` is missing (damaged-file
/// backups must never reach git), keeping the user's own lines. Returns whether
/// the file changed.
pub fn ensure_gitignore_lines(root: &Path) -> AppResult<bool> {
    let path = root.join(".gitignore");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut added = false;
    for line in GITIGNORE.lines() {
        let key = line.trim_end_matches('/');
        if key.is_empty() || text.lines().any(|l| l.trim().trim_end_matches('/') == key) {
            continue;
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(line);
        text.push('\n');
        added = true;
    }
    if added {
        fsutil::write_atomic(&path, text.as_bytes())?;
    }
    Ok(added)
}

/// `"When to Retrieve: Adaptive…"` → `when-to-retrieve-adaptive-…` (≤ 48 chars, cut at a dash).
pub fn folder_slug(title: &str, fallback: &str) -> String {
    let s = slug::slugify(title);
    let s = if s.len() > MAX_SLUG_LEN {
        // Slugs are ASCII. Look one char past the limit so a dash right at the cut keeps the last word.
        let cut = &s[..=MAX_SLUG_LEN];
        cut.rsplit_once('-').map(|(head, _)| head).filter(|h| h.len() >= 12).unwrap_or(&s[..MAX_SLUG_LEN]).to_string()
    } else {
        s
    };
    if s.is_empty() { fallback.to_string() } else { crate::names::portable_slug(s) }
}

/// The folder a new project gets inside `parent` (New Project shows it before Create).
pub fn new_project_dir(parent: &Path, title: &str, kind: ProjectKind) -> PathBuf {
    unique_dir(parent, &folder_slug(title.trim(), kind.slug()))
}

/// `parent/base`, or `parent/base-2`, `-3`, … if taken.
pub fn unique_dir(parent: &Path, base: &str) -> PathBuf {
    let first = parent.join(base);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| parent.join(format!("{base}-{n}"))).find(|p| !p.exists()).expect("unbounded")
}

/// Join a template-provided relative path, refusing absolute paths and `..`.
fn safe_join(root: &Path, rel: &Path) -> AppResult<PathBuf> {
    if rel.as_os_str().is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(AppError::invalid(format!("Template file path not allowed: {}", rel.display())));
    }
    Ok(root.join(rel))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Language, ProjectKind};

    fn params(title: &str) -> CreateProjectParams {
        CreateProjectParams {
            title: title.into(),
            kind: ProjectKind::MastersThesis,
            engine: EngineKind::Typst,
            template_id: "uni-ms-thesis".into(),
            template_variant: Some("master".into()),
            field: Some("Computer Science".into()),
            due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
            language: Language::En,
            location: None,
            github: None,
            citation_style: None,
            body_font: None,
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        }
    }

    fn files() -> ProjectFiles {
        ProjectFiles {
            files: vec![
                ("main.typ".into(), b"#include \"chapters/01-introduction.typ\"\n".to_vec()),
                ("chapters/01-introduction.typ".into(), b"= Introduction\n".to_vec()),
            ],
            chapters: vec![("chapters/01-introduction.typ".into(), "Introduction".into())],
            template_version: "0.1.0+tw.1".into(),
            engine_version: "0.15.1".into(),
            main: "main.typ".into(),
            latex: None,
        }
    }

    fn latex_files() -> ProjectFiles {
        ProjectFiles {
            files: vec![
                ("main.tex".into(), b"\\include{chapters/01-introduction}\n".to_vec()),
                ("chapters/01-introduction.tex".into(), b"\\chapter{Introduction}\n".to_vec()),
            ],
            chapters: vec![("chapters/01-introduction.tex".into(), "Introduction".into())],
            template_version: "0.1.0".into(),
            engine_version: "tex-2026".into(),
            main: "main.tex".into(),
            latex: Some(LatexSpec {
                compiler: super::super::LatexCompiler::Lualatex,
                bibliography: super::super::BibTool::Biber,
                shell_escape: false,
            }),
        }
    }

    #[test]
    fn create_with_writing_writes_the_optional_section() {
        let tmp = tempfile::tempdir().unwrap();
        let writing = WritingConfig { spell_languages: Some(vec!["de_DE".into()]), ..Default::default() };
        let p =
            Project::create_with_writing(&params("Deutsch"), files(), tmp.path(), Utc::now(), writing.clone()).unwrap();
        let raw = std::fs::read_to_string(p.root.join(MANIFEST_FILE)).unwrap();
        assert!(raw.contains("[writing]") && raw.contains("spell_languages = [\"de_DE\"]"), "{raw}");
        let opened = Project::open(&p.root).unwrap();
        assert_eq!(opened.manifest.writing, writing);
    }

    #[test]
    fn create_then_open() {
        let tmp = tempfile::tempdir().unwrap();
        let now = Utc::now();
        let p = Project::create(&params("When to Retrieve: Adaptive Retrieval"), files(), tmp.path(), now).unwrap();
        assert_eq!(p.root, tmp.path().join("when-to-retrieve-adaptive-retrieval"));
        assert!(p.root.join("chapters/01-introduction.typ").is_file());
        assert_eq!(std::fs::read_to_string(p.root.join(".gitignore")).unwrap(), GITIGNORE);
        assert_eq!(std::fs::read_to_string(p.root.join(".gitattributes")).unwrap(), GITATTRIBUTES);
        assert!(GITIGNORE.contains("library/pdf/"), "PDFs never go into git");
        assert!(GITIGNORE.contains("*.toml.bak") && GITIGNORE.contains("*.toml.corrupt"), "recovery copies stay local");
        let collections = std::fs::read_to_string(p.root.join(COLLECTIONS_FILE)).unwrap();
        assert!(CollectionsFile::parse(&collections).unwrap().collections.is_empty());

        let opened = Project::open(&p.root).unwrap();
        assert_eq!(opened.manifest.id, p.manifest.id);
        assert_eq!(opened.manifest.engine.version, "0.15.1");
        assert_eq!(opened.manifest.template.version, "0.1.0+tw.1");
        assert_eq!(opened.manifest.template.variant.as_deref(), Some("master"));
        assert_eq!(opened.manifest.outline.chapters[0].title, "Introduction");
        assert!(!opened.read_only());
        // No staging leftovers.
        let names: Vec<_> = std::fs::read_dir(tmp.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[test]
    fn older_gitignores_get_the_new_ignore_lines() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(".gitignore"), "exports/\n.thesis/\n# mine\nbuild/\n").unwrap();
        assert!(ensure_gitignore_lines(tmp.path()).unwrap());
        let text = std::fs::read_to_string(tmp.path().join(".gitignore")).unwrap();
        assert!(text.contains("build/"), "user lines stay: {text}");
        assert!(text.contains("library/pdf/") && text.contains("*.toml.bak"), "{text}");
        assert!(!ensure_gitignore_lines(tmp.path()).unwrap(), "idempotent");
    }

    #[test]
    fn open_restores_a_damaged_manifest_from_the_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Project::create(&params("Resilient"), files(), tmp.path(), Utc::now()).unwrap();
        let mut edited = p.clone();
        edited.manifest.title = "Resilient edited".into();
        edited.save_manifest().unwrap(); // writes the first version to thesis.toml.bak
        std::fs::write(p.root.join(MANIFEST_FILE), "title = [broken").unwrap();
        let opened = Project::open(&p.root).unwrap();
        assert_eq!(opened.manifest.title, "Resilient");
        assert!(p.root.join("thesis.toml.corrupt").is_file());
        let notes = crate::recovery::list(&p.root);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].kind, crate::recovery::RepairKind::Manifest);
        assert_eq!(notes[0].path, MANIFEST_FILE);
    }

    #[test]
    fn dedupes_folder_names() {
        let tmp = tempfile::tempdir().unwrap();
        let now = Utc::now();
        let a = Project::create(&params("My Thesis"), files(), tmp.path(), now).unwrap();
        let b = Project::create(&params("My Thesis"), files(), tmp.path(), now).unwrap();
        let c = Project::create(&params("My Thesis"), files(), tmp.path(), now).unwrap();
        assert!(a.root.ends_with("my-thesis"));
        assert!(b.root.ends_with("my-thesis-2"));
        assert!(c.root.ends_with("my-thesis-3"));
        assert_ne!(a.manifest.id, b.manifest.id);
    }

    #[test]
    fn rejects_bad_input() {
        let tmp = tempfile::tempdir().unwrap();
        let now = Utc::now();
        assert!(Project::create(&params("   "), files(), tmp.path(), now).is_err());
        let mut latex = params("LaTeX one");
        latex.engine = EngineKind::Latex;
        assert!(Project::create(&latex, files(), tmp.path(), now).is_err(), "Typst files for a LaTeX project");
        let mut evil = files();
        evil.files.push(("../escape.typ".into(), vec![]));
        assert!(Project::create(&params("Evil"), evil, tmp.path(), now).is_err());
        assert!(!tmp.path().join("escape.typ").exists());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0, "staging dir cleaned up");
        assert!(Project::open(tmp.path()).is_err(), "no thesis.toml");
    }

    #[test]
    fn app_made_latex_is_editable_and_foreign_latex_stays_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let mut latex = params("Survey");
        latex.engine = EngineKind::Latex;
        let p = Project::create(&latex, latex_files(), tmp.path(), Utc::now()).unwrap();
        assert_eq!(p.manifest.engine.main, "main.tex");
        assert_eq!(p.manifest.engine.version, "tex-2026");
        let opened = Project::open(&p.root).unwrap();
        assert!(!opened.read_only(), "app-made LaTeX is editable");
        assert!(!opened.summary().read_only);
        assert!(GITIGNORE.contains("*.synctex.gz"), "LaTeX build products stay local");

        let mut m = opened.manifest.clone();
        m.engine.latex = None;
        Project { root: opened.root.clone(), manifest: m }.save_manifest().unwrap();
        let foreign = Project::open(&p.root).unwrap();
        assert!(foreign.read_only(), "no [engine.latex] = foreign folder");
        assert!(foreign.summary().read_only);
    }

    #[test]
    fn slugs() {
        assert_eq!(
            folder_slug("When to Retrieve: Adaptive Retrieval for Grounded Language Generation", "x"),
            "when-to-retrieve-adaptive-retrieval-for-grounded"
        );
        assert_eq!(folder_slug("Übersicht über Ähnlichkeit", "x"), "ubersicht-uber-ahnlichkeit");
        assert_eq!(folder_slug("???", "masters-thesis"), "masters-thesis");
    }
}
