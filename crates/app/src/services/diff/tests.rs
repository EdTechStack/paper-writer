//! Diff service: comparison, stats and overlays on temp repos; the rendered diff of the
//! demo thesis against the real engine (with `TW_ENGINE_BIN` + `TW_COMPONENTS_MANIFEST`).

use std::path::Path;
use std::sync::Arc;

use git2::{Oid, Repository};

use super::*;
use crate::services::frontmatter::tests::demo;

/// Commit the whole working tree (like an autosave) and return the commit id.
pub(crate) fn commit_all(root: &Path, msg: &str) -> Oid {
    let repo = Repository::open(root).unwrap();
    let mut index = repo.index().unwrap();
    index.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None).unwrap();
    index.update_all(["*"].iter(), None).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::now("Test", "test@example.org").unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &parents).unwrap()
}

fn init(files: &[(&str, &str)]) -> (tempfile::TempDir, Oid) {
    let dir = tempfile::tempdir().unwrap();
    Repository::init(dir.path()).unwrap();
    std::fs::write(dir.path().join(".gitignore"), "exports/\n.thesis/\n").unwrap();
    for (p, c) in files {
        let path = dir.path().join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, c).unwrap();
    }
    let oid = commit_all(dir.path(), "Create thesis");
    (dir, oid)
}

const MAIN: &str = "#include \"chapters/01-intro.typ\"\n#include \"chapters/02-method.typ\"\n";

#[test]
fn compare_stats_files_and_overlays() {
    let (dir, v1) = init(&[
        ("main.typ", MAIN),
        ("chapters/01-intro.typ", "= Intro\n\nRetrieval helps @rag.\n"),
        ("chapters/02-method.typ", "= Method\n\nWe retrieve once.\n"),
        ("refs.bib", "@a{rag}"),
    ]);
    let root = dir.path();
    std::fs::write(
        root.join("chapters/02-method.typ"),
        "= Method\n\nWe retrieve once per segment @rag @selfrag.\n\n#figure(table(columns: 1, [x]), caption: [T.]) <tab:t>\n",
    )
    .unwrap();
    std::fs::write(root.join("figure.png"), [0u8, 159, 146, 150]).unwrap();
    let v2 = commit_all(root, "v2");

    let c = compare(root, &v1.to_string(), &v2.to_string(), None).unwrap();
    let files = file_dtos(&c);
    let summary: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.label.as_str(), f.status, f.binary)).collect();
    assert_eq!(
        summary,
        [
            ("chapters/02-method.typ", "Chapter 2", DiffFileStatus::Modified, false),
            ("figure.png", "figure.png", DiffFileStatus::Added, true),
        ]
    );
    // "per segment" + table cell + caption.
    assert_eq!((files[0].words_added, files[0].words_removed), (4, 0));
    let s = stats_dto(&stats_of(&c));
    assert_eq!(s.blocks, "1 table · 2 citations added");
    assert_eq!((s.words_added, s.tables_added, s.citations_added), (4, 1, 2));

    // Restoring v1 from now (05B): the reverse.
    let back = stats_dto(&stats_of(&compare(root, "now", &v1.to_string(), None).unwrap()));
    assert_eq!(back.compared, "−4 words · −1 table · −2 citations");

    let (overlays, changes) = marked_overlays(&c);
    assert_eq!(overlays.len(), 2, "chapter 2 + tw-diff.typ");
    assert!(overlays[0].1.starts_with(doc_tools::diffmark::IMPORT_LINE));
    assert!(changes.iter().any(|m| m.kind == ChangeKind::Changed && m.file == "chapters/02-method.typ"));

    // File filter + key.
    let only = vec!["chapters/01-intro.typ".to_string()];
    let none = compare(root, &v1.to_string(), &v2.to_string(), Some(&only)).unwrap();
    assert!(none.files.is_empty());
    let id: ProjectId = "01JBQ0000000000000000000AA".parse().unwrap();
    let key = diff_key(id, &c, None);
    assert_eq!(key, format!("01jbq0000000000000000000aa~diff~{}~{}", &v1.to_string()[..10], &v2.to_string()[..10]));
    assert_ne!(diff_key(id, &c, Some(&only)), key);

    // Review overlays: changes since v1 in the current text.
    std::fs::write(root.join("chapters/01-intro.typ"), "= Intro\n\nRetrieval really helps @rag.\n").unwrap();
    let r = review_overlays(root, &v1.to_string()).unwrap();
    assert_eq!(r.overlays.len(), 3);
    assert!(r.changes >= 2);
    // `now` keys change with the content.
    let k1 = diff_key(id, &compare(root, &v1.to_string(), "now", None).unwrap(), None);
    std::fs::write(root.join("chapters/01-intro.typ"), "= Intro\n\nRetrieval helps a lot @rag.\n").unwrap();
    let k2 = diff_key(id, &compare(root, &v1.to_string(), "now", None).unwrap(), None);
    assert!(k1.contains("~now-") && k1 != k2);
}

