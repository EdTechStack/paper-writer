//! Export: filename pattern, page ranges, presets in `thesis.toml`, the
//! persisted index, the source bundle, and (with `TW_ENGINE_BIN` +
//! `TW_COMPONENTS_MANIFEST`) PDF / PDF/A-2b / zip exports end to end.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::events::{FsChanged, VcsStatus};
use crate::services::frontmatter::tests::demo;
use tw_core::project::MANIFEST_FILE;

#[test]
fn filename_pattern() {
    let p = "{short}_v{version}{-preset}";
    assert_eq!(file_stem(p, "Thesis", Some(24), None, "2026-11-05"), "Thesis_v24");
    assert_eq!(file_stem(p, "Thesis", Some(22), Some("review"), "2026-11-05"), "Thesis_v22-review");
    assert_eq!(file_stem(p, "Thesis", None, None, "2026-11-05"), "Thesis");
    assert_eq!(file_stem(p, "Thesis", None, Some("source"), "2026-11-05"), "Thesis-source");
    assert_eq!(file_stem("{short} {date}", "Paper", None, None, "2026-11-05"), "Paper 2026-11-05");
    assert_eq!(file_stem("a/b:{short}", "Thesis", None, None, ""), "a-b-Thesis");
    assert_eq!(file_stem("{version}", "Thesis", None, None, ""), "Thesis", "never empty");
    assert_eq!(short_name(ProjectKind::MastersThesis), "Thesis");
    assert_eq!(short_name(ProjectKind::SeminarReport), "Report");
}

#[test]
fn page_ranges_and_helpers() {
    let r = parse_page_range("1-5, 8,12-").unwrap().unwrap();
    assert_eq!(
        r,
        [
            PageRange { start: 1, end: Some(5) },
            PageRange { start: 8, end: Some(8) },
            PageRange { start: 12, end: None }
        ]
    );
    assert_eq!(parse_page_range(" ").unwrap(), None);
    for bad in ["0-3", "5-2", "x", "1-y"] {
        assert!(parse_page_range(bad).is_err(), "{bad}");
    }
    assert_eq!(short_sha("8f2c0000000091ab").as_deref(), Some("8f2c·91ab"));
    assert_eq!(short_sha("abc"), None);
    assert_eq!(human_size(2_400_000), "2.4 MB");
    assert_eq!(human_size(96_992), "97 KB");
    assert_eq!(sheet_title("When to Retrieve: Adaptive Retrieval"), "When to Retrieve");
}

#[test]
fn preset_dtos() {
    let presets = ExportPreset::defaults();
    let dtos: Vec<_> = presets.iter().map(|p| preset_dto(p, None)).collect();
    let tags: Vec<_> = dtos.iter().map(|d| (d.id.as_str(), d.format, d.tag.as_str(), d.is_default)).collect();
    assert_eq!(
        tags,
        [
            ("submission", ExportFormat::PdfA, "PDF/A-2b", true),
            ("review", ExportFormat::Pdf, "PDF", false),
            ("source", ExportFormat::Zip, ".zip", false)
        ]
    );
    assert_eq!(dtos[1].description, "Line numbers, wide margins and changes since {base} marked.");
    let with_base = preset_dto(&presets[1], Some("v22"));
    assert_eq!((with_base.tag.as_str(), with_base.diff_against.as_deref()), ("PDF · diff v22", Some("last-milestone")));
    assert_eq!(with_base.description, "Line numbers, wide margins and changes since {base} marked.");
}

#[test]
fn review_uses_the_chosen_milestone() {
    let presets = ExportPreset::defaults();
    let review = &presets[1];
    assert_eq!(review.diff_against.as_deref(), Some("last-milestone"));
    assert_eq!(review_against(None, review), Some("last-milestone"));
    assert_eq!(review_against(Some("v22"), review), Some("v22"));
    assert_eq!(review_against(Some("v22"), &presets[0]), Some("v22"));
}

