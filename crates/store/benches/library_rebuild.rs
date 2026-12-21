//! FTS rebuild budget (Issue 5 §3.1: rebuild the library index for 300 papers).
//!
//! Setup writes 300 realistic `library/papers/*.toml` files once. Cases:
//! - `files+fts`: read the directory, parse every TOML, upsert rows + FTS (what
//!   `reconcile` does after a library import or a corrupted index).
//! - `fts only`: pre-parsed entries, upsert only (store/FTS cost alone).

use std::time::Duration;

use chrono::Utc;
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use library::LibraryService;
use library::model::{Author, PaperFile};
use search_terms::TERMS;
use store::Store;
use store::library::IndexEntry;
use tw_core::ProjectId;

mod search_terms {
    //! Titles/abstracts with the demo's vocabulary (FTS tokenization matters).
    pub const TERMS: &[&str] = &[
        "retrieval augmented generation dense sparse reranker evidence benchmark",
        "granularity adaptive segmentation passage chunking embedding index",
        "citation metadata resolver arxiv crossref library library index",
        "annotation highlight selection paragraph manuscript supervisor review",
        "evaluation latency throughput memory cache tile render page visible",
    ];
}

const PAPERS: usize = 300;

fn paper(i: usize) -> PaperFile {
    let terms = TERMS[i % TERMS.len()];
    PaperFile {
        schema: 1,
        citekey: format!("bench{:04}", i),
        title: format!("{terms} ({i})"),
        authors: vec![Author { family: "Tester".into(), given: Some("Ada".into()) }],
        year: Some(2020 + (i % 6) as i32),
        venue: Some("Benchmark Conference".into()),
        entry_type: "article".into(),
        doi: Some(format!("10.0000/bench.{i}")),
        arxiv: None,
        url: None,
        pages: Some("1--12".into()),
        abstract_text: Some(format!("{terms}. We measure {terms} on a fixed set.")),
        collections: Vec::new(),
        added: Utc::now(),
        needs_review: false,
        bibtex_extra: Default::default(),
        attachments: Vec::new(),
        reading: Default::default(),
        highlights: Vec::new(),
        extra: Default::default(),
    }
}

fn bench(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let svc = LibraryService::new(root);
    std::fs::create_dir_all(svc.papers_dir()).unwrap();
    for i in 0..PAPERS {
        let p = paper(i);
        std::fs::write(svc.paper_path(&p.citekey), p.to_toml()).unwrap();
    }
    let files = svc.paper_files().unwrap();
    assert_eq!(files.len(), PAPERS);
    let entries: Vec<IndexEntry> =
        files.iter().map(|(p, h)| IndexEntry { paper: p.clone(), file_hash: h.clone() }).collect();

    let store = Store::open(&dir.path().join("app.db")).unwrap();
    let project = ProjectId::new();

    let mut g = c.benchmark_group("library_fts_rebuild_300");
    g.sample_size(20).measurement_time(Duration::from_secs(5));
    g.bench_function("files+fts", |b| {
        b.iter_batched(
            || store.library_clear(project).unwrap(),
            |_| {
                let files = svc.paper_files().unwrap();
                let entries: Vec<IndexEntry> =
                    files.into_iter().map(|(paper, file_hash)| IndexEntry { paper, file_hash }).collect();
                store.library_upsert(project, entries).unwrap();
            },
            BatchSize::PerIteration,
        )
    });
    g.bench_function("fts only", |b| {
        b.iter_batched(
            || store.library_clear(project).unwrap(),
            |_| store.library_upsert(project, entries.clone()).unwrap(),
            BatchSize::PerIteration,
        )
    });
    g.finish();
    store.library_clear(project).unwrap();
}

criterion_group!(benches, bench);
criterion_main!(benches);