#[test]
fn diff_plan_reads_the_projects_own_font_folder() {
    let d = demo();
    let root = d.thesis_root.clone();
    let base = commit_all(&root, "before fonts");
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    std::fs::write(root.join("fonts/TW-Test.ttf"), b"placeholder").unwrap();
    let p = plan(&root, d.thesis, &base.to_string(), "now", None, &d.state.components, "diff").unwrap();
    let prepared = p.prepared.expect("diff plan prepared");
    assert!(
        prepared.open.font_dirs.iter().any(|dir| dir == &root.join("fonts")),
        "comparison missed the project fonts folder: {:?}",
        prepared.open.font_dirs
    );
}

#[test]
fn location_labels() {
    use engine_host::protocol::HeadingInfo;
    let h = |level, number: Option<&str>, page| HeadingInfo {
        level,
        text: "Retrieval Strategies".into(),
        number: number.map(String::from),
        page,
        span: None,
    };
    let info = DocumentInfo {
        page_count: 40,
        headings: vec![h(1, Some("2"), 10), h(2, Some("2.1"), 11), h(1, Some("3"), 25)],
        front_matter_pages: 6,
        ..Default::default()
    };
    assert_eq!(location(&info, 28), "Chapter 3 · page 23");
    assert_eq!(location(&info, 12), "Chapter 2 · page 7");
    assert_eq!(location(&info, 2), "Page 3");
}

/// The demo thesis: Table 3.1 + edited sentences between two commits, rendered by the
/// real engine; second request cached; pages served.
#[tokio::test(flavor = "multi_thread")]
async fn rendered_diff_of_the_demo_thesis() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    let root = d.thesis_root.clone();
    let ch3 = root.join("chapters/03-retrieval.typ");
    let v24 = std::fs::read_to_string(&ch3).unwrap();
    // v23: no table, older wording.
    let start = v24.find("#figure(").unwrap();
    let end = v24.find("<tab:granularity>").unwrap() + "<tab:granularity>".len();
    let v23 = format!("{}{}", &v24[..start], &v24[end..]).replace("decides after every segment", "decides whether");
    std::fs::write(&ch3, &v23).unwrap();
    let c23 = commit_all(&root, "v23");
    std::fs::write(&ch3, &v24).unwrap();
    let c24 = commit_all(&root, "v24");

    let t = Instant::now();
    let r = render(&d.state, d.thesis, &c23.to_string(), &c24.to_string(), None).await.unwrap();
    let first = t.elapsed();
    eprintln!(
        "first render: {first:?} (dto {} ms), {} pages, changes {:?}",
        r.duration_ms,
        r.pages.len(),
        r.changes.iter().map(|c| (c.n, c.kind, c.page, c.location.clone())).collect::<Vec<_>>()
    );
    assert_eq!(r.fallback, None);
    assert!(!r.cached);
    assert!(r.pages.len() > 10);
    assert!(r.changes.iter().any(|c| c.kind == DiffChangeKind::Changed), "{:?}", r.changes);
    assert!(r.changes.iter().all(|c| c.location.starts_with("Chapter 3 · page ")), "{:?}", r.changes);
    assert_eq!(r.location, r.changes[0].location);
    assert_eq!(r.stats.blocks, "1 table added");
    assert_eq!(r.files.len(), 1);
    assert!(r.pages[0].url.starts_with(&format!("twpreview://{}/0.svg?h=", r.key)));

    let t = Instant::now();
    let again = render(&d.state, d.thesis, &c23.to_string(), &c24.to_string(), None).await.unwrap();
    eprintln!("cached render: {:?}", t.elapsed());
    assert!(again.cached);
    assert_eq!(again.changes, r.changes);

    // Pages near the first change are prefetched; others render on demand.
    let p = r.changes[0].page as usize;
    let hash = |i: usize| u128::from_str_radix(r.pages[i].url.rsplit("h=").next().unwrap(), 16).unwrap();
    let page = super::page(&d.state, &r.key, p as u32, hash(p)).await.unwrap();
    assert!(String::from_utf8_lossy(&page.bytes).contains("<svg"));
    let last = r.pages.len() - 1;
    assert!(super::page(&d.state, &r.key, last as u32, hash(last)).await.is_some());

    // Working tree vs. a commit (05B "Compared with now"), and the source view.
    let s = stats(&d.state, d.thesis, "now", &c23.to_string(), None).await.unwrap();
    assert_eq!(s.compared, format!("−{} words · −1 table", s.words_removed));
    let src =
        source(&d.state, d.thesis, &c23.to_string(), &c24.to_string(), "chapters/03-retrieval.typ").await.unwrap();
    assert_eq!((src.base_text.as_deref(), src.target_text.as_deref()), (Some(v23.as_str()), Some(v24.as_str())));

    // Supervisor review export (§5): the current text (v24) with changes since v23
    // marked, compiled by a diff host with `tw-mode = review`.
    let overlays = review_overlays(&root, &c23.to_string()).unwrap().overlays;
    // The export hook (slice `vcs`) delegates to the same marks.
    let hook_ctx = crate::services::export::HookCtx::new(&d.state, d.thesis, &root);
    let marked = crate::services::export::hooks().review_diff(&hook_ctx, &c23.to_string()).unwrap();
    assert!(marked.iter().any(|(p, s)| p.ends_with("03-retrieval.typ") && s.contains("#tw-changed")));
    let out = root.join("exports/review.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let mut inputs = engine_host::default_inputs();
    inputs.insert("tw-mode".into(), "review".into());
    let components = d.state.components.components_dir().to_path_buf();
    let version = d.state.store.get_project(d.thesis).unwrap().unwrap().engine_version;
    let bin = engine_host::engine_binary_path(&components, &version);
    let (pages, bytes) = export_review(
        &d.state.diff,
        d.thesis,
        bin,
        root.clone(),
        components,
        crate::services::fonts::project_font_dirs(&d.state.components, &root),
        overlays,
        ReviewExport { out: out.clone(), standard: None, pages: None, inputs, ident: Some(d.thesis.to_string()) },
    )
    .await
    .unwrap();
    assert!(pages > 10, "review PDF pages {pages}");
    assert!(bytes > 1_000, "review PDF bytes {bytes}");
    assert!(out.is_file());
    let _ = std::fs::remove_file(&out);
    d.state.diff.shutdown().await;
}