#[test]
fn index_persists_newest_first() {
    let t = tempfile::tempdir().unwrap();
    assert!(ExportIndex::load(t.path()).records.is_empty());
    let rec = |id: &str, file: &str| ExportRecord {
        id: id.into(),
        file_name: file.into(),
        path: t.path().join("exports").join(file),
        preset_id: "submission".into(),
        preset_name: "University submission".into(),
        pages: Some(42),
        bytes: 1000,
        version: None,
        created_at: tw_demo::seed_now(),
    };
    let mut idx = ExportIndex::default();
    idx.push(rec("1", "Thesis.pdf"));
    idx.push(rec("2", "Thesis-review.pdf"));
    idx.push(rec("3", "Thesis.pdf"));
    idx.save(t.path()).unwrap();
    let back = ExportIndex::load(t.path());
    let ids: Vec<_> = back.records.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["3", "2"], "re-export replaces the row for the same file");
    assert!(!back.records[0].dto().exists);
    std::fs::write(t.path().join(INDEX_FILE), "{broken").unwrap();
    assert!(ExportIndex::load(t.path()).records.is_empty());
}

#[test]
fn demo_seed_has_the_09a_exports() {
    let d = demo();
    let idx = ExportIndex::load(&d.thesis_root);
    let rows: Vec<_> = idx
        .records
        .iter()
        .map(|r| {
            let dto = r.dto();
            (dto.file_name, dto.preset_name, dto.pages, dto.bytes, dto.version.unwrap(), dto.exists)
        })
        .collect();
    let s = |v: &str| v.to_string();
    assert_eq!(
        rows,
        [
            (s("Thesis_v22_review.pdf"), s("Supervisor review"), Some(38), 2_100_000, s("v22"), true),
            (s("Thesis_v20_ch2.pdf"), s("Supervisor review"), Some(24), 1_400_000, s("v20"), true),
            (s("thesis-source-v18.zip"), s("Source bundle"), None, 6_800_000, s("v18"), true),
        ]
    );
    assert!(idx.records[0].created_at < tw_demo::seed_now());
    assert_eq!(read_manifest(&d.thesis_root).unwrap().page_limit, Some(80));
}

#[tokio::test]
async fn default_preset_is_written_to_thesis_toml() {
    let d = demo();
    let before = read_manifest(&d.thesis_root).unwrap();
    assert!(before.export.presets.is_empty());
    set_default_preset(&d.state, d.thesis, "review").await.unwrap();
    let m = read_manifest(&d.thesis_root).unwrap();
    let ids: Vec<_> = m.export.presets.iter().map(|p| (p.id.as_str(), p.default)).collect();
    assert_eq!(ids, [("submission", false), ("review", true), ("source", false)]);
    assert!(std::fs::read_to_string(d.thesis_root.join("thesis.toml")).unwrap().contains("[[export.presets]]"));
    assert_eq!(set_default_preset(&d.state, d.thesis, "nope").await.unwrap_err().kind, tw_core::ErrorKind::NotFound);
}

#[tokio::test]
async fn default_export_is_project_mark_then_general_then_first() {
    let d = demo();
    // General default only: the project has no mark of its own (pickPreset uses the general one).
    {
        let mut s = d.state.settings();
        s.export.default_preset = Some("source".into());
        *d.state.settings.write().unwrap() = s;
    }
    let ov = overview(&d.state, d.thesis).await.unwrap();
    let chosen: Vec<_> = ov.presets.iter().filter(|p| p.is_default).map(|p| p.id.as_str()).collect();
    assert_eq!(chosen, ["source"], "no project mark → the general default is the chosen default");
    assert!(
        read_manifest(&d.thesis_root).unwrap().export.project_default().is_none(),
        "overview marking the general default does not write a project mark"
    );

    // Project mark wins over the general setting.
    set_default_preset(&d.state, d.thesis, "review").await.unwrap();
    let ov = overview(&d.state, d.thesis).await.unwrap();
    let marked: Vec<_> = ov.presets.iter().filter(|p| p.is_default).map(|p| p.id.as_str()).collect();
    assert_eq!(marked, ["review"]);

    // Clearing the mark removes presets written only for it; general fallback is back.
    crate::services::project_settings::update(
        &d.state,
        d.thesis,
        crate::commands::project_settings::ProjectSettingChange::DefaultPreset(None),
    )
    .await
    .unwrap();
    let ov = overview(&d.state, d.thesis).await.unwrap();
    let chosen: Vec<_> = ov.presets.iter().filter(|p| p.is_default).map(|p| p.id.as_str()).collect();
    assert_eq!(chosen, ["source"], "general fallback is back and marked as the chosen default");
    assert!(!std::fs::read_to_string(d.thesis_root.join("thesis.toml")).unwrap().contains("[[export.presets]]"));
}

