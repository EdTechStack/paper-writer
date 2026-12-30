//! The demo world from the designs (Issue 1 §1.2, overview §12): Lena Hoffmann ·
//! University of Münster · Informatics · Master · English, and the projects
//! shown on 00B (All 7, Theses 3, Papers & Reports 4, Archive 2).
//!
//! `paper-writer --demo [--fresh]` seeds `$TMPDIR/tw-demo/` with real project
//! folders (git repositories) and registry rows. Tests and the smoke flow reuse
//! [`seed`] with any `Paths`. Later issues extend this module (papers, notes,
//! history v20–v24).
//!
//! The Master's thesis sources live in `fixtures/demo/projects/masters-thesis/`
//! (chapter 3 + Table 3.1 exactly as in artboard 03A) and are embedded here, so
//! the binary seeds without the repo checkout.

pub mod blocks;
pub mod foreign_latex;
pub mod history;
pub mod history_latex;
pub mod research;
pub mod scenarios_6b;
pub mod states_browser;
pub mod states_keyring;
pub mod states_recovery;
pub mod states_shell;
pub mod updater;

use research::DemoLibrary;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, NaiveDate, Utc};
use store::Store;
use tw_core::{
    AppResult, Paths, ProjectId, fsutil,
    profile::{Degree, Profile, WritingLanguage},
    project::{
        BibTool, Chapter, EngineKind, EngineSpec, Language, LatexCompiler, LatexSpec, MANIFEST_FILE, Manifest, Outline,
        ProjectKind, ProjectStatus, TemplateRef, VcsConfig, WritingConfig, fs::write_gitignore,
    },
    settings::Settings,
};

/// The seed date: the designs show "14 Feb · due · 101 days" → now = 2026-11-05, and
/// 05A History says v24 was saved "today 14:32", backed up "4 min ago" → 14:36 in
/// Berlin. `Bootstrap.frozen_now` uses it in `--screen` mode. Times authored against
/// the earlier 10:00 UTC clock are shifted by [`research::CLOCK_SHIFT_MINUTES`].
pub const SEED_NOW: &str = "2026-11-05T13:36:00Z";

/// ACROSS PROJECTS counts on 00B (unique papers / notes over all project libraries,
/// checked against the seeded data in tests).
pub const ALL_PAPERS: u32 = research::others::ALL_PAPERS as u32;
pub const ALL_NOTES: u32 = research::others::ALL_NOTES as u32;

/// The 08A broken citation in chapter 3, line 58 (not in the library or refs.bib;
/// it sits in an unplaced `#let` draft, so the thesis still compiles).
pub const BROKEN_CITE_KEY: &str = research::masters::BROKEN_CITE;

/// Id of "When to Retrieve" (the hero project).
pub const MASTERS_THESIS_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3D1";
/// Id of the seminar paper "Sparse vs. Dense Retrieval: A Survey" (the demo LaTeX project).
pub const SEMINAR_PAPER_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3D2";
/// Folder of the seminar paper under `projects/`.
pub const SEMINAR_PAPER_FOLDER: &str = "sparse-vs-dense-retrieval";
pub const GITHUB_LOGIN: &str = "lena";
pub const EMAIL: &str = "l.hoffmann@uni-muenster.de";

/// Written after a successful seed; `--demo` without `--fresh` keeps the world as is.
const MARKER: &str = "demo-seeded";

/// Embedded seminar paper sources (pdfLaTeX, biblatex/biber). `refs.bib` is written
/// from the demo library, not embedded, so every cite key resolves.
pub const SEMINAR_PAPER_FILES: &[(&str, &str)] = &[
    ("main.tex", include_str!("projects/sparse-vs-dense-retrieval/main.tex")),
    ("chapters/01-introduction.tex", include_str!("projects/sparse-vs-dense-retrieval/chapters/01-introduction.tex")),
    (
        "chapters/02-sparse-retrieval.tex",
        include_str!("projects/sparse-vs-dense-retrieval/chapters/02-sparse-retrieval.tex"),
    ),
    (
        "chapters/03-dense-retrieval.tex",
        include_str!("projects/sparse-vs-dense-retrieval/chapters/03-dense-retrieval.tex"),
    ),
    ("chapters/04-comparison.tex", include_str!("projects/sparse-vs-dense-retrieval/chapters/04-comparison.tex")),
    ("chapters/05-conclusion.tex", include_str!("projects/sparse-vs-dense-retrieval/chapters/05-conclusion.tex")),
    ("chapters/06-appendix.tex", include_str!("projects/sparse-vs-dense-retrieval/chapters/06-appendix.tex")),
];

/// A successful build of the seminar paper, seeded as the "last successful build"
/// so the error deep links (03E-tex) have a real preview before the first rebuild.
pub const SEMINAR_PAPER_GOOD_PDF: &[u8] = include_bytes!("projects/sparse-vs-dense-retrieval/.thesis/build/main.pdf");

/// Vector figures of the seminar paper (a dual encoder, the retrieval taxonomy).
pub const SEMINAR_PAPER_FIGURES: &[(&str, &[u8])] = &[
    ("figures/dual-encoder.pdf", include_bytes!("projects/sparse-vs-dense-retrieval/figures/dual-encoder.pdf")),
    (
        "figures/retrieval-taxonomy.pdf",
        include_bytes!("projects/sparse-vs-dense-retrieval/figures/retrieval-taxonomy.pdf"),
    ),
];

/// Outline entries of the seminar paper: (file, title, target words, done).
pub const SEMINAR_PAPER_CHAPTERS: &[(&str, &str, u32, bool)] = &[
    ("chapters/01-introduction.tex", "Introduction", 900, true),
    ("chapters/02-sparse-retrieval.tex", "Sparse Retrieval", 1200, true),
    ("chapters/03-dense-retrieval.tex", "Dense Retrieval", 1400, false),
    ("chapters/04-comparison.tex", "Comparison", 1300, false),
    ("chapters/05-conclusion.tex", "Conclusion", 600, false),
];