/// "Re-export from v22": a deleted milestone PDF is rebuilt from the version.
#[tokio::test(flavor = "multi_thread")]
async fn reexports_a_missing_milestone_pdf_from_its_version() {
    if std::env::var_os("TW_ENGINE_BIN").is_none() || std::env::var_os(components::manager::ENV_MANIFEST).is_none() {
        eprintln!("skipped: set TW_ENGINE_BIN and TW_COMPONENTS_MANIFEST");
        return;
    }
    let d = demo();
    let ids: Vec<String> = ["fonts-thesis", "styles-csl", "template:uni-ms-thesis"].map(String::from).to_vec();
    for (id, r) in d.state.components.install(&ids, Arc::new(|_| {})).await {
        assert!(r.is_ok(), "{id}: {r:?}");
    }
    let export = vcs::milestones(&d.thesis_root)
        .unwrap()
        .into_iter()
        .find(|m| m.version == Some(22))
        .and_then(|m| m.export)
        .expect("v22 milestone export");
    let file = d.thesis_root.join(&export);
    let _ = std::fs::remove_file(&file);
    assert!(!file.exists());

    let out = reexport_version(&d.state, d.thesis, 22).await.unwrap();
    assert_eq!(out.version, 22);
    assert!(out.pages > 5, "compiled {} pages", out.pages);
    assert_eq!(std::path::Path::new(&out.path), file);
    let bytes = std::fs::read(&file).unwrap();
    assert!(bytes.starts_with(b"%PDF"), "{} bytes", bytes.len());
    assert!(bytes.len() > 1_000);
}