#[tokio::test]
async fn bundle_lists_trackable_files_only() {
    let d = demo();
    let root = &d.thesis_root;
    std::fs::create_dir_all(root.join(".thesis")).unwrap();
    std::fs::write(root.join(".thesis/cache.bin"), b"x").unwrap();
    std::fs::create_dir_all(root.join("exports")).unwrap();
    std::fs::write(root.join("exports/old.pdf"), b"%PDF").unwrap();
    std::fs::write(root.join("figures-new.typ"), b"// untracked but not ignored").unwrap();
    let files = bundle_files(root).unwrap();
    for f in ["main.typ", "template.typ", "refs.bib", "thesis.toml", ".gitignore", "chapters/03-retrieval.typ"] {
        assert!(files.contains(&f.to_string()), "{f} missing from {files:?}");
    }
    assert!(files.contains(&"figures-new.typ".to_string()));
    assert!(files.iter().all(|f| !f.starts_with("exports/") && !f.starts_with(".thesis/") && !f.starts_with(".git/")));

    let out = d._tmp.path().join("bundle.zip");
    let mut calls = 0;
    let (n, bytes) = write_source_bundle(root, &out, &mut |_, _| calls += 1).unwrap();
    assert_eq!(n as usize, files.len());
    assert_eq!(calls, files.len());
    assert_eq!(bytes, std::fs::metadata(&out).unwrap().len());
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    assert_eq!(zip.len(), files.len());
    let mut main = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("masters-thesis/main.typ").unwrap(), &mut main).unwrap();
    assert!(main.contains("#show: thesis.with(..config)"));
}

#[test]
fn latex_source_zip_is_overleaf_ready() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("main.tex", "\\documentclass{article}\n\\begin{document}\\include{chapters/01}\n\\end{document}\n");
    w("settings.tex", "\\twset{title}{Hi}\n");
    w("chapters/01.tex", "\\chapter{One}\n");
    w("figures/arch.pdf", "%PDF");
    w("refs.bib", "@article{x, title={X}}");
    w("custom.sty", "% style");
    w("custom.cls", "% class");
    w(".thesis/build/main.aux", "x");
    w(".thesis/build/main.log", "x");
    w("exports/Old.pdf", "%PDF");
    w("library/pdf/paper.pdf", "%PDF");
    w("main.aux", "x");
    w("main.synctex.gz", "x");

    let files = latex_bundle_files(root).unwrap();
    for want in
        ["main.tex", "settings.tex", "chapters/01.tex", "figures/arch.pdf", "refs.bib", "custom.sty", "custom.cls"]
    {
        assert!(files.contains(&want.to_string()), "{want} missing from {files:?}");
    }
    for bad in ["main.aux", "main.synctex.gz"] {
        assert!(!files.contains(&bad.to_string()), "{bad} is a build product");
    }
    assert!(
        files
            .iter()
            .all(|f| !f.starts_with(".thesis/") && !f.starts_with("exports/") && !f.starts_with("library/pdf/"))
    );

    let spec = LatexSpec {
        compiler: LatexCompiler::Lualatex,
        bibliography: tw_core::project::BibTool::Biber,
        shell_escape: false,
    };
    let out = root.join("bundle.zip");
    let mut calls = 0;
    let (n, bytes) = write_latex_source_bundle(root, &out, spec, &mut |_, _| calls += 1).unwrap();
    assert_eq!(n as usize, files.len() + 1);
    assert_eq!(calls, n as usize);
    assert_eq!(bytes, std::fs::metadata(&out).unwrap().len());
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let mut rc = String::new();
    std::io::Read::read_to_string(
        &mut zip.by_name(&format!("{}/latexmkrc", root.file_name().unwrap().to_string_lossy())).unwrap(),
        &mut rc,
    )
    .unwrap();
    assert!(rc.contains("$pdf_mode = 4;"), "{rc}");
    assert!(rc.contains("LuaLaTeX"), "{rc}");
}