/// Embedded Master's thesis sources: (relative path, contents).
pub const MASTERS_THESIS_FILES: &[(&str, &str)] = &[
    ("thesis.toml", include_str!("projects/masters-thesis/thesis.toml")),
    ("main.typ", include_str!("projects/masters-thesis/main.typ")),
    ("template.typ", include_str!("projects/masters-thesis/template.typ")),
    ("abstract.typ", include_str!("projects/masters-thesis/abstract.typ")),
    ("abstract-de.typ", include_str!("projects/masters-thesis/abstract-de.typ")),
    ("acknowledgements.typ", include_str!("projects/masters-thesis/acknowledgements.typ")),
    ("refs.bib", include_str!("projects/masters-thesis/refs.bib")),
    ("chapters/01-introduction.typ", include_str!("projects/masters-thesis/chapters/01-introduction.typ")),
    ("chapters/02-background.typ", include_str!("projects/masters-thesis/chapters/02-background.typ")),
    ("chapters/03-retrieval.typ", include_str!("projects/masters-thesis/chapters/03-retrieval.typ")),
    ("chapters/04-evaluation.typ", include_str!("projects/masters-thesis/chapters/04-evaluation.typ")),
    ("chapters/05-discussion.typ", include_str!("projects/masters-thesis/chapters/05-discussion.typ")),
    ("chapters/06-conclusion.typ", include_str!("projects/masters-thesis/chapters/06-conclusion.typ")),
];

/// On-disk fixture of the Master's thesis (for tests that want a real project folder
/// without seeding, e.g. engine compile tests in Issue 2).
pub fn masters_thesis_fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("projects").join("masters-thesis")
}

pub fn seed_now() -> DateTime<Utc> {
    ts(SEED_NOW)
}

/// A project time authored against the Issue 1–3 clock (see [`SEED_NOW`]).
fn authored(s: &str) -> DateTime<Utc> {
    ts(s) + chrono::Duration::minutes(research::CLOCK_SHIFT_MINUTES)
}

fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).expect("valid seed timestamp").with_timezone(&Utc)
}

pub fn profile() -> Profile {
    Profile {
        name: Some("Lena Hoffmann".into()),
        university: Some("University of Münster".into()),
        field: Some("Informatics".into()),
        degree: Some(Degree::Master),
        writing_language: Some(WritingLanguage::English),
        email: Some(EMAIL.into()),
    }
}

/// One project card on 00B.
#[derive(Debug, Clone)]
pub struct DemoProject {
    pub id: &'static str,
    pub folder: &'static str,
    pub title: &'static str,
    pub short_title: Option<&'static str>,
    pub kind: ProjectKind,
    pub engine: EngineKind,
    pub status: ProjectStatus,
    pub template: (&'static str, &'static str, Option<&'static str>),
    pub due: Option<NaiveDate>,
    pub created: &'static str,
    /// Last edit (file mtimes + commit time).
    pub edited: &'static str,
    pub opened: Option<&'static str>,
    pub pages: Option<u32>,
    /// (file stem, chapter title, body) for generated projects.
    pub chapters: &'static [(&'static str, &'static str, &'static str)],
}

fn d(y: i32, m: u32, day: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(y, m, day)
}

pub fn projects() -> Vec<DemoProject> {
    use EngineKind::*;
    use ProjectKind::*;
    use ProjectStatus::*;
    vec![
        DemoProject {
            id: MASTERS_THESIS_ID,
            folder: "masters-thesis",
            title: "When to Retrieve: Adaptive Retrieval for Grounded Language Generation",
            short_title: Some("Retrieval-Augmented LMs"),
            kind: MastersThesis,
            engine: Typst,
            status: Writing,
            template: ("uni-ms-thesis", "0.1.0+tw.2", Some("master")),
            due: d(2027, 2, 14),
            created: "2026-10-01T09:12:00Z",
            edited: "2026-11-05T09:40:00Z",
            opened: Some("2026-11-05T09:40:00Z"),
            pages: Some(42),
            chapters: &[],
        },
        DemoProject {
            id: SEMINAR_PAPER_ID,
            folder: SEMINAR_PAPER_FOLDER,
            title: "Sparse vs. Dense Retrieval: A Survey",
            short_title: Some("Seminar paper"),
            kind: SeminarReport,
            engine: Latex,
            status: Writing,
            template: ("latex-blank", "1.0.0", None),
            due: d(2026, 12, 18),
            created: "2026-10-12T14:00:00Z",
            edited: "2026-11-03T15:00:00Z",
            opened: Some("2026-11-01T10:00:00Z"),
            pages: Some(14),
            chapters: &[],
        },
        DemoProject {
            id: foreign_latex::FOREIGN_LATEX_ID,
            folder: foreign_latex::FOREIGN_LATEX_FOLDER,
            title: foreign_latex::FOREIGN_LATEX_TITLE,
            short_title: Some("Seminar paper"),
            kind: SeminarReport,
            engine: Latex,
            status: Writing,
            template: ("custom", "0", None),
            due: None,
            created: "2026-10-20T09:00:00Z",
            edited: "2026-10-30T12:00:00Z",
            opened: Some("2026-10-30T12:00:00Z"),
            pages: Some(12),
            chapters: &[],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D3",
            folder: "rag-under-distribution-shift",
            title: "Evaluating RAG under Distribution Shift",
            short_title: Some("Workshop paper"),
            kind: Paper,
            engine: Typst,
            status: Writing,
            template: ("plain-report", "1.0.0", None),
            due: d(2026, 12, 1),
            created: "2026-09-15T10:00:00Z",
            edited: "2026-10-31T11:00:00Z",
            opened: Some("2026-10-30T09:00:00Z"),
            pages: Some(8),
            chapters: &[
                ("01-introduction", "Introduction", RAG_SHIFT_INTRO),
                ("02-setup", "Experimental Setup", RAG_SHIFT_SETUP),
            ],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D4",
            folder: "neural-ranking-legal-search",
            title: "Neural Ranking for Legal Document Search",
            short_title: Some("Bachelor’s thesis"),
            kind: BachelorsThesis,
            engine: Typst,
            status: Submitted,
            template: ("uni-ms-thesis", "0.1.0+tw.2", Some("bachelor")),
            due: d(2024, 7, 15),
            created: "2024-03-01T09:00:00Z",
            edited: "2024-07-15T12:00:00Z",
            opened: None,
            pages: Some(38),
            chapters: &[
                ("01-introduction", "Introduction", LEGAL_INTRO),
                ("02-method", "Method", LEGAL_METHOD),
                ("03-conclusion", "Conclusion", LEGAL_CONCLUSION),
            ],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D5",
            folder: "expose-adaptive-retrieval",
            title: "Exposé: Adaptive Retrieval",
            short_title: Some("Thesis proposal"),
            kind: Expose,
            engine: Typst,
            status: Submitted,
            template: ("uni-ms-thesis", "0.1.0+tw.2", Some("expose")),
            due: d(2026, 9, 20),
            created: "2023-08-20T09:00:00Z",
            edited: "2023-09-20T12:00:00Z",
            opened: None,
            pages: Some(6),
            chapters: &[("01-proposal", "Research Proposal", EXPOSE_BODY)],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D6",
            folder: "reading-group-dense-passage-retrieval",
            title: "Reading Group Report: Dense Passage Retrieval",
            short_title: None,
            kind: SeminarReport,
            engine: Typst,
            status: Writing,
            template: ("plain-report", "1.0.0", None),
            due: None,
            created: "2023-05-20T09:00:00Z",
            edited: "2023-06-02T12:00:00Z",
            opened: None,
            pages: Some(5),
            chapters: &[("01-summary", "Summary", DUNE_SUMMARY)],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D7",
            folder: "bm25-revisited",
            title: "BM25 Revisited: A Term Paper",
            short_title: None,
            kind: Paper,
            engine: Typst,
            status: Submitted,
            template: ("plain-report", "1.0.0", None),
            due: d(2025, 3, 10),
            created: "2025-01-15T09:00:00Z",
            edited: "2022-03-10T12:00:00Z",
            opened: None,
            pages: Some(12),
            chapters: &[("01-bm25", "Okapi BM25", BM25_BODY)],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D8",
            folder: "lab-report-ir-evaluation-metrics",
            title: "Lab Report: IR Evaluation Metrics",
            short_title: None,
            kind: SeminarReport,
            engine: Typst,
            status: Archived,
            template: ("plain-report", "1.0.0", None),
            due: None,
            created: "2024-01-10T09:00:00Z",
            edited: "2024-02-01T12:00:00Z",
            opened: None,
            pages: Some(4),
            chapters: &[("01-metrics", "Metrics", METRICS_BODY)],
        },
        DemoProject {
            id: "01JC8ZK6Q3MZ2T5YH0A1B2C3D9",
            folder: "notes-on-query-expansion",
            title: "Notes on Query Expansion",
            short_title: None,
            kind: Paper,
            engine: Typst,
            status: Archived,
            template: ("plain-report", "1.0.0", None),
            due: None,
            created: "2023-10-01T09:00:00Z",
            edited: "2023-11-11T12:00:00Z",
            opened: None,
            pages: Some(3),
            chapters: &[("01-notes", "Notes", QE_BODY)],
        },
    ]
}

