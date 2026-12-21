//! ⌘K budget (overview §9: keystroke → results ≤ 16 ms for 10k items).
//!
//! Builds 10k palette candidates (papers, highlights, notes, manuscript lines)
//! once, then measures `search()` for a typed prefix, a full word, a typo-ish
//! fuzzy query and the empty query (section previews). `nucleo` matchers are
//! reused across calls, like the app's providers.

use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};
use search::{Candidate, PaletteProvider, PaletteSection, StaticProvider, search};

const WORDS: &[&str] = &[
    "retrieval",
    "augmented",
    "generation",
    "granularity",
    "adaptive",
    "reranker",
    "evidence",
    "chapter",
    "evaluation",
    "benchmark",
    "highlight",
    "annotation",
    "citation",
    "paragraph",
    "supervisor",
    "manuscript",
];

/// 10k items with realistic titles and subtitles.
fn candidates(n: usize, section: PaletteSection) -> Vec<Candidate> {
    (0..n)
        .map(|i| {
            let a = WORDS[i % WORDS.len()];
            let b = WORDS[(i * 7 + 3) % WORDS.len()];
            let c = WORDS[(i * 13 + 5) % WORDS.len()];
            Candidate::new(format!("item:{i}"), section, format!("{a} {b} {c} {i}"))
                .subtitle(format!("{b} · {c} · {i}"))
                .keywords(format!("{a}{b}"))
                .boost((i % 97) as u32)
        })
        .collect()
}

fn bench(c: &mut Criterion) {
    // Spread over the four result sections like the demo library.
    let sections =
        [PaletteSection::Papers, PaletteSection::Highlights, PaletteSection::Notes, PaletteSection::Manuscript];
    let mut providers = Vec::new();
    for section in sections {
        providers.push(StaticProvider::new(section, candidates(2_500, section)));
    }
    let refs: Vec<&dyn PaletteProvider> = providers.iter().map(|p| p as &dyn PaletteProvider).collect();

    let mut g = c.benchmark_group("palette_search_10k");
    g.sample_size(30).measurement_time(Duration::from_secs(5));
    for (name, query) in [
        ("empty", ""),
        ("prefix (1 key)", "r"),
        ("prefix (4 keys)", "retr"),
        ("word", "granularity"),
        ("two tokens", "adaptive retrieval"),
        ("fuzzy", "grnularty"),
    ] {
        g.bench_function(name, |b| b.iter(|| search(query, &refs)));
    }
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