#[tokio::test]
async fn latex_allows_pdfa_and_review_and_blocks_pdfa_on_xelatex() {
    let d = demo();
    let mut m = read_manifest(&d.thesis_root).unwrap();
    m.engine.kind = tw_core::project::EngineKind::Latex;
    m.engine.latex = Some(LatexSpec {
        compiler: LatexCompiler::Pdflatex,
        bibliography: tw_core::project::BibTool::Biber,
        shell_escape: false,
    });
    m.engine.main = "main.tex".into();
    use tw_core::fsutil;
    fsutil::write_toml_atomic_backup(&d.thesis_root.join(MANIFEST_FILE), &m).unwrap();

    // pdfLaTeX: PDF/A and Supervisor review are available.
    let mut o = options("submission");
    o.format = Some(ExportFormat::PdfA);
    let job = prepare(&d.state, d.thesis, o).unwrap();
    assert_eq!(job.format, ExportFormat::PdfA);
    assert!(job.latex.is_some());
    assert!(pdfa_blocked(&m).is_none());
    let o = ExportOptions { format: Some(ExportFormat::Pdf), ..options("review") };
    let job = prepare(&d.state, d.thesis, o).unwrap();
    assert_eq!(job.format, ExportFormat::Pdf);
    assert!(review_against(job.diff_base.as_deref(), &job.preset).is_some());

    // XeLaTeX: PDF/A is refused with the sheet's text; PDF and zip stay available.
    m.engine.latex = Some(LatexSpec {
        compiler: LatexCompiler::Xelatex,
        bibliography: tw_core::project::BibTool::Biber,
        shell_escape: false,
    });
    fsutil::write_toml_atomic_backup(&d.thesis_root.join(MANIFEST_FILE), &m).unwrap();
    assert_eq!(pdfa_blocked(&m).as_deref(), Some("PDF/A needs pdfLaTeX or LuaLaTeX"));
    let ov = overview(&d.state, d.thesis).await.unwrap();
    assert_eq!(ov.pdfa_blocked.as_deref(), Some("PDF/A needs pdfLaTeX or LuaLaTeX"));

    let mut o = options("submission");
    o.format = Some(ExportFormat::PdfA);
    let Err(e) = prepare(&d.state, d.thesis, o) else { panic!("PDF/A must be refused") };
    assert_eq!(e.kind, tw_core::ErrorKind::Invalid);
    assert_eq!(e.message, "PDF/A needs pdfLaTeX or LuaLaTeX");

    let o = ExportOptions { format: Some(ExportFormat::Pdf), ..options("source") };
    let job = prepare(&d.state, d.thesis, o).unwrap();
    assert_eq!(job.format, ExportFormat::Pdf);
    assert!(job.latex.is_some());

    // LuaLaTeX is a PDF/A compiler too.
    let mut lua = m.clone();
    lua.engine.latex = Some(LatexSpec {
        compiler: LatexCompiler::Lualatex,
        bibliography: tw_core::project::BibTool::Biber,
        shell_escape: false,
    });
    assert!(pdfa_blocked(&lua).is_none());
}

/// Supervisor review of the demo LaTeX paper: the LaTeX branch of
/// `diff::export_review` marks changes with latexdiff (owned by 06b/latexdiff).
#[tokio::test(flavor = "multi_thread")]
async fn latex_supervisor_review_export_has_marks() {
    if std::env::var_os("TW_TEX_ROOT").is_none() {
        eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex/biber)");
        return;
    }
    let d = demo();
    let seminar: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());
    let mut o = options("review");
    o.format = Some(ExportFormat::Pdf);
    let job = run(&d.state, seminar, o).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert!(rec.pages.unwrap() >= 2);
    assert!(std::fs::read(&rec.path).unwrap().starts_with(b"%PDF-"));
    // Built by latexdiff (scratch tree), not the unmarked fallback export.
    let root = d.state.store.get_project(seminar).unwrap().unwrap().path;
    let scratch = std::fs::read_dir(root.join(".thesis/diff"))
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("review-"));
    assert!(scratch.is_some(), "review went through latexdiff");
}

