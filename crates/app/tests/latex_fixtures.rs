//! Issue 6b parity run over the three real-world LaTeX fixtures.
//!
//! For each fixture: copy to a temp folder, detect, adopt, open and compile,
//! read outline/headings/words/cites/labels, jump in both directions, spell
//! check, export PDF + PDF/A + source, save a milestone, edit a chapter and
//! render the marked diff. Skips with a printed reason without `TW_TEX_ROOT`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_lib::cli::Cli;
use app_lib::commands::adopt::AdoptParams;
use app_lib::commands::engine::{DocumentInfoDto, Jump};
use app_lib::commands::export::{ExportFormat, ExportOptions};
use app_lib::commands::history::SaveMilestoneRequest;
use app_lib::commands::outline::TextRange;
use app_lib::commands::write::DocChange;
use app_lib::services::export::ExportIndex;
use app_lib::services::{adopt, diff, export, vcs, write as w};
use app_lib::smoke_write::recorder;
use app_lib::state::{AppState, Notifier};
use tw_core::Paths;
use tw_core::project::{BibTool, EngineKind, LatexCompiler, ProjectKind};

struct Fixture {
    name: &'static str,
    title: &'static str,
    main: &'static str,
    compiler: LatexCompiler,
    bibliography: BibTool,
    kind: ProjectKind,
    chapters: &'static [&'static str],
    cited: &'static [&'static str],
    /// A chapter that is edited after the milestone.
    edit: &'static str,
}

const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "overleaf-thesis",
        title: "Sparse and Dense Retrieval for Technical Question Answering",
        main: "main.tex",
        compiler: LatexCompiler::Pdflatex,
        bibliography: BibTool::Biber,
        kind: ProjectKind::MastersThesis,
        chapters: &[
            "chapters/01-introduction.tex",
            "chapters/02-related-work.tex",
            "chapters/03-method.tex",
            "chapters/04-evaluation.tex",
            "chapters/05-conclusion.tex",
        ],
        cited: &["abernathy2020selecting", "fenwick2009weighted", "ballard2020twotower", "falkner2021crossdomain"],
        edit: "chapters/02-related-work.tex",
    },
    Fixture {
        name: "ieee-paper",
        title: "Efficient Passage Re-Ranking with Sparse Signals",
        main: "main.tex",
        compiler: LatexCompiler::Pdflatex,
        bibliography: BibTool::Bibtex,
        kind: ProjectKind::Paper,
        chapters: &["sections/method.tex"],
        cited: &["fenwick2009weighted", "dahlgren2020tokenlevel", "valdez2023selecting"],
        edit: "sections/method.tex",
    },
    Fixture {
        name: "koma-thesis",
        title: "Revision-Aware Retrieval for Maintenance Documentation",
        main: "main.tex",
        compiler: LatexCompiler::Lualatex,
        bibliography: BibTool::Biber,
        kind: ProjectKind::MastersThesis,
        chapters: &[
            "chapters/01-introduction.tex",
            "chapters/02-data.tex",
            "chapters/03-system.tex",
            "chapters/04-results.tex",
        ],
        cited: &["abernathy2020selecting", "ballard2020twotower", "fenwick2009weighted"],
        edit: "chapters/03-system.tex",
    },
];

/// Keeps the shared compile recorder and remembers export failures.
struct TestNotifier {
    rec: Arc<app_lib::smoke_write::Recorder>,
    export_errors: std::sync::Mutex<Vec<String>>,
}

impl Notifier for TestNotifier {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: app_lib::events::FsChanged) {}
    fn vcs_status(&self, _: app_lib::events::VcsStatus) {}
    fn write_event(&self, event: app_lib::events::WriteEvent) {
        if let app_lib::events::WriteEvent::ExportFinished(f) = &event
            && let Some(err) = &f.error
        {
            self.export_errors.lock().unwrap().push(format!("{}: {err}", f.job_id));
        }
        self.rec.write_event(event);
    }
}

