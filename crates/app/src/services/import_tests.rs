//! Import services on the seeded demo world (Master's thesis) against recorded HTTP
//! fixtures (`fixtures/http/**`, served by wiremock; no live network): dropped PDFs,
//! 01C lookup + add, offline queue + retry, Zotero, staged onboarding import,
//! Citations "Fetch from Crossref".

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use library::LibraryService;
use library::health::CitationFix;
use tw_core::{Paths, ProjectId};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::cli::Cli;
use crate::events::{FsChanged, LibraryChanged, VcsStatus};
use crate::state::Notifier;

#[derive(Default)]
struct Events {
    library: Mutex<Vec<LibraryChanged>>,
    progress: Mutex<Vec<(Instant, ImportProgress)>>,
}

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn research_event(&self, e: ResearchEvent) {
        match e {
            ResearchEvent::LibraryChanged(c) => self.library.lock().unwrap().push(c),
            ResearchEvent::ImportProgress(p) => self.progress.lock().unwrap().push((Instant::now(), p.progress)),
            _ => {}
        }
    }
}

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    id: ProjectId,
    root: PathBuf,
    events: Arc<Events>,
    server: MockServer,
}

fn fx(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../fixtures/http/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A PDF whose first page says what a real paper's does (title, authors, arXiv stamp).
fn paper_pdf(title: &str, authors: &str, stamp: &str, variant: &str) -> Vec<u8> {
    use tw_demo::research::pdf::{Block, Page, Run, build, layout};
    let page = Page {
        blocks: vec![
            Block::Header(stamp.to_string()),
            Block::Title(title.to_string()),
            Block::Centered(authors.to_string()),
            Block::Heading("Abstract".into()),
            Block::Para(vec![Run::plain(format!("We study {variant}. Language models are evaluated on many tasks."))]),
        ],
    };
    let (streams, _) = layout(&[page]);
    build(&streams, title, authors)
}

async fn mount(server: &MockServer) {
    let xml = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/atom+xml");
    let json = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/json");
    for (id, file) in [
        ("9912.11370", "arxiv/toolwright.xml"),
        ("9912.26101", "arxiv/published-doi.xml"),
        ("9912.10274", "arxiv/dps.xml"),
        ("9912.10000", "arxiv/grounded.xml"),
    ] {
        Mock::given(path("/api/query")).and(query_param("id_list", id)).respond_with(xml(file)).mount(server).await;
    }
    Mock::given(path("/works/10.5555/2026.4444")).respond_with(json("crossref/work-harbor.json")).mount(server).await;
    Mock::given(path("/works/10.5555/2020.1857")).respond_with(json("crossref/work-dps.json")).mount(server).await;
    Mock::given(path("/works")).respond_with(json("crossref/search-dps.json")).mount(server).await;
    Mock::given(path("/graph/v1/paper/search"))
        .respond_with(json("semanticscholar/search-toolwright.json"))
        .mount(server)
        .await;
    let pdf =
        paper_pdf("External Interfaces Learned from Self-Labelled Text", "Xenia Dunsmore", "arXiv:9912.11370v1", "oa");
    Mock::given(path("/pdf/9912.11370"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(pdf))
        .mount(server)
        .await;
}

fn endpoints(base: &str) -> Endpoints {
    Endpoints {
        crossref: base.into(),
        arxiv: base.into(),
        semantic_scholar: base.into(),
        unpaywall: base.into(),
        arxiv_pdf: base.into(),
    }
}

async fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    // Gadget is in the seed: make room so it can be imported.
    std::fs::remove_file(root.join("library/papers/dunsmore2023external.toml")).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());
    let server = MockServer::start().await;
    mount(&server).await;
    *state.import.endpoints.lock().unwrap() = Some(endpoints(&server.uri()));
    Demo { _tmp: tmp, state, id, root, events, server }
}