/// PDF/A and a page-ranged PDF of the demo LaTeX seminar paper (pdfLaTeX),
/// skipped when no TeX distribution is available.
#[tokio::test(flavor = "multi_thread")]
async fn latex_export_pdfa_and_page_range_end_to_end() {
    if std::env::var_os("TW_TEX_ROOT").is_none() {
        eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex/biber)");
        return;
    }
    let d = demo();
    let seminar: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());

    let ov = overview(&d.state, seminar).await.unwrap();
    assert_eq!(ov.title, "Sparse vs. Dense Retrieval");
    assert!(ov.pdfa_blocked.is_none(), "{:?}", ov.pdfa_blocked);

    // PDF/A-2b (the wrapper injects \DocumentMetadata; pdfLaTeX writes pdfaid).
    let mut o = options("submission");
    o.format = Some(ExportFormat::PdfA);
    let job = run(&d.state, seminar, o).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    eprintln!("LaTeX PDF/A: {} {} bytes {:?} pages", rec.file_name, rec.bytes, rec.pages);
    assert!(rec.exists && rec.pages.unwrap() >= 2);
    assert!(f.summary.unwrap().starts_with("PDF/A-2b validated · "));
    let pdf = std::fs::read(&rec.path).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&pdf).contains("pdfaid:part"), "PDF/A metadata");

    // Page ranges select the requested pages of a plain PDF.
    let mut o = options("review");
    o.format = Some(ExportFormat::Pdf);
    o.file_name = Some("Seminar pages".into());
    o.page_range = Some("1-2".into());
    let job = run(&d.state, seminar, o).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert_eq!(rec.pages, Some(2));
}

#[derive(Default)]
struct Events(Mutex<Vec<WriteEvent>>);

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn write_event(&self, e: WriteEvent) {
        self.0.lock().unwrap().push(e);
    }
}

impl Events {
    async fn finished(&self, job: &str) -> ExportFinished {
        for _ in 0..1200 {
            let found = self.0.lock().unwrap().iter().find_map(|e| match e {
                WriteEvent::ExportFinished(f) if f.job_id == job => Some(f.clone()),
                _ => None,
            });
            if let Some(f) = found {
                return f;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("export {job} did not finish");
    }
    fn progress(&self, job: &str) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                WriteEvent::ExportProgress(p) if p.job_id == job => Some(p.phase.clone()),
                _ => None,
            })
            .collect()
    }
}

fn options(preset: &str) -> ExportOptions {
    ExportOptions {
        preset_id: preset.into(),
        format: None,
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
    }
}