/// What `seed` produced.
#[derive(Debug, Clone)]
pub struct SeedReport {
    pub projects: Vec<(ProjectId, PathBuf)>,
}

/// Seed only if this data dir hasn't been seeded yet (`--demo` without `--fresh`).
pub fn seed_if_needed(paths: &Paths, store: &Store) -> AppResult<Option<SeedReport>> {
    if paths.data.join(MARKER).exists() {
        return Ok(None);
    }
    seed(paths, store).map(Some)
}

/// (Re)create the whole demo world under `paths`: project folders in
/// `paths.projects_default`, registry rows, profile, settings, GitHub account.
pub fn seed(paths: &Paths, store: &Store) -> AppResult<SeedReport> {
    let started = std::time::Instant::now();
    paths.ensure()?;
    std::fs::create_dir_all(&paths.projects_default)?;
    // Issue 12: four saved blocks on this computer (19A/19B boards).
    blocks::seed(paths)?;
    let author = vcs::Author { name: Some("Lena Hoffmann".into()), email: Some(EMAIL.into()), time: None };
    let mut report = SeedReport { projects: vec![] };
    let projects = projects();
    // Project folders (libraries, PDFs, git) are independent: build them in parallel.
    std::thread::scope(|s| {
        let jobs: Vec<_> = projects
            .iter()
            .map(|p| {
                let root = paths.projects_default.join(p.folder);
                let author = author.clone();
                s.spawn(move || -> AppResult<()> {
                    if root.exists() {
                        std::fs::remove_dir_all(&root)?;
                    }
                    std::fs::create_dir_all(&root)?;
                    let library = write_project(&root, p)?;
                    write_gitignore(&root)?;
                    let edited = authored(p.edited);
                    if p.id == MASTERS_THESIS_ID {
                        // 05A: v1–v24, milestones, backed up to `<demo root>/remote.git`.
                        let remote = paths.data.parent().map(|d| d.join(history::REMOTE_DIR));
                        history::build(&root, &library.unwrap_or_default(), remote.as_deref())?;
                        // 03A shows the whole-manuscript count (3,412 words), not the chapter's.
                        write_ui_state(&root)?;
                    } else if p.id == SEMINAR_PAPER_ID {
                        // 6b: two LaTeX milestones (real text changes + an unmarked appendix).
                        history_latex::build(&root)?;
                    } else {
                        vcs::init(&root, &vcs::Author { time: Some(edited), ..author })?;
                    }
                    set_mtimes(&root, edited)
                })
            })
            .collect();
        jobs.into_iter().try_for_each(|j| j.join().expect("seed thread"))
    })?;
    for p in projects {
        let root = paths.projects_default.join(p.folder);
        let summary = store.reindex_and_upsert(&root)?;
        if let Some(opened) = p.opened {
            store.touch_project(summary.id, authored(opened))?;
        }
        store.set_page_count(summary.id, p.pages)?;
        index_notes(store, summary.id, &root)?;
        if p.id == MASTERS_THESIS_ID {
            // 05A/05F/05G paint from the app.db cache (Issue 4 §2.1).
            history::cache_history(&root, store, summary.id)?;
        }
        report.projects.push((summary.id, root));
    }
    write_remote_caches(paths)?;

    fsutil::write_toml_atomic(&paths.profile(), &profile())?;
    let mut settings: Settings = fsutil::read_toml_or_default(&paths.settings())?;
    settings.onboarding.done = true;
    settings.onboarding.step = None;
    settings.onboarding.backup_choice = Some("github".into());
    fsutil::write_toml_atomic(&paths.settings(), &settings)?;
    // The designs show a connected GitHub account. Only the (non-secret) account is
    // remembered; there is no token, so nothing is ever pushed from the demo world.
    fsutil::write_toml_atomic(
        &paths.data.join("github.toml"),
        &github::StoredAccount { login: GITHUB_LOGIN.into(), name: Some("Lena Hoffmann".into()), id: None },
    )?;
    std::fs::write(paths.data.join(MARKER), SEED_NOW)?;
    tracing::info!(projects = report.projects.len(), ms = started.elapsed().as_millis() as u64, "demo world seeded");
    Ok(report)
}

