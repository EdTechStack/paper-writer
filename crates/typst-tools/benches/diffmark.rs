//! `diffmark` budget (Issue 4 history compare): mark one chapter of the demo
//! thesis against its previous version. The demo chapter is real Typst (~450
//! lines); the "target" changes a sentence and appends a paragraph, which is
//! what the History diff view renders for a normal edit.

use std::path::PathBuf;
use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use typst_tools::diffmark::mark;

fn chapter() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo/projects/masters-thesis");
    let path = root.join("chapters/03-retrieval.typ");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn edited(base: &str) -> String {
    let mut target = base.replacen("Retrieval", "Adaptive retrieval", 1);
    target.push_str(
        "\n\nA final paragraph adds the missing evaluation detail: every retriever is scored on the same \
         held-out questions, and the variance across seeds is reported next to the mean.\n",
    );
    target
}

fn bench(c: &mut Criterion) {
    let base = chapter();
    let target = edited(&base);
    let mut g = c.benchmark_group("diffmark_chapter");
    g.sample_size(30).measurement_time(Duration::from_secs(5));
    g.bench_function("chapter 3 (one edit + one paragraph)", |b| {
        b.iter(|| mark(std::hint::black_box(&base), std::hint::black_box(&target), 1))
    });
    g.bench_function("unchanged chapter", |b| {
        b.iter(|| mark(std::hint::black_box(&base), std::hint::black_box(&base), 1))
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