/// PDF/A-2b, PDF (review, page range, arabic numbering) and the source bundle
/// against the real engine; the index survives a reload.
#[tokio::test(flavor = "multi_thread")]
async fn export_pdf_pdfa_and_zip_end_to_end() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    // The seed keeps the 03A draft ahead of v24 (05C); exports start from a version.
    {
        let repo = git2::Repository::open(&d.thesis_root).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.reset(&head.into_object(), git2::ResetType::Hard, None).unwrap();
        let mut opts = git2::StatusOptions::new();
        opts.include_untracked(true).recurse_untracked_dirs(true);
        let untracked: Vec<std::path::PathBuf> = repo
            .statuses(Some(&mut opts))
            .unwrap()
            .iter()
            .filter(|e| e.status().contains(git2::Status::WT_NEW))
            .filter_map(|e| e.path().ok().map(|p| d.thesis_root.join(p)))
            .collect();
        for path in untracked {
            std::fs::remove_file(path).unwrap();
        }
    }
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());
    let seeded = ExportIndex::load(&d.thesis_root).records.len();

    let ov = overview(&d.state, d.thesis).await.unwrap();
    assert_eq!(ov.title, "When to Retrieve");
    assert_eq!(ov.typst_version, "0.15.1");
    // Issue 4: unchanged since the last version → exports are built from it.
    let v = vcs::max_version(&d.thesis_root).unwrap().unwrap();
    assert_eq!(ov.built_from, format!("built from v{v}"));
    assert!(ov.milestones_available);
    // Only an export that saves a milestone carries its number.
    assert_eq!((ov.file_stem.as_str(), ov.milestone_file_stem), ("Thesis", format!("Thesis_v{}", v + 1)));
    assert!(ov.budget.pages > 10 && ov.budget.words > 300 && ov.budget.references > 0, "{:?}", ov.budget);
    assert_eq!((ov.budget.limit, ov.budget.chapters), (Some(80), 6));
    eprintln!("budget: {:?}", ov.budget);

    // 1. University submission: PDF/A-2b.
    let started = std::time::Instant::now();
    let job = run(&d.state, d.thesis, options("submission")).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    eprintln!("PDF/A-2b: {} {} bytes {:?} pages in {:?}", rec.file_name, rec.bytes, rec.pages, started.elapsed());
    assert_eq!(rec.file_name, "Thesis.pdf");
    assert_eq!(rec.version, Some(format!("v{v}")), "built from the current version");
    assert!(rec.exists && rec.pages.unwrap() > 10);
    assert!(f.summary.unwrap().starts_with("PDF/A-2b validated · "));
    let pdf = std::fs::read(&rec.path).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&pdf).contains("pdfaid:part"), "PDF/A metadata");
    assert!(events.progress(&job).contains(&"compiling".to_string()));

    // 2. Supervisor review: plain PDF, pages 1-3, arabic front matter, screen links.
    let mut o = options("review");
    o.page_range = Some("1-3".into());
    o.front_matter_numbering = Some("arabic".into());
    o.link_color = Some("screen".into());
    let job = run(&d.state, d.thesis, o).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert_eq!((rec.file_name.as_str(), rec.pages), ("Thesis-review.pdf", Some(3)));
    assert!(!String::from_utf8_lossy(&std::fs::read(&rec.path).unwrap()).contains("pdfaid:part"));

    // 3. Source bundle.
    let job = run(&d.state, d.thesis, options("source")).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert_eq!(rec.file_name, "Thesis-source.zip");
    let zip = zip::ZipArchive::new(std::fs::File::open(&rec.path).unwrap()).unwrap();
    let names: Vec<_> = zip.file_names().map(|name| name.unwrap().to_string()).collect();
    assert!(names.contains(&"masters-thesis/chapters/03-retrieval.typ".to_string()));
    assert!(names.iter().all(|n| !n.contains("/exports/")), "{names:?}");
    assert!(f.summary.unwrap().contains(" files · "));

    // Front matter form → export: turning on the list of tables adds pages
    // (the edit goes through the session buffer; the export flushes it).
    let before = ExportIndex::load(&d.thesis_root).records[2].pages.unwrap();
    let rows = crate::services::frontmatter::get(&d.state, d.thesis).await.unwrap().front_matter;
    let rows = rows
        .into_iter()
        .map(|r| crate::commands::frontmatter::FrontMatterUpdate {
            enabled: r.enabled || r.key == "list-of-tables",
            side: r.side,
            key: r.key,
            languages: None,
            depth: None,
        })
        .collect();
    crate::services::frontmatter::set_front_matter(&d.state, d.thesis, rows).await.unwrap();
    let job = run(&d.state, d.thesis, options("submission")).await.unwrap();
    let f = events.finished(&job).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let after = f.record.unwrap().pages.unwrap();
    assert!(after > before, "list of tables adds a page: {before} → {after}");

    // 4. Custom name + folder; bad page range fails before starting.
    let mut o = options("review");
    o.file_name = Some("Draft for Anna".into());
    o.folder = Some(d._tmp.path().join("Out").display().to_string());
    o.format = Some(ExportFormat::Pdf);
    let job = run(&d.state, d.thesis, o).await.unwrap();
    let rec = events.finished(&job).await.record.unwrap();
    assert_eq!(rec.path, d._tmp.path().join("Out/Draft for Anna.pdf").display().to_string());
    let mut o = options("review");
    o.page_range = Some("9-2".into());
    assert!(run(&d.state, d.thesis, o).await.is_err());

    // Index persisted (newest first), shown by the overview.
    let idx = ExportIndex::load(&d.thesis_root);
    assert_eq!(idx.records.len(), seeded + 4);
    assert_eq!(idx.records[0].file_name, "Draft for Anna.pdf");
    let ov = overview(&d.state, d.thesis).await.unwrap();
    assert_eq!(ov.last_exports[1].file_name, "Thesis.pdf");
    assert_eq!(ov.last_exports[2].file_name, "Thesis-source.zip");
    assert!(ov.estimated_bytes.is_some());
    assert!(ov.compiler_sha.is_none() || ov.compiler_sha.as_deref().unwrap().contains('·'));
}