/// Index the seeded `notes/*.md` so 00B's "All Notes" count is right on first paint
/// (normally the notes service indexes a project when it is opened).
fn index_notes(store: &Store, project_id: ProjectId, root: &Path) -> AppResult<()> {
    let dir = root.join("notes");
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(()) };
    let mut rows = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".md") {
            continue;
        }
        let text = std::fs::read_to_string(e.path())?;
        let note = notes::NoteFile::parse(&text)
            .map_err(|err| tw_core::AppError::internal(format!("notes/{name}: {err:?}")))?;
        let ix = notes::markdown::analyze(&note.body);
        let m = &note.meta;
        let kind = match m.kind {
            notes::NoteKind::Paper => "paper",
            notes::NoteKind::Idea => "idea",
            notes::NoteKind::Supervisor => "supervisor",
            notes::NoteKind::General => "general",
        };
        rows.push(store::notes::NoteRow {
            project_id: project_id.to_string(),
            id: m.id.clone(),
            path: format!("notes/{name}"),
            title: m.title.clone(),
            kind: kind.into(),
            paper: m.paper.clone(),
            page: m.page,
            highlight: m.highlight.clone(),
            pinned: m.pinned,
            tags: m.tags.clone(),
            created: m.created,
            updated: m.updated,
            excerpt: ix.excerpt,
            body: note.body.clone(),
            plain: ix.plain,
            links_json: serde_json::to_string(&m.links).unwrap_or_else(|_| "[]".into()),
            wikilinks: ix.wikilinks,
            cites: ix.cites,
            file_hash: String::new(),
        });
    }
    if !rows.is_empty() {
        store.notes_apply(rows, Vec::new())?;
    }
    Ok(())
}

/// 00J offline cache: the user's three thesis repositories. The sync service reads
/// this file; the UI only renders the IPC result.
fn write_remote_caches(paths: &Paths) -> AppResult<()> {
    let project =
        |owner: &str, name: &str, title: &str, kind: &str, engine: &str, updated: &str, local: Option<&str>| {
            serde_json::json!({
                "owner": owner,
                "name": name,
                "html_url": format!("https://github.com/{owner}/{name}"),
                "private": true,
                "updated_at": updated,
                "title": title,
                "kind": kind,
                "engine": engine,
                "local_project": local,
                "target_path": paths.projects_default.join(name).display().to_string(),
            })
        };
    let own = serde_json::json!({
        "projects": [
            project("lenahoffmann", "expose-adaptive-retrieval", "Exposé: Adaptive Retrieval", "expose", "typst",
                "2026-09-12T09:00:00Z", None),
            project("lenahoffmann", "seminar-dense-retrieval", "Sparse vs. Dense Retrieval: A Survey", "seminar-report",
                "latex", "2026-07-02T09:00:00Z", None),
            project("lenahoffmann", "masters-thesis", "When to Retrieve", "masters-thesis", "typst",
                "2026-11-05T13:32:00Z", Some(MASTERS_THESIS_ID)),
        ],
        "fetched_at": SEED_NOW,
        "stale": false,
    });
    let own_path = paths.data.join("sync/github-projects.json");
    std::fs::create_dir_all(own_path.parent().unwrap_or(&paths.data))?;
    tw_core::fsutil::write_atomic(&own_path, serde_json::to_vec_pretty(&own)?.as_slice())?;
    Ok(())
}

/// `--demo --scenario=compile-error` (artboard 03E) and its LaTeX twin (03E-tex).
pub const SCENARIO_COMPILE_ERROR: &str = "compile-error";
pub const SCENARIO_COMPILE_ERROR_TEX: &str = "compile-error-tex";
/// 19D / 19E: a Chinese author name the bundled fonts lack (Typst and pdfLaTeX).
pub const SCENARIO_MISSING_LETTERS: &str = "missing-letters";
/// 19D / 19E unfilled fields: a Blank Typst certificate with two empty fields.
pub const SCENARIO_UNFILLED_FIELDS: &str = "unfilled-fields";
/// 03M: the seminar paper needs `algorithm2e`, which the dev TeX does not ship.
pub const SCENARIO_INSTALL_PACKAGE_TEX: &str = "install-package-tex";
/// 03M-offline: same missing package, but the install fails offline.
pub const SCENARIO_OFFLINE_PACKAGE_TEX: &str = "offline-package-tex";

/// Unsaved edits that make the seminar paper use `algorithm2e` (03M):
/// `(file, anchor, inserted text, insert before the anchor)`.
pub fn package_install_tex_edits() -> [(&'static str, &'static str, &'static str, bool); 2] {
    [
        ("main.tex", "\\usepackage{csquotes}\n", "\\usepackage[ruled,vlined]{algorithm2e}\n", false),
        (
            "chapters/03-dense-retrieval.tex",
            "Mosaic keeps one vector per token",
            "\\begin{algorithm}[t]\n  \\caption{Retrieve, then rerank}\n\\end{algorithm}\n\n",
            true,
        ),
    ]
}

/// The 03E typo: chapter 3, line 24 cites `@corrigan2024sirg` (refs.bib has
/// `corrigan2024segmentlevel`). Returns (file, correct line ending, broken line ending).
/// The app applies it as an *unsaved* edit (crash journal), so the first build
/// from disk succeeds and the preview shows "Showing last successful build".
pub fn compile_error_typo() -> (&'static str, &'static str, &'static str) {
    ("chapters/03-retrieval.typ", "Tessera @corrigan2024segmentlevel\n", "Tessera @corrigan2024sirg\n")
}

/// The 03E-tex typo: chapter 3, line 20 writes `\autocitee` instead of
/// `\autocite` (undefined control sequence). Applied as an unsaved journal edit
/// like [`compile_error_typo`]. Returns (file, correct line, broken line).
pub fn compile_error_tex_typo() -> (&'static str, &'static str, &'static str) {
    (
        "chapters/03-dense-retrieval.tex",
        "act as negatives for each query \\autocite{ballard2020twotower}.\n",
        "act as negatives for each query \\autocitee{ballard2020twotower}.\n",
    )
}

/// Root of the seeded Master's thesis.
pub fn masters_thesis_root(paths: &Paths) -> PathBuf {
    paths.projects_default.join("masters-thesis")
}

/// 19D-letters / 19E-letters: the Typst thesis mentions 王小明 on line 9 of
/// chapter 3 (the bundled fonts lack CJK letters). Returns (file, clean, with name).
pub fn missing_letters_typst_edit() -> (&'static str, &'static str, &'static str) {
    (
        "chapters/03-retrieval.typ",
        "at inference time @bellweather2020hidden.",
        "at inference time 王小明 @bellweather2020hidden.",
    )
}

/// 19D-tex: the pdfLaTeX seminar paper mentions 王小明 on line 20 of chapter 3.
pub fn missing_letters_tex_edit() -> (&'static str, &'static str, &'static str) {
    (
        "chapters/03-dense-retrieval.tex",
        "act as negatives for each query \\autocite{ballard2020twotower}.",
        "act as negatives for each query 王小明 \\autocite{ballard2020twotower}.",
    )
}

/// Root of the seeded seminar paper (the demo LaTeX project).
pub fn seminar_paper_root(paths: &Paths) -> PathBuf {
    paths.projects_default.join(SEMINAR_PAPER_FOLDER)
}

/// `--demo` sets `onboarding.done = true` unless `--onboarding` (review 11A–11G).
pub fn apply_onboarding_flag(paths: &Paths, onboarding: bool) -> AppResult<()> {
    let mut settings: Settings = fsutil::read_toml_or_default(&paths.settings())?;
    if settings.onboarding.done == !onboarding {
        return Ok(());
    }
    settings.onboarding.done = !onboarding;
    if onboarding {
        settings.onboarding.step = None;
    }
    fsutil::write_toml_atomic(&paths.settings(), &settings)
}

/// Writes the project folder; returns its demo library (if any).
/// 03A's status bar counts the whole manuscript, not the open chapter.
fn write_ui_state(root: &Path) -> AppResult<()> {
    let blob = r#"{"v":2,"pane":"preview","words":"total"}"#;
    let state = serde_json::json!({ "thesis_ui": 2, "ui_state": blob });
    let dir = root.join(".thesis");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("ui.json"), serde_json::to_string_pretty(&state)?)?;
    Ok(())
}