async fn until(what: &str, timeout: Duration, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < timeout, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn finished(d: &Demo, batch: &str) -> Option<ImportProgress> {
    d.events
        .progress
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find(|(_, p)| p.batch_id == batch && p.finished)
        .map(|(_, p)| p.clone())
}

/// Latest state of every row of a batch (from the progress events).
fn rows(d: &Demo, batch: &ImportBatch) -> Vec<PendingImport> {
    let mut rows = batch.items.clone();
    for (_, p) in d.events.progress.lock().unwrap().iter().filter(|(_, p)| p.batch_id == batch.batch_id) {
        for it in &p.items {
            if let Some(r) = rows.iter_mut().find(|r| r.id == it.id) {
                *r = it.clone();
            }
        }
    }
    rows
}

#[tokio::test]
async fn dropped_arxiv_pdfs_resolve_with_keys_and_new_rows() {
    let d = demo().await;
    let dir = tempfile::tempdir().unwrap();
    let files = [
        (
            "toolwright.pdf",
            paper_pdf(
                "External Interfaces Learned from Self-Labelled Text",
                "Xenia Dunsmore Sven Selwyn",
                "arXiv:9912.11370v1 [cs.CL] 9 Feb 2023",
                "a",
            ),
        ),
        (
            "harbor.pdf",
            paper_pdf(
                "HARBOR: External State for Frozen Long-Context Models",
                "Yara Northcott",
                "arXiv:9912.26101v1 [cs.CL]",
                "b",
            ),
        ),
        // Already in the library (ballard2020twotower, same arXiv id).
        (
            "dps.pdf",
            paper_pdf(
                "Two-Tower Models for Open-Domain Passage Search",
                "Rosa Ballard",
                "arXiv:9912.10274v3 [cs.CL]",
                "c",
            ),
        ),
    ];
    let mut paths = Vec::new();
    for (name, bytes) in &files {
        let p = dir.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        paths.push(p.display().to_string());
    }
    std::fs::remove_dir_all(d.state.paths.cache.join("http")).ok();
    let t = Instant::now();
    let batch = super::paths(&d.state, d.id, paths).await.unwrap();
    // Rows appear instantly as pending.
    assert_eq!(batch.items.len(), 3);
    assert!(batch.items.iter().all(|i| i.state == PendingState::Queued));
    assert_eq!(batch.items[0].label, "toolwright.pdf");
    let page = crate::services::library::list(&d.state, Some(d.id), Default::default()).await.unwrap();
    assert!(page.importing > 0 || finished(&d, &batch.batch_id).is_some());

    until("batch", Duration::from_secs(20), || finished(&d, &batch.batch_id).is_some()).await;
    let elapsed = t.elapsed();
    eprintln!("3 dropped PDFs resolved in {elapsed:?} (recorded responses)");
    let done = finished(&d, &batch.batch_id).unwrap();
    assert_eq!((done.done, done.total), (3, 3));
    assert_eq!(done.summary.as_deref(), Some("Imported 2 papers · 1 duplicate"));
    let rows = rows(&d, &batch);
    let pdf = PdfEngineCheck::available();
    if pdf {
        assert_eq!(rows[0].citekey.as_deref(), Some("dunsmore2023external"), "{rows:?}");
        assert_eq!(rows[0].state, PendingState::Done);
        assert_eq!(rows[2].state, PendingState::Duplicate);
        assert_eq!(rows[2].citekey.as_deref(), Some("ballard2020twotower"));
        let svc = LibraryService::new(&d.root);
        let tool = svc.paper("dunsmore2023external").unwrap();
        assert_eq!(tool.year, Some(2023));
        assert!(!tool.needs_review);
        assert_eq!(tool.attachments.len(), 1);
        let harbor_key = rows[1].citekey.clone().unwrap();
        let harbor = svc.paper(&harbor_key).unwrap();
        assert_eq!(harbor.venue.as_deref(), Some("Array"), "published DOI → Crossref venue");
        assert_eq!(harbor.arxiv.as_deref(), Some("9912.26101"));
        assert!(d.state.library.is_fresh(d.id, "dunsmore2023external"));
        let added: Vec<String> = d
            .events
            .library
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.kind == crate::events::LibraryChangeKind::Added)
            .flat_map(|c| c.citekeys.clone())
            .collect();
        assert!(added.contains(&"dunsmore2023external".to_string()));
        // refs.bib picks the new paper up (debounced write).
        until("refs.bib", Duration::from_secs(5), || {
            std::fs::read_to_string(d.root.join("refs.bib"))
                .unwrap_or_default()
                .contains("@inproceedings{dunsmore2023external")
                || std::fs::read_to_string(d.root.join("refs.bib"))
                    .unwrap_or_default()
                    .contains("{dunsmore2023external,")
        })
        .await;
        let page = crate::services::library::list(&d.state, Some(d.id), Default::default()).await.unwrap();
        assert_eq!(page.importing, 0);
        assert_eq!(page.total, 129);
        assert!(page.rows.iter().any(|r| r.citekey == "dunsmore2023external" && r.is_new));
    }
    // Progress is coalesced: never two events for one batch within a frame.
    let ev = d.events.progress.lock().unwrap();
    let times: Vec<Instant> = ev.iter().filter(|(_, p)| p.batch_id == batch.batch_id).map(|(t, _)| *t).collect();
    assert!(times.windows(2).all(|w| w[1] - w[0] >= Duration::from_millis(15)), "events closer than a frame");
}