fn state(root: &Path) -> (AppState, Arc<TestNotifier>) {
    let paths = Paths::under(root);
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let notifier = Arc::new(TestNotifier { rec: recorder(), export_errors: Default::default() });
    state.set_notifier(notifier.clone());
    (state, notifier)
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap().flatten() {
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/latex").join(name)
}

async fn install_spell_dictionary(state: &AppState) {
    let progress: components::ProgressFn = Arc::new(|_| {});
    let result = state.components.install(&["dict:en_US".to_string()], progress).await;
    for (id, r) in result {
        assert!(r.is_ok(), "installing {id}: {:?}", r.err());
    }
}

async fn wait_compile(id: tw_core::ProjectId, since: Instant, what: &str) -> app_lib::commands::engine::CompileEvent {
    recorder()
        .wait_project(&id.to_string(), since, Duration::from_secs(240))
        .await
        .unwrap_or_else(|e| panic!("{what}: {e}"))
}

async fn export_one(
    state: &AppState,
    notifier: &TestNotifier,
    id: tw_core::ProjectId,
    root: &Path,
    preset: &str,
    format: Option<ExportFormat>,
) {
    let options = ExportOptions {
        preset_id: preset.into(),
        format,
        file_name: None,
        folder: None,
        embed_fonts: true,
        bookmarks: true,
        page_range: None,
        front_matter_numbering: None,
        link_color: None,
        include_drafts: false,
        save_milestone: false,
        milestone_name: None,
        diff_base: None,
    };
    let job = export::run(state, id, options).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(240);
    loop {
        let index = ExportIndex::load(root);
        if let Some(rec) = index.records.iter().find(|r| r.id == job) {
            assert!(rec.path.is_file(), "{preset} export file missing: {}", rec.path.display());
            assert!(std::fs::read(&rec.path).unwrap().len() > 1_000, "{preset} export too small");
            return;
        }
        let errors = notifier.export_errors.lock().unwrap().clone();
        if !errors.is_empty() {
            let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap_or_default();
            panic!("{preset} export failed: {errors:?}\n{log}");
        }
        assert!(Instant::now() < deadline, "{preset} export timed out");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn check_sync(
    state: &AppState,
    id: tw_core::ProjectId,
    info: &DocumentInfoDto,
    pages: &[app_lib::commands::engine::PageInfo],
) {
    let heading = info
        .headings
        .iter()
        .find(|h| h.level == 1 && h.page > 0 && h.path.is_some())
        .expect("a level-1 heading with a page");
    let path = heading.path.clone().unwrap();
    let offset = heading.offset.expect("heading source offset");
    let boxes = w::jump_from_cursor(state, id, &path, offset).await.unwrap();
    assert!(!boxes.is_empty(), "cursor jump found no preview box for {path}:{offset}");
    let page = heading.page as usize;
    let hash = pages.get(page).expect("heading page in the build").hash.clone();
    let text = w::page_text(state, id, heading.page, &hash).await.unwrap();
    // LaTeX page text does not carry per-run source positions; SyncTeX maps the
    // click point. Aim at the heading word on its page.
    let word = heading.text.split_whitespace().next();
    let clean = |s: &str| s.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    let run = word
        .and_then(|w| text.runs.iter().find(|r| clean(&r.text) == clean(w)))
        .or_else(|| text.runs.iter().find(|r| !r.text.trim().is_empty()))
        .expect("heading page has text");
    let hit =
        w::jump_from_click(state, id, heading.page, run.x_pt + 1.0, run.y_pt + run.height_pt / 2.0).await.unwrap();
    assert!(matches!(hit, Some(Jump::Source { .. })), "click did not jump to source: {hit:?}");
}

async fn run_fixture(state: &AppState, notifier: &TestNotifier, f: &Fixture, tmp: &Path) {
    let dst = tmp.join(f.name);
    copy_dir(&fixture_root(f.name), &dst);
    println!("fixtures: start {}", f.name);

    let found = adopt::detect(state, dst.clone()).await.unwrap().expect("LaTeX folder detected");
    assert_eq!(found.title, f.title);
    assert_eq!(found.main.as_deref(), Some(f.main));
    assert_eq!(found.compiler, f.compiler, "{} compiler", f.name);
    assert_eq!(found.bibliography, f.bibliography, "{} bibliography", f.name);
    assert_eq!(found.kind, f.kind, "{} kind", f.name);
    let chapters: Vec<&str> = found.chapters.iter().map(String::as_str).collect();
    assert_eq!(chapters, f.chapters, "{} chapters", f.name);
    assert!(found.bib_entries >= 10, "{} has {} bib entries", f.name, found.bib_entries);
    if f.name == "koma-thesis" {
        assert!(found.main_candidates.contains(&"titlepage-test.tex".to_string()), "{:?}", found.main_candidates);
    }

    let params = AdoptParams {
        path: found.path.clone(),
        title: found.title.clone(),
        kind: found.kind,
        main: f.main.into(),
        compiler: f.compiler,
        bibliography: f.bibliography,
    };
    let summary = adopt::apply(state, params).await.unwrap();
    assert!(!summary.read_only, "{} still read-only after adopt", f.name);
    assert_eq!(summary.engine, EngineKind::Latex);
    let id = summary.id;

    let since = Instant::now();
    let session = w::open_session(state, id).await.unwrap();
    assert!(session.engine_installed, "{} engine not installed", f.name);
    let ev = wait_compile(id, since, f.name).await;
    assert!(ev.ok, "{} does not compile: {:?}", f.name, ev.diagnostics.first());
    assert!(!ev.pages.is_empty(), "{} has no pages", f.name);
    assert_eq!(
        ev.engine_label.as_deref(),
        Some(match f.compiler {
            LatexCompiler::Pdflatex => "pdfLaTeX",
            LatexCompiler::Lualatex => "LuaLaTeX",
            LatexCompiler::Xelatex => "XeLaTeX",
        })
    );

    let info = w::document_info(state, id).await.unwrap();
    assert!(info.page_count > 0);
    assert!(info.headings.iter().any(|h| h.level == 1), "{} has no level-1 heading", f.name);
    assert!(info.body_words > 100, "{} body word count {}", f.name, info.body_words);
    assert!(!info.labels.is_empty(), "{} has no labels", f.name);
    for key in f.cited {
        assert!(
            info.cited_keys.iter().any(|k| k == key),
            "{} did not resolve cite {key}: {:?}",
            f.name,
            info.cited_keys
        );
    }
    let outline = w::outline_get(state, id).await.unwrap();
    assert_eq!(outline.chapters.len(), f.chapters.len(), "{} outline", f.name);
    assert!(outline.total_words > 0, "{} outline word count", f.name);

    check_sync(state, id, &info, &ev.pages).await;

    let typos = w::spell_check(state, id, f.chapters[0], vec![TextRange { from: 0, to: u32::MAX }]).await.unwrap();
    assert!(
        typos.iter().any(|m| m.word == "retreival"),
        "{} spell check: {:?}",
        f.name,
        typos.iter().map(|m| &m.word).collect::<Vec<_>>()
    );

    export_one(state, notifier, id, &dst, "submission", Some(ExportFormat::Pdf)).await;
    export_one(state, notifier, id, &dst, "submission", Some(ExportFormat::PdfA)).await;
    export_one(state, notifier, id, &dst, "source", None).await;

    let saved = vcs::save_milestone(state, id, SaveMilestoneRequest { title: "Imported fixture".into(), note: None })
        .await
        .unwrap();
    let base = saved.entry.label.expect("milestone label");

    let snap = w::doc_open(state, id, f.edit).await.unwrap();
    let at = snap.text.encode_utf16().count() as u32;
    let since = Instant::now();
    w::doc_edit(
        state,
        id,
        f.edit,
        snap.rev,
        vec![DocChange { from: at, to: at, insert: "\n\nA sentence added by the fixture parity run.\n".into() }],
    )
    .await
    .unwrap();
    w::doc_save(state, id, Some(f.edit)).await.unwrap();
    let _ = wait_compile(id, since, &format!("{} edit", f.name)).await;

    let rendered = diff::render(state, id, &base, "now", None).await.unwrap();
    assert!(rendered.fallback.is_none(), "{} rendered diff fallback: {:?}", f.name, rendered.fallback);
    assert!(!rendered.changes.is_empty(), "{} rendered diff has no changes", f.name);

    w::close_session(state, id).await.unwrap();
    println!(
        "fixtures: ok  {} ({} pages, {} words, {} cites, {} labels, {} diff changes)",
        f.name,
        info.page_count,
        info.body_words,
        info.cited_keys.len(),
        info.labels.len(),
        rendered.changes.len()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn every_parity_row_works_on_all_three_fixtures() {
    if std::env::var_os("TW_TEX_ROOT").is_none() {
        eprintln!("skipped: set TW_TEX_ROOT to a TeX Live with pdflatex, lualatex, biber, bibtex and latexdiff");
        return;
    }
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: set TW_COMPONENTS_MANIFEST (dev manifest with dict:en_US for the spell row)");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (state, notifier) = state(tmp.path());
    install_spell_dictionary(&state).await;
    let only = std::env::var("TW_FIXTURES_ONLY").ok();
    for fixture in FIXTURES.iter().filter(|f| only.as_deref().is_none_or(|only| only == f.name)) {
        run_fixture(&state, &notifier, fixture, tmp.path()).await;
    }
    state.diff.shutdown().await;
}