/// The demo seminar paper: v1 → now rendered by latexdiff; second call cached;
/// the verbatim appendix is reported unmarked; review export and v1 re-export work.
#[tokio::test(flavor = "multi_thread")]
async fn rendered_latex_diff_of_the_seminar_paper() {
    if std::env::var_os("TW_TEX_ROOT").is_none() {
        eprintln!("skipped: set TW_TEX_ROOT to a TeX Live with latexdiff");
        return;
    }
    let d = demo();
    let seminar: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let root = tw_demo::seminar_paper_root(&d.state.paths);
    let started = Instant::now();
    let r = render(&d.state, seminar, "v1", "now", None).await.unwrap();
    eprintln!(
        "latex first render: {:?} (dto {} ms), {} pages, {} changes, unmarked {:?}",
        started.elapsed(),
        r.duration_ms,
        r.pages.len(),
        r.changes.len(),
        r.unmarked
    );
    assert_eq!(r.fallback, None);
    assert!(!r.cached);
    assert!(r.pages.len() >= 10, "{} pages", r.pages.len());
    assert!(!r.changes.is_empty());
    assert!(r.changes.iter().any(|c| c.kind == DiffChangeKind::Insert), "{:?}", r.changes);
    assert!(
        r.changes.windows(2).all(|w| (w[0].page, w[0].y_pt) <= (w[1].page, w[1].y_pt)),
        "changes in document order"
    );
    assert!(r.location.starts_with("Chapter ") || r.location.starts_with("Page "), "{}", r.location);
    assert_eq!(r.unmarked.iter().map(|u| u.label.as_str()).collect::<Vec<_>>(), ["Appendix A"]);
    let part = &r.unmarked[0];
    assert!(part.start_page > 0 && part.end_page > part.start_page, "appendix pages in the marked PDF: {part:?}");
    assert!(part.end_page as usize <= r.pages.len());
    assert!(r.pages[0].url.starts_with(&format!("twpreview://{}/0.png?h=", r.key)));

    let again_at = Instant::now();
    let again = render(&d.state, seminar, "v1", "now", None).await.unwrap();
    let elapsed = again_at.elapsed();
    eprintln!("latex cached render: {elapsed:?}");
    assert!(again.cached);
    assert_eq!(again.changes, r.changes);
    assert!(elapsed < std::time::Duration::from_millis(50), "cache hit took {elapsed:?}");

    let page = r.changes[0].page as usize;
    let hash = u128::from_str_radix(r.pages[page].url.rsplit("h=").next().unwrap(), 16).unwrap();
    let image = super::page(&d.state, &r.key, page as u32, hash).await.unwrap();
    assert!(image.png);
    assert!(image.bytes.starts_with(b"\x89PNG"));

    // Supervisor review (current text with marks since v1) and "re-export from v1".
    let out = root.join("exports/review-latex.pdf");
    let (pages, bytes) = export_review_latex(
        &d.state,
        seminar,
        "v1",
        ReviewExport {
            out: out.clone(),
            standard: None,
            pages: None,
            inputs: engine_host::default_inputs(),
            ident: Some(seminar.to_string()),
        },
    )
    .await
    .unwrap();
    assert!(pages >= 10 && bytes > 1_000);
    assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_file(&out);

    let re = reexport_version(&d.state, seminar, 1).await.unwrap();
    assert!(re.pages >= 10, "v1 re-export pages {}", re.pages);
    assert!(std::fs::read(&re.path).unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_file(&re.path);
    d.state.diff.shutdown().await;
}

#[test]
fn resolves_version_numbers_and_milestone_tags() {
    let (dir, _v1) = init(&[("main.typ", "a")]);
    let root = dir.path();
    std::fs::write(root.join("main.typ"), "b").unwrap();
    let v2 = commit_all(root, "second\n\nThesis-Version: 2\n");
    assert_eq!(git::resolve(root, "v2").unwrap(), Side::Commit(v2));
    assert_eq!(git::resolve(root, "HEAD").unwrap(), Side::Commit(v2));
    let repo = Repository::open(root).unwrap();
    let object = repo.find_object(v2, None).unwrap();
    repo.tag_lightweight("milestone/v2", &object, false).unwrap();
    assert_eq!(git::resolve(root, "milestone/v2").unwrap(), Side::Commit(v2));
    assert!(git::resolve(root, "v9").is_err());
    // A version name works for compare too.
    let c = compare(root, "v2", "HEAD", None).unwrap();
    assert!(c.files.is_empty());
    assert!(diff_key("01JBQ0000000000000000000AA".parse().unwrap(), &c, None).contains("~diff~"));
}

#[test]
fn latex_source_diff_counts_prose_words_only() {
    assert_eq!(prose_word_delta("main.tex", Some("one two"), Some("one two three")), (1, 0));
    assert_eq!(prose_word_delta("chapters/01.tex", Some("one two three"), Some("one")), (0, 2));
    assert_eq!(prose_word_delta("custom.sty", Some("a b"), Some("a b c")), (0, 0));
    assert_eq!(prose_word_delta("pipeline.svg", None, Some("<svg/>")), (0, 0));
}