/// PDFium present (vendor/pdfium or `TW_PDFIUM_LIB`)?
struct PdfEngineCheck;
impl PdfEngineCheck {
    fn available() -> bool {
        pdf::PdfEngine::global()
            .validate(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../pdf/tests/fixtures/text.pdf")))
            .is_ok()
    }
}

#[tokio::test]
async fn add_paper_sheet_lookup_and_add() {
    let d = demo().await;
    let q = "https://arxiv.org/abs/9912.11370".to_string();
    let r = lookup(&d.state, d.id, q.clone()).await.unwrap();
    assert_eq!(r.status, LookupStatus::Found);
    let c = r.candidate.clone().unwrap();
    assert_eq!(c.source, MetadataSource::Arxiv);
    assert_eq!(c.citekey, "dunsmore2023external");
    assert_eq!(c.title, "External Interfaces Learned from Self-Labelled Text");
    assert_eq!(c.authors_short, "Dunsmore, Selwyn, Ulverston, et al.");
    assert_eq!(c.year, Some(2023));
    assert!(c.bibtex_ready);
    let oa = c.pdf.clone().unwrap();
    assert!(oa.open_access);
    // Cached per query: no new requests.
    let n = d.server.received_requests().await.unwrap().len();
    assert_eq!(lookup(&d.state, d.id, q.clone()).await.unwrap(), r);
    assert_eq!(d.server.received_requests().await.unwrap().len(), n);
    // Other inputs.
    assert_eq!(lookup(&d.state, d.id, "Toolf".into()).await.unwrap().status, LookupStatus::Invalid);
    let dup = lookup(&d.state, d.id, "arXiv:9912.10274".into()).await.unwrap();
    assert_eq!((dup.status, dup.candidate.unwrap().citekey.as_str()), (LookupStatus::Duplicate, "ballard2020twotower"));

    let added = add(&d.state, d.id, AddPaperRequest { query: q, citekey: None, collection: None, to_read: true })
        .await
        .unwrap();
    assert_eq!(added.row.citekey, "dunsmore2023external");
    assert!(added.row.is_new);
    let svc = LibraryService::new(&d.root);
    let p = svc.paper("dunsmore2023external").unwrap();
    let queue = svc.queue_collection().unwrap().unwrap();
    assert!(p.collections.contains(&queue), "Add to To Read");
    assert!(p.reading.queue_position.is_some());
    if PdfEngineCheck::available() {
        assert_eq!(added.pending, None);
        assert_eq!(p.attachments.len(), 1, "open-access PDF stored");
        assert!(svc.pdf_path(&p.attachments[0].sha).is_file());
    }
    until("refs.bib", Duration::from_secs(5), || {
        std::fs::read_to_string(d.root.join("refs.bib")).unwrap_or_default().contains("dunsmore2023external")
    })
    .await;
    let queue_page = crate::services::library::reading_queue(&d.state, d.id).await.unwrap();
    assert!(format!("{queue_page:?}").contains("dunsmore2023external"));
    // Editing the key with the pencil.
    let r = lookup(&d.state, d.id, "9912.26101".into()).await.unwrap();
    assert_eq!(r.status, LookupStatus::Found);
    let added = add(
        &d.state,
        d.id,
        AddPaperRequest {
            query: "9912.26101".into(),
            citekey: Some("harbor2026".into()),
            collection: None,
            to_read: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(added.row.citekey, "harbor2026");
}

#[tokio::test]
async fn offline_items_wait_and_retry() {
    let d = demo().await;
    *d.state.import.endpoints.lock().unwrap() = Some(endpoints("http://127.0.0.1:9"));
    *d.state.import.offline_after.lock().unwrap() = Duration::from_millis(300);
    let t = Instant::now();
    let batch = paste(&d.state, d.id, "9912.11370".into()).await.unwrap();
    assert_eq!(batch.items[0].label, "arXiv:9912.11370");
    until("offline", Duration::from_secs(10), || rows(&d, &batch)[0].state == PendingState::Offline).await;
    assert!(t.elapsed() >= Duration::from_millis(300), "shows Fetching first");
    assert_eq!(rows(&d, &batch)[0].message.as_deref(), Some("Offline · will retry"));
    assert_eq!(state_importing(&d), 1);
    // Back online.
    *d.state.import.endpoints.lock().unwrap() = Some(endpoints(&d.server.uri()));
    retry(&d.state, d.id).await.unwrap();
    until("retried", Duration::from_secs(10), || rows(&d, &batch)[0].state == PendingState::Done).await;
    assert_eq!(rows(&d, &batch)[0].citekey.as_deref(), Some("dunsmore2023external"));
    assert_eq!(state_importing(&d), 0);
    assert!(LibraryService::new(&d.root).paper("dunsmore2023external").is_ok());
}

fn state_importing(d: &Demo) -> u32 {
    d.state.import.importing(d.id)
}

#[tokio::test]
async fn paste_bibtex_and_lists() {
    let d = demo().await;
    let bib = "@article{doe2024new, title={A New Paper on Retrieval}, author={Doe, Jane}, journal={J}, year={2024}}\n@misc{roe2023other, title={Another One}, author={Roe, Richard}, year=2023}";
    let batch = paste(&d.state, d.id, bib.into()).await.unwrap();
    assert_eq!(batch.items.len(), 2);
    until("bib", Duration::from_secs(10), || finished(&d, &batch.batch_id).is_some()).await;
    let svc = LibraryService::new(&d.root);
    assert_eq!(svc.paper("doe2024new").unwrap().authors[0].family, "Doe");
    assert!(svc.paper("roe2023other").is_ok());
    assert!(paste(&d.state, d.id, "hello".into()).await.is_err());
}

#[tokio::test]
async fn zotero_import_with_collections() {
    let d = demo().await;
    let zdir = zotero_fixture();
    let scan = scan(&d.state, ImportSource::Zotero { path: Some(zdir.path().to_path_buf()) }).await.unwrap();
    assert_eq!((scan.items, scan.pdfs, scan.annotations), (6, 2, 3));
    assert!(scan.better_bibtex);
    assert!(scan.display_path.ends_with("zotero.sqlite"));
    let names: Vec<(&str, u32)> = scan.collections.iter().map(|c| (c.name.as_str(), c.count)).collect();
    assert_eq!(names, vec![("Background", 3), ("  Web", 1), ("Retrieval", 2), ("Tools", 1)]);
    let retrieval = scan.collections.iter().find(|c| c.name == "Retrieval").unwrap().id.clone();
    let tools = scan.collections.iter().find(|c| c.name == "Tools").unwrap().id.clone();
    let opts =
        ImportOptions { collections: vec![retrieval, tools], import_collections: true, import_annotations: true };
    let batch =
        run(&d.state, Some(d.id), ImportSource::Zotero { path: Some(zdir.path().to_path_buf()) }, opts).await.unwrap();
    assert_eq!(batch.items.len(), 2, "union of the selected collections");
    until("zotero", Duration::from_secs(10), || finished(&d, &batch.batch_id).is_some()).await;
    let done = finished(&d, &batch.batch_id).unwrap();
    // ballard2020dense is a duplicate of the seeded ballard2020twotower (same DOI).
    assert_eq!(done.summary.as_deref(), Some("Imported 1 paper · 1 duplicate"));
    let svc = LibraryService::new(&d.root);
    let cols = svc.collections().unwrap();
    let tools_col = cols.iter().find(|c| c.name == "Tools").expect("Tools collection created");
    let retrieval_col = cols.iter().find(|c| c.name == "Retrieval").expect("existing Retrieval reused");
    assert_eq!(cols.iter().filter(|c| c.name == "Retrieval").count(), 1);
    let tool = svc.paper("dunsmore2023external").unwrap();
    assert!(
        tool.collections.contains(&tools_col.id) && tool.collections.contains(&retrieval_col.id),
        "{:?}",
        tool.collections
    );
    assert_eq!(tool.attachments.len(), 1);
    if PdfEngineCheck::available() {
        assert_eq!(tool.highlights.len(), 3);
    }
    assert!(d.events.library.lock().unwrap().iter().any(|c| c.kind == crate::events::LibraryChangeKind::Collections));
}

fn zotero_fixture() -> tempfile::TempDir {
    let src = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/zotero"));
    let dir = tempfile::tempdir().unwrap();
    let conn = rusqlite::Connection::open(dir.path().join("zotero.sqlite")).unwrap();
    conn.execute_batch(&std::fs::read_to_string(src.join("zotero.sql")).unwrap()).unwrap();
    let bbt = rusqlite::Connection::open(dir.path().join("better-bibtex.sqlite")).unwrap();
    bbt.execute_batch(&std::fs::read_to_string(src.join("better-bibtex.sql")).unwrap()).unwrap();
    for att in std::fs::read_dir(src.join("storage")).unwrap().flatten() {
        let to = dir.path().join("storage").join(att.file_name());
        std::fs::create_dir_all(&to).unwrap();
        for f in std::fs::read_dir(att.path()).unwrap().flatten() {
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }
    dir
}

#[tokio::test]
async fn onboarding_import_is_staged_until_the_first_project() {
    let d = demo().await;
    let dir = tempfile::tempdir().unwrap();
    let bib = dir.path().join("library.bib");
    std::fs::write(
        &bib,
        "@article{staged2024paper, title={A Staged Paper}, author={Stage, Sam}, journal={J}, year={2024}}\n",
    )
    .unwrap();
    let b = run(
        &d.state,
        None,
        ImportSource::Bibtex { path: bib.clone() },
        ImportOptions { collections: vec![], import_collections: true, import_annotations: false },
    )
    .await
    .unwrap();
    assert_eq!(b.batch_id, "staged");
    let staged = d.state.settings().onboarding.library_import.clone().unwrap();
    assert_eq!((staged.source.as_str(), staged.items), ("bibtex", 1));
    // Persisted for the next launch.
    let on_disk: tw_core::settings::Settings =
        tw_core::fsutil::read_toml_or_default(&d.state.paths.settings()).unwrap();
    assert!(on_disk.onboarding.library_import.is_some());
    // The hook in `projects::create`.
    run_staged(&d.state, d.id, d.root.clone());
    assert!(d.state.settings().onboarding.library_import.is_none());
    until("staged import", Duration::from_secs(10), || LibraryService::new(&d.root).paper("staged2024paper").is_ok())
        .await;
}

#[tokio::test]
async fn fetch_from_crossref_fills_missing_fields() {
    let d = demo().await;
    let svc = LibraryService::new(&d.root);
    let mut p = library::PaperFile::new("northcott2026harbor", d.state.now());
    p.title = "HARBOR".into();
    p.doi = Some("10.5555/2026.4444".into());
    p.needs_review = true;
    svc.save(&p).unwrap();
    crate::services::library::citation_fix(&d.state, d.id, "northcott2026harbor".into(), CitationFix::FetchCrossref)
        .await
        .unwrap();
    let p = svc.paper("northcott2026harbor").unwrap();
    assert_eq!(p.title, "HARBOR", "existing fields are kept");
    assert_eq!(p.venue.as_deref(), Some("Array"));
    assert_eq!(p.year, Some(2026));
    assert!(!p.authors.is_empty());
    assert!(!p.needs_review);
    // No DOI: by title + first author.
    let mut q = library::PaperFile::new("ballard2020x", d.state.now());
    q.title = "Two-Tower Models for Open-Domain Passage Search".into();
    q.authors = vec![library::Author { family: "Ballard".into(), given: None }];
    svc.save(&q).unwrap();
    crate::services::library::citation_fix(&d.state, d.id, "ballard2020x".into(), CitationFix::FetchCrossref)
        .await
        .unwrap();
    assert_eq!(svc.paper("ballard2020x").unwrap().pages.as_deref(), Some("6372--6384"));
}

/// Live acceptance (§12), not run by default: `TW_LIVE_PDFS=<dir with arXiv PDFs>
/// cargo test -p app live_acceptance -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "live network"]
async fn live_acceptance() {
    let Some(dir) = std::env::var_os("TW_LIVE_PDFS") else { return };
    let d = demo().await;
    *d.state.import.endpoints.lock().unwrap() = None;
    let t = Instant::now();
    let r = lookup(&d.state, d.id, "https://arxiv.org/abs/9912.11370".into()).await.unwrap();
    eprintln!("live lookup in {:?}: {r:?}", t.elapsed());
    let paths: Vec<String> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path().display().to_string()).collect();
    std::fs::remove_dir_all(d.state.paths.cache.join("http")).ok();
    let t = Instant::now();
    let batch = super::paths(&d.state, d.id, paths).await.unwrap();
    until("live batch", Duration::from_secs(60), || finished(&d, &batch.batch_id).is_some()).await;
    let summary: Vec<_> = rows(&d, &batch).iter().map(|r| (r.label.clone(), r.state, r.citekey.clone())).collect();
    eprintln!("live: {} PDFs in {:?}: {summary:?}", batch.items.len(), t.elapsed());
}
