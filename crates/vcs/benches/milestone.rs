//! Milestone save budget (overview §9: version save ≤ 150 ms local). A milestone
//! is an annotated tag with export trailers on the current version commit. Each
//! iteration creates the next `milestone/vN`, so the tag scan cost is included,
//! exactly like the History "Milestone" action.

use std::time::Duration;

use chrono::{TimeZone, Utc};
use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use vcs::{Author, MilestoneInfo, create_milestone, init};

fn author() -> Author {
    Author {
        name: Some("Bench".into()),
        email: Some("bench@example.com".into()),
        time: Utc.timestamp_opt(1_700_000_000, 0).single(),
    }
}

fn bench(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("chapters")).unwrap();
    std::fs::write(root.join("main.typ"), "= Thesis\n").unwrap();
    init(root, &author()).unwrap();

    let mut g = c.benchmark_group("milestone_save");
    g.sample_size(20).measurement_time(Duration::from_secs(5));
    g.bench_function("annotated tag (incl. tag scan)", |b| {
        b.iter_batched(
            || {
                let info = MilestoneInfo {
                    title: "Chapter 3 sent to supervisor".into(),
                    note: Some("With export PDF".into()),
                    export: Some("exports/Thesis_v3_review.pdf".into()),
                    export_sha: Some("0123456789abcdef0123456789abcdef".into()),
                    export_pages: Some(42),
                };
                (vcs::next_number(root).unwrap(), info)
            },
            |(version, info)| {
                create_milestone(root, "v1", version, &info, &author()).unwrap();
            },
            BatchSize::PerIteration,
        )
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