/// Issue 12 §3: empty fields ask before a PDF is written, from the unsaved
/// buffer; Export Anyway writes it; a source bundle never asks.
#[tokio::test(flavor = "multi_thread")]
async fn empty_fields_ask_before_pdf_and_export_anyway_writes_it() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());
    let seeded = ExportIndex::load(&d.thesis_root).records.len();

    // Unsaved typing in the open buffer is what gets checked and exported.
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    let (text, _) = session.text("chapters/02-background.typ").await.unwrap();
    let insert = "\n\nCertificate for ⟦Name⟧, again ⟦Name⟧ and ⟦Service period⟧.\n";
    session
        .apply_edits(
            "chapters/02-background.typ",
            vec![crate::services::write::ByteEdit { range: text.len()..text.len(), text: insert.into() }],
            crate::services::write::EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    let disk = std::fs::read_to_string(d.thesis_root.join("chapters/02-background.typ")).unwrap();
    assert!(!disk.contains("⟦Name⟧"), "the field is only in the open buffer");

    let mut pdf = options("submission");
    pdf.format = Some(ExportFormat::Pdf);
    let asked = start(&d.state, d.thesis, pdf.clone(), false).await.unwrap();
    let ExportStart::EmptyFields { fields } = asked else {
        panic!("a PDF with empty fields must ask: {asked:?}");
    };
    assert_eq!(fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Name", "Service period"]);
    assert!(fields.iter().all(|f| f.path == "chapters/02-background.typ" && f.line > 0 && f.to > f.from));
    assert_eq!(ExportIndex::load(&d.thesis_root).records.len(), seeded, "nothing was written");
    assert!(
        events
            .0
            .lock()
            .unwrap()
            .iter()
            .all(|e| !matches!(e, WriteEvent::ExportProgress(_) | WriteEvent::ExportFinished(_))),
        "no export job started before the answer"
    );

    // A source bundle does not ask.
    let bundle = start(&d.state, d.thesis, options("source"), false).await.unwrap();
    let ExportStart::Started { job_id } = bundle else {
        panic!("a source bundle must not ask: {bundle:?}");
    };
    let f = events.finished(&job_id).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    assert!(f.record.unwrap().file_name.ends_with(".zip"));

    // Export Anyway starts the PDF; it is written and the marker printed cleanly.
    let anyway = start(&d.state, d.thesis, pdf, true).await.unwrap();
    let ExportStart::Started { job_id } = anyway else {
        panic!("Export Anyway must start: {anyway:?}");
    };
    let f = events.finished(&job_id).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert!(rec.file_name.ends_with(".pdf"), "{}", rec.file_name);
    assert!(rec.exists && rec.bytes > 0);
    assert!(std::fs::read(&rec.path).unwrap().starts_with(b"%PDF-"));
    let event = session.last_compile_event().expect("compile event");
    assert!(
        event.diagnostics.iter().all(|d| !d.message.starts_with("Missing letters")),
        "⟦ ⟧ must print with the bundled fonts: {:?}",
        event.diagnostics
    );
}

/// Issue 12 §3 Typst: ⟦ ⟧ prints with the bundled fonts without a missing-letters
/// warning, and every empty field is a project warning (not a compiler diagnostic).
#[tokio::test(flavor = "multi_thread")]
async fn typst_field_markers_print_with_bundled_fonts_and_warn_per_marker() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    crate::services::unfilled::register();
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    let (text, _) = session.text("chapters/02-background.typ").await.unwrap();
    session
        .apply_edits(
            "chapters/02-background.typ",
            vec![crate::services::write::ByteEdit {
                range: text.len()..text.len(),
                text: "\n\nCertificate for ⟦Name⟧ and ⟦Service period⟧, again ⟦Name⟧.\n".into(),
            }],
            crate::services::write::EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    crate::services::write::compile_now(&d.state, d.thesis).await.unwrap();
    let event = session.last_compile_event().expect("compile event");
    assert!(event.ok, "{:?}", event.diagnostics);
    assert!(
        event.diagnostics.iter().all(|d| !d.message.starts_with("Missing letters")),
        "⟦ ⟧ must print with the bundled fonts: {:?}",
        event.diagnostics
    );
    assert!(
        event.diagnostics.iter().all(|d| !d.title.starts_with("Fill in: ")),
        "compile events carry compiler diagnostics only: {:?}",
        event.diagnostics
    );
    let warnings = session.refresh_project_warnings(false).await;
    let fields: Vec<_> = warnings.iter().filter(|d| d.title.starts_with("Fill in: ")).collect();
    assert_eq!(
        fields.iter().map(|d| d.title.as_str()).collect::<Vec<_>>(),
        ["Fill in: Name", "Fill in: Service period", "Fill in: Name"]
    );
    for d in fields {
        assert_eq!(d.severity, crate::commands::engine::DiagSeverity::Warning);
    }
}

/// Issue 12 §3: the project warning scan stays quick on a 100-page document in
/// 30 document files, and only files that actually contain `⟦` carry text into
/// the provider (so `placeholders()` parses only what can hold a field).
#[tokio::test]
async fn project_warning_scan_is_cheap_on_100_pages_in_30_files() {
    let d = demo();
    let session = d.state.write.get(&d.state, d.thesis).unwrap();
    let body = "The quick brown fox jumps over the lazy dog. ".repeat(150);
    let dir = d.thesis_root.join("chapters/perf");
    std::fs::create_dir_all(&dir).unwrap();
    let mut includes = String::from("#set page(width: 10cm, height: auto)\n");
    for i in 0..30 {
        std::fs::write(dir.join(format!("page-{i:02}.typ")), format!("= Page {i}\n\n{body}\n")).unwrap();
        includes.push_str(&format!("#include \"chapters/perf/page-{i:02}.typ\"\n"));
    }
    std::fs::write(d.thesis_root.join("main.typ"), includes).unwrap();
    let run = |session: std::sync::Arc<crate::services::write::WriteSession>| async move {
        let t = std::time::Instant::now();
        let mut count = 0;
        for _ in 0..10 {
            let ctx = session.project_warning_context().await;
            count = ctx.texts.len();
        }
        (t.elapsed() / 10, count)
    };
    let (plain, kept) = run(session.clone()).await;
    assert_eq!(kept, 0, "no markers → no text kept for providers");
    std::fs::write(dir.join("page-00.typ"), format!("= Page 0\n\nFrom ⟦Service period⟧.\n{body}\n")).unwrap();
    let (with_marker, kept) = run(session).await;
    assert_eq!(kept, 1, "only the file with a marker is kept");
    eprintln!(
        "project warning scan: {:.2} ms without markers, {:.2} ms with one marker (30 files, ~100 pages)",
        plain.as_secs_f64() * 1000.0,
        with_marker.as_secs_f64() * 1000.0
    );
    assert!(plain < Duration::from_millis(100), "scan too slow: {plain:?}");
    assert!(with_marker < Duration::from_millis(100), "scan too slow: {with_marker:?}");
}

/// Issue 12 §3 LaTeX: pdfLaTeX export of an unsaved field prints `[Service period]`
/// without a missing-letters warning and without touching the user's main file.
#[tokio::test(flavor = "multi_thread")]
async fn latex_export_prints_field_markers_as_brackets() {
    if std::env::var_os("TW_TEX_ROOT").is_none() {
        eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex/biber)");
        return;
    }
    let d = demo();
    let seminar: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());
    let session = d.state.write.get(&d.state, seminar).unwrap();
    let path = "chapters/05-conclusion.tex";
    let (text, _) = session.text(path).await.unwrap();
    session
        .apply_edits(
            path,
            vec![crate::services::write::ByteEdit {
                range: text.len()..text.len(),
                text: "\n\nPeriod: ⟦Service period⟧.\n".into(),
            }],
            crate::services::write::EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    let mut o = options("submission");
    o.format = Some(ExportFormat::Pdf);
    let asked = start(&d.state, seminar, o.clone(), false).await.unwrap();
    let ExportStart::EmptyFields { fields } = asked else {
        panic!("a LaTeX PDF with an empty field must ask: {asked:?}");
    };
    assert_eq!(fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Service period"]);

    let anyway = start(&d.state, seminar, o, true).await.unwrap();
    let ExportStart::Started { job_id } = anyway else {
        panic!("Export Anyway must start: {anyway:?}");
    };
    let f = events.finished(&job_id).await;
    assert!(f.error.is_none(), "{:?}", f.error);
    let rec = f.record.unwrap();
    assert!(rec.file_name.ends_with(".pdf") && rec.exists, "{}", rec.file_name);

    let root = d.state.store.get_project(seminar).unwrap().unwrap().path;
    let main = std::fs::read_to_string(root.join("main.tex")).unwrap();
    assert!(!main.contains("DeclareUnicodeCharacter"), "the user's main.tex stays untouched");
    let log = std::fs::read_to_string(root.join(".thesis/build/last.log")).unwrap();
    assert!(!log.contains("Missing character"), "no missing glyph boxes: {log}");
    assert!(!log.contains("Unicode character"), "no Unicode error: {log}");
}