fn write_project(root: &Path, p: &DemoProject) -> AppResult<Option<DemoLibrary>> {
    let library = research::library_for(p.folder);
    if let Some(lib) = &library {
        lib.write(root)?;
    }
    if p.id == MASTERS_THESIS_ID {
        for (rel, contents) in MASTERS_THESIS_FILES {
            write(root, rel, contents)?;
        }
        write_prior_exports(root)?;
        return Ok(library);
    }
    if p.id == foreign_latex::FOREIGN_LATEX_ID {
        foreign_latex::write(root, ts(p.created))?;
        return Ok(library);
    }
    if p.id == SEMINAR_PAPER_ID {
        for (rel, contents) in SEMINAR_PAPER_FILES {
            write(root, rel, contents)?;
        }
        for (rel, bytes) in SEMINAR_PAPER_FIGURES {
            write_bytes(root, rel, bytes)?;
        }
        write_bytes(root, ".thesis/build/main.pdf", SEMINAR_PAPER_GOOD_PDF)?;
        write_bytes(root, ".thesis/build/main.good.pdf", SEMINAR_PAPER_GOOD_PDF)?;
        // The library's generated bib, so every `\autocite` key resolves.
        write(root, "refs.bib", &library.as_ref().map(|l| l.refs_bib()).unwrap_or_default())?;
    } else {
        let includes: String =
            p.chapters.iter().map(|(stem, _, _)| format!("#include \"chapters/{stem}.typ\"\n")).collect();
        let main = match p.template.2 {
            Some(variant) => {
                write(root, "template.typ", &uni_ms_template(p.title, variant))?;
                format!("#import \"template.typ\": thesis, config\n#show: thesis.with(..config)\n\n{includes}")
            }
            None => format!(
                "#set document(title: \"{title}\", author: \"Lena Hoffmann\")\n#set page(paper: \"a4\", numbering: \"1\")\n#set text(lang: \"en\")\n#set heading(numbering: \"1.1\")\n\n#align(center, text(17pt, weight: \"bold\")[{title}])\n#align(center)[Lena Hoffmann · University of Münster]\n\n{includes}",
                title = p.title
            ),
        };
        write(root, "main.typ", &main)?;
        for (stem, title, body) in p.chapters {
            write(root, &format!("chapters/{stem}.typ"), &format!("= {title}\n\n{body}"))?;
        }
        write(root, "refs.bib", &library.as_ref().map(|l| l.refs_bib()).unwrap_or_default())?;
    }
    let submitted = p.status != ProjectStatus::Writing;
    let chapters = if p.id == SEMINAR_PAPER_ID {
        SEMINAR_PAPER_CHAPTERS
            .iter()
            .map(|(file, title, target_words, done)| Chapter {
                file: (*file).into(),
                title: (*title).into(),
                target_words: Some(*target_words),
                done: *done,
            })
            .collect()
    } else {
        p.chapters
            .iter()
            .map(|(stem, title, _)| Chapter {
                file: format!("chapters/{stem}.typ"),
                title: (*title).into(),
                target_words: Some(1500),
                done: submitted,
            })
            .collect()
    };
    let manifest = Manifest {
        schema: 1,
        id: p.id.parse()?,
        title: p.title.into(),
        short_title: p.short_title.map(Into::into),
        kind: p.kind,
        status: p.status,
        language: Language::En,
        field: Some("Informatics".into()),
        due: p.due,
        page_limit: None,
        created: ts(p.created),
        engine: EngineSpec {
            kind: p.engine,
            version: match p.engine {
                EngineKind::Typst => "0.15.1".into(),
                EngineKind::Latex => "tex-2026".into(),
            },
            main: if p.engine == EngineKind::Typst { "main.typ".into() } else { "main.tex".into() },
            latex: (p.engine == EngineKind::Latex).then_some(LatexSpec {
                compiler: LatexCompiler::Pdflatex,
                bibliography: BibTool::Biber,
                shell_escape: false,
            }),
        },
        template: TemplateRef {
            id: p.template.0.into(),
            version: p.template.1.into(),
            variant: p.template.2.map(Into::into),
        },
        outline: Outline { chapters },
        vcs: VcsConfig::default(),
        export: Default::default(),
        // Issue 13 §4 board 20J: one demo project has German spell check as its own setting.
        writing: if p.id == "01JC8ZK6Q3MZ2T5YH0A1B2C3D5" {
            WritingConfig { spell_languages: Some(vec!["de_DE".into()]), ..Default::default() }
        } else {
            Default::default()
        },
        collections: library.as_ref().map(|l| l.collections.clone()).unwrap_or_default(),
        extra: Default::default(),
    };
    write(root, MANIFEST_FILE, &manifest.to_toml()?)?;
    Ok(library)
}

/// A prior export on 09A "Last exports":
/// (file, preset id, preset name, pages, bytes, version, created).
pub type PriorExport = (&'static str, &'static str, &'static str, Option<u32>, u64, &'static str, &'static str);

pub const PRIOR_EXPORTS: &[PriorExport] = &[
    // The milestones' PDFs (05A "PDF · 38 pp"): exported when v22 / v20 were saved.
    ("Thesis_v22_review.pdf", "review", "Supervisor review", Some(38), 2_100_000, "v22", "2026-11-04T16:45:00Z"),
    ("Thesis_v20_ch2.pdf", "review", "Supervisor review", Some(24), 1_400_000, "v20", "2026-10-28T18:03:00Z"),
    ("thesis-source-v18.zip", "source", "Source bundle", None, 6_800_000, "v18", "2026-10-15T09:30:00Z"),
];

/// `exports/.index.json` (format: `app::services::export::ExportIndex`) with the
/// prior exports, plus small placeholder files so "Show in Finder" / "Open" work.
fn write_prior_exports(root: &Path) -> AppResult<()> {
    let dir = root.join("exports");
    std::fs::create_dir_all(&dir)?;
    let mut records = Vec::new();
    for (i, (file, preset, preset_name, pages, bytes, version, created)) in PRIOR_EXPORTS.iter().enumerate() {
        let path = dir.join(file);
        if file.ends_with(".zip") {
            // An empty zip archive (just the end-of-central-directory record).
            let mut eocd = b"PK\x05\x06".to_vec();
            eocd.extend([0u8; 18]);
            std::fs::write(&path, eocd)?;
        } else {
            std::fs::write(&path, placeholder_pdf(&format!("{file} (demo placeholder)")))?;
        }
        let pages = pages.map_or("null".to_string(), |p| p.to_string());
        records.push(format!(
            r#"    {{
      "id": "01JCDEMOEXPORT{i:012}",
      "file_name": "{file}",
      "path": {path},
      "preset_id": "{preset}",
      "preset_name": "{preset_name}",
      "pages": {pages},
      "bytes": {bytes},
      "version": "{version}",
      "created_at": "{created}"
    }}"#,
            path = json_string(&path.display().to_string()),
        ));
    }
    let json = format!("{{\n  \"schema\": 1,\n  \"records\": [\n{}\n  ]\n}}\n", records.join(",\n"));
    std::fs::write(dir.join(".index.json"), json)?;
    Ok(())
}

/// JSON string literal.
fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A valid one-page A4 PDF showing `text` (ASCII), with a correct xref table.
fn placeholder_pdf(text: &str) -> Vec<u8> {
    let text: String = text.chars().filter(|c| c.is_ascii() && !matches!(c, '(' | ')' | '\\')).collect();
    let stream = format!("BT /F1 14 Tf 72 770 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    out
}

fn write(root: &Path, rel: &str, contents: &str) -> AppResult<()> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, contents)?;
    Ok(())
}

fn write_bytes(root: &Path, rel: &str, bytes: &[u8]) -> AppResult<()> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Backdate every project file (not `.git/`) so "last edited" matches the design.
fn set_mtimes(root: &Path, at: DateTime<Utc>) -> AppResult<()> {
    let t: SystemTime = at.into();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)?.flatten() {
            let path = e.path();
            if e.file_name() == ".git" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else {
                std::fs::File::options().write(true).open(&path)?.set_modified(t)?;
            }
        }
    }
    Ok(())
}

fn uni_ms_template(title: &str, variant: &str) -> String {
    format!(
        // Same shape as `templates::scaffold_project` output (one `config`
        // dictionary; the Typst import uses the plain package version, the
        // `+tw.2` revision is pinned in thesis.toml).
        r#"// Template settings for this project: one `config` dictionary.
// Edited by Document Settings (or by hand); `main.typ` applies it.
// Template: Uni Münster 0.1.0+tw.2 (unofficial community template by Florian Bohlken, MIT)
#import "@tw/uni-ms-thesis:0.1.0": thesis

#let config = (
  variant: "{variant}",
  lang: "en",
  title: "{title}",
  author: "Lena Hoffmann",
  email: "{EMAIL}",
  matric: "512347",
  degree: "{degree}",
  supervisor: "Prof. Dr. Anna Weber",
  first-assessor: "Prof. Dr. Anna Weber",
  second-assessor: "Dr. Jonas Brandt",
  university: "University of Münster",
  location: "Münster",
  submission: none,
  logo: auto,
  abstract: none,
  acknowledgements: none,
  front-matter: (
    abstract: false,
    toc: {toc},
    toc-depth: 2,
    list-of-figures: false,
    list-of-tables: false,
    acknowledgements: false,
    bibliography: true,
    appendix: false,
    declaration: {toc},
  ),
  parts-before: ("abstract", "toc", "list-of-figures", "list-of-tables", "acknowledgements"),
  parts-after: ("bibliography", "appendix", "declaration"),
  body-font: auto,
  body-size: 11,
  citation-style: "ieee",
)
"#,
        degree = if variant == "bachelor" { "Bachelor of Science" } else { "Master of Science" },
        toc = variant != "expose",
    )
}

const RAG_SHIFT_INTRO: &str = "Retrieval-augmented models are usually evaluated on the same distribution they\nwere tuned on. We ask how robust they are when the corpus or the questions shift.\n";
const RAG_SHIFT_SETUP: &str = "We train on Natural Questions and evaluate on BioASQ, FiQA and a held-out\ntime slice of Wikipedia. Retrievers: BM25, Dune and Contriever.\n";
const LEGAL_INTRO: &str = "Legal professionals search large collections of court decisions. Lexical\nsearch misses paraphrased arguments; neural rankers promise to close this gap.\n";
const LEGAL_METHOD: &str =
    "We fine-tune a cross-encoder on German Federal Court decisions and re-rank the\ntop 100 BM25 candidates.\n";
const LEGAL_CONCLUSION: &str = "Neural re-ranking improves nDCG\\@10 by 7.4 points over BM25 at moderate cost.\n";
const EXPOSE_BODY: &str = "This exposé proposes a Master's thesis on adaptive retrieval: deciding during\ngeneration when a language model should consult an external corpus.\n";
const DUNE_SUMMARY: &str = "Dense Passage Retrieval trains a dual encoder with in-batch negatives and beats\nBM25 on several open-domain QA benchmarks.\n";
const BM25_BODY: &str = "BM25 scores documents by term frequency with saturation and length\nnormalisation. Despite its age it remains a strong zero-shot baseline.\n";
const METRICS_BODY: &str = "We compare precision\\@k, MAP, MRR and nDCG on TREC Robust04.\n";
const QE_BODY: &str = "Pseudo-relevance feedback expands the query with terms from the top-ranked\ndocuments (RM3).\n";

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::{ProjectFilter, ProjectSort};

    /// `\autocite` keys in a chapter (optional page argument allowed).
    fn tex_cite_keys(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find("\\autocite") {
            rest = &rest[i + "\\autocite".len()..];
            while let Some(r) = rest.strip_prefix('[') {
                match r.find(']') {
                    Some(j) => rest = &r[j + 1..],
                    None => return out,
                }
            }
            let Some(r) = rest.strip_prefix('{') else { return out };
            let Some(j) = r.find('}') else { return out };
            out.extend(r[..j].split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()));
            rest = &r[j + 1..];
        }
        out
    }

    /// `pdflatex`/`biber` directory from `TW_TEX_ROOT` (skip TeX tests without it).
    fn tex_bin_dir() -> Option<PathBuf> {
        let root = PathBuf::from(std::env::var_os("TW_TEX_ROOT")?);
        std::fs::read_dir(root.join("bin")).ok()?.flatten().map(|e| e.path()).find(|p| p.join("pdflatex").is_file())
    }

    fn page_count(log: &str) -> Option<u32> {
        let line = log.lines().find(|l| l.contains("Output written on"))?;
        let rest = &line[line.find('(')? + 1..];
        rest[..rest.find(" pages")?].trim().parse().ok()
    }

    fn run_tex(bin: &Path, program: &str, args: &[&str], cwd: &Path) -> std::process::Output {
        std::process::Command::new(bin.join(program))
            .args(args)
            .current_dir(cwd)
            .output()
            .unwrap_or_else(|e| panic!("{program}: {e}"))
    }

    #[test]
    fn seeds_the_design_world() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = Store::open(&paths.db()).unwrap();
        let t0 = std::time::Instant::now();
        let report = seed_if_needed(&paths, &store).unwrap().expect("first seed");
        eprintln!("seed: {} ms", t0.elapsed().as_millis());
        assert_eq!(report.projects.len(), 10);
        assert!(seed_if_needed(&paths, &store).unwrap().is_none(), "seeded once");

        let c = store.project_counts().unwrap();
        // Issue 6b adds the registered foreign LaTeX folder (needs setup).
        assert_eq!((c.all, c.theses, c.papers_reports, c.archive), (8, 3, 5, 2));

        let recent = store.recent_project().unwrap().unwrap();
        assert_eq!(recent.id.to_string(), MASTERS_THESIS_ID);
        assert_eq!(recent.short_title.as_deref(), Some("Retrieval-Augmented LMs"));
        assert_eq!(recent.page_count, Some(42));
        assert_eq!(recent.due, NaiveDate::from_ymd_opt(2027, 2, 14));
        assert_eq!(recent.current_chapter, Some(3), "chapter 3 of 6");
        assert_eq!(recent.chapter_progress.len(), 6);
        assert_eq!(recent.chapter_progress[..3], [1.0, 1.0, 0.47], "{:?}", recent.chapter_progress);
        // "edited 20 min ago" at 14:36 Berlin, as at 11:00 before Issue 4.
        assert_eq!(recent.last_edited, Some(ts("2026-11-05T13:16:00Z")));
        assert!(recent.word_count.unwrap() > 800, "{:?}", recent.word_count);

        let survey = store.list_projects(ProjectFilter::PapersReports, ProjectSort::Recent).unwrap();
        assert_eq!(survey[0].title, "Sparse vs. Dense Retrieval: A Survey");
        // `read_only` follows the write-latex contract (editable iff `[engine.latex]`);
        // that slice owns the read-only assertion.
        let theses = store.list_projects(ProjectFilter::Theses, ProjectSort::Recent).unwrap();
        let bachelor = theses.iter().find(|p| p.kind == ProjectKind::BachelorsThesis).unwrap();
        assert_eq!(bachelor.status, ProjectStatus::Submitted);
        assert_eq!(bachelor.last_edited, Some(authored("2024-07-15T12:00:00Z")));

        // Real sources: chapter 3 as in 03A, git repo with the 05A history.
        let root = &report.projects[0].1;
        let ch3 = std::fs::read_to_string(root.join("chapters/03-retrieval.typ")).unwrap();
        let lines: Vec<&str> = ch3.lines().collect();
        assert_eq!(lines[0], "#import \"../template.typ\": *");
        assert_eq!(lines[2], "= Retrieval Strategies <ch:retrieval>");
        assert_eq!(lines[20], ") <tab:granularity>");
        assert!(lines[23].starts_with("the whole output @abernathy2020selecting, Tessera @corrigan"));
        assert_eq!(vcs::latest_version(root).unwrap().map(|(v, _)| v), Some(24), "05A history (see history.rs)");
        let template = std::fs::read_to_string(root.join("template.typ")).unwrap();
        // Typst package versions are plain x.y.z; the +tw.2 revision is pinned in thesis.toml.
        assert!(template.contains("#import \"@tw/uni-ms-thesis:0.1.0\": thesis"));
        assert_eq!(template.matches("#let config").count(), 1);
        // 09A "Last exports" (gitignored, not part of the initial commit).
        let index = std::fs::read_to_string(root.join("exports/.index.json")).unwrap();
        for (file, ..) in PRIOR_EXPORTS {
            assert!(index.contains(&format!("\"file_name\": \"{file}\"")), "{index}");
            assert!(root.join("exports").join(file).is_file());
        }
        assert!(std::fs::read(root.join("exports/Thesis_v22_review.pdf")).unwrap().starts_with(b"%PDF-1.4"));

        // Issue 3: libraries, PDFs and notes on disk (00G: 312 papers, 00H: 97 notes in 4 projects).
        let count = |dir: &Path| std::fs::read_dir(dir).map(|d| d.count()).unwrap_or(0);
        let note_count = |dir: &Path| {
            std::fs::read_dir(dir)
                .map(|d| {
                    d.flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                        .filter(|e| e.file_name().to_string_lossy().ends_with(".md"))
                        .count()
                })
                .unwrap_or(0)
        };
        assert_eq!(count(&root.join("library/papers")), 128);
        assert_eq!(note_count(&root.join("notes")), 46);
        // §8: twelve papers stay "PDF not on this Mac"; the rest (plus lewis' arXiv v4) are on disk.
        assert!(count(&root.join("library/pdf")) >= 117, "one PDF per present paper + lewis' arXiv v4");
        let mut keys = std::collections::BTreeSet::new();
        let mut notes = 0;
        for (_, r) in &report.projects {
            if let Ok(d) = std::fs::read_dir(r.join("library/papers")) {
                keys.extend(d.flatten().map(|e| e.file_name()));
            }
            notes += note_count(&r.join("notes"));
        }
        assert_eq!((keys.len() as u32, notes as u32), (ALL_PAPERS, ALL_NOTES));
        let m = Manifest::parse(&std::fs::read_to_string(root.join("thesis.toml")).unwrap()).unwrap();
        assert_eq!(m.collections.len(), 4);
        // Board 20J: one demo project (the Exposé "Adaptive Retrieval") has German spell check as its own setting.
        let expose = report.projects.iter().find(|(_, r)| r.ends_with("expose-adaptive-retrieval")).unwrap();
        let expose_m = Manifest::parse(&std::fs::read_to_string(expose.1.join("thesis.toml")).unwrap()).unwrap();
        assert_eq!(expose_m.writing.spell_languages, Some(vec!["de_DE".to_string()]));
        assert_eq!(m.writing.spell_languages, None);
        let seminar = report.projects.iter().find(|(_, r)| r.ends_with(SEMINAR_PAPER_FOLDER)).unwrap();
        // App-made LaTeX project: `[engine.latex]` makes it editable once the
        // write-latex slice lands; on this branch LaTeX still opens read-only.
        let m = Manifest::parse(&std::fs::read_to_string(seminar.1.join("thesis.toml")).unwrap()).unwrap();
        assert_eq!(m.engine.kind, EngineKind::Latex);
        assert_eq!(m.engine.version, "tex-2026");
        assert_eq!(m.engine.main, "main.tex");
        let latex = m.engine.latex.expect("[engine.latex] on the demo paper");
        assert_eq!(latex.compiler, LatexCompiler::Pdflatex);
        assert_eq!(latex.bibliography, BibTool::Biber);
        assert!(!latex.shell_escape);
        assert_eq!(m.template.id, "latex-blank");
        assert_eq!(m.outline.chapters.len(), SEMINAR_PAPER_CHAPTERS.len());
        assert_eq!(m.outline.chapters[2].file, "chapters/03-dense-retrieval.tex");
        assert!(m.outline.chapters[0].done && !m.outline.chapters[2].done);
        for (rel, _) in SEMINAR_PAPER_FILES {
            assert!(seminar.1.join(rel).is_file(), "{rel}");
        }
        for (rel, bytes) in SEMINAR_PAPER_FIGURES {
            assert_eq!(&std::fs::read(seminar.1.join(rel)).unwrap(), bytes, "{rel}");
        }
        let bib = std::fs::read_to_string(seminar.1.join("refs.bib")).unwrap();
        assert!(bib.contains("@article{fenwick2009weighted,") && bib.contains("@inproceedings{ballard2020twotower,"));
        // Every `\autocite` key used by the chapters is in the demo library bib.
        for (rel, text) in SEMINAR_PAPER_FILES {
            for key in tex_cite_keys(text) {
                assert!(bib.contains(&format!("{{{key},")), "{rel}: refs.bib lacks {key}");
            }
        }

        // Profile + settings.
        let p: Profile = fsutil::read_toml(&paths.profile()).unwrap();
        assert_eq!(p.university.as_deref(), Some("University of Münster"));
        let s: Settings = fsutil::read_toml(&paths.settings()).unwrap();
        assert!(s.onboarding.done);
        apply_onboarding_flag(&paths, true).unwrap();
        let s: Settings = fsutil::read_toml(&paths.settings()).unwrap();
        assert!(!s.onboarding.done);

        // 00J: the cached GitHub repository list (see write_remote_caches).
        assert_eq!(store.library_all_notes_count().unwrap(), ALL_NOTES, "00B 'All Notes'");
        // 00J cache (the sync service reads it; the UI has no demo data).
        let own: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(paths.data.join("sync/github-projects.json")).unwrap())
                .unwrap();
        assert_eq!(own["projects"].as_array().unwrap().len(), 3);
        assert_eq!(own["projects"][1]["name"], "seminar-dense-retrieval");
        assert_eq!(own["projects"][1]["engine"], "latex");
        assert_eq!(own["projects"][2]["name"], "masters-thesis");
        assert_eq!(own["projects"][2]["local_project"], MASTERS_THESIS_ID);
    }

    #[test]
    fn fixture_dir_matches_embedded_files() {
        let dir = masters_thesis_fixture_dir();
        for (rel, contents) in MASTERS_THESIS_FILES {
            assert_eq!(std::fs::read_to_string(dir.join(rel)).unwrap(), *contents, "{rel}");
        }
        let m = Manifest::parse(MASTERS_THESIS_FILES[0].1).unwrap();
        assert_eq!(m.id.to_string(), MASTERS_THESIS_ID);
        assert_eq!(m.outline.chapters.len(), 6);
        // Issue 13 §4 board 20I: every Project page field has a value on the demo thesis.
        assert_eq!(m.kind, ProjectKind::MastersThesis);
        assert_eq!(m.field.as_deref(), Some("Informatics"));
        assert!(m.due.is_some());
        assert_eq!(m.page_limit, Some(80));
        assert_eq!(m.status, ProjectStatus::Writing);
        assert_eq!(m.writing.spell_languages, None, "the main thesis follows the general spell languages");
        assert_eq!(m.export.project_default(), None, "default export is same as all projects (20J)");
    }

    #[test]
    fn seminar_fixture_dir_matches_embedded_files() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("projects").join(SEMINAR_PAPER_FOLDER);
        for (rel, contents) in SEMINAR_PAPER_FILES {
            assert_eq!(std::fs::read_to_string(dir.join(rel)).unwrap(), *contents, "{rel}");
        }
        for (rel, bytes) in SEMINAR_PAPER_FIGURES {
            assert_eq!(std::fs::read(dir.join(rel)).unwrap(), *bytes, "{rel}");
        }
    }

    #[test]
    fn seminar_paper_compiles_with_pdflatex_and_biber() {
        let Some(bin) = tex_bin_dir() else {
            eprintln!("skipping seminar_paper_compiles_with_pdflatex_and_biber: no TW_TEX_ROOT with bin/*/pdflatex");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let p = projects().into_iter().find(|p| p.id == SEMINAR_PAPER_ID).expect("seminar paper");
        let root = tmp.path().join(SEMINAR_PAPER_FOLDER);
        std::fs::create_dir_all(&root).unwrap();
        write_project(&root, &p).unwrap();

        let pass = ["-interaction=nonstopmode", "-file-line-error", "-synctex=1", "-no-shell-escape", "main.tex"];
        let first = run_tex(&bin, "pdflatex", &pass, &root);
        assert!(first.status.success(), "pdflatex (pass 1):\n{}", String::from_utf8_lossy(&first.stdout));
        let biber = run_tex(&bin, "biber", &["main"], &root);
        assert!(biber.status.success(), "biber:\n{}", String::from_utf8_lossy(&biber.stderr));
        for n in 2..=3 {
            let out = run_tex(&bin, "pdflatex", &pass, &root);
            assert!(out.status.success(), "pdflatex (pass {n}):\n{}", String::from_utf8_lossy(&out.stdout));
        }

        let log = std::fs::read_to_string(root.join("main.log")).unwrap();
        let pages = page_count(&log).unwrap_or_else(|| panic!("no page count in the log:\n{log}"));
        eprintln!("seminar paper compiled: {pages} pages");
        assert!(pages >= 10, "the seminar paper should be ~12 pages, got {pages}");
        assert!(!log.contains("There were undefined references"), "undefined references in the log");
        assert!(!log.contains("Citation '"), "undefined citation in the log");
        assert!(!log.contains("Undefined control sequence"), "undefined control sequence in the log");
        assert!(root.join("main.pdf").is_file());
    }
}
