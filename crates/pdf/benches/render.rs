//! Reader budgets (overview §9: page visible ≤ 50 ms warm, ≤ 120 ms cold).
//!
//!   curl -fsSL -o /tmp/rag.pdf https://arxiv.org/pdf/9912.10000v4
//!   TW_BENCH_PDF=/tmp/rag.pdf cargo bench -p pdf
//!
//! Without `TW_BENCH_PDF` the small fixture is used. "Page" = the low-res preview plus
//! every 512 px tile of one page at 100 % zoom on a 2× display (scale 2.03).
//! - cold: the document is reopened (mtime bumped) and nothing is cached;
//! - warm: tiles come from the disk cache (memory LRU hits are faster still).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use pdf::{DiskCache, LOW_RES_SCALE, MemoryLru, PdfEngine, Priority, TILE_SIZE, TileKey};

const PAGE: u32 = 1;
const SCALE: f32 = 2.03;

fn source() -> PathBuf {
    std::env::var_os("TW_BENCH_PDF")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/text.pdf"))
}

fn tiles(e: &PdfEngine, pdf: &std::path::Path) -> Vec<(u32, u32)> {
    let size = e.info(pdf).unwrap().pages[PAGE as usize];
    let (pw, ph) = ((size.w * SCALE).round() as u32, (size.h * SCALE).round() as u32);
    let (nx, ny) = (pw.div_ceil(TILE_SIZE), ph.div_ceil(TILE_SIZE));
    (0..ny).flat_map(|y| (0..nx).map(move |x| (x, y))).collect()
}

fn render_page(e: &PdfEngine, pdf: &std::path::Path, grid: &[(u32, u32)]) -> Vec<(TileKey, Vec<u8>)> {
    let mut out = Vec::with_capacity(grid.len() + 1);
    let low = e.render_page(pdf, PAGE, LOW_RES_SCALE, Priority::Visible).unwrap();
    out.push((TileKey { sha: "bench".into(), page: PAGE, scale: 25, tile: None }, low));
    for &t in grid {
        let b = e.render_tile(pdf, PAGE, SCALE, t, Priority::Visible).unwrap();
        out.push((TileKey { sha: "bench".into(), page: PAGE, scale: 203, tile: Some(t) }, b));
    }
    out
}

fn bench(c: &mut Criterion) {
    let e = PdfEngine::global();
    if e.library_path().is_none() {
        eprintln!("PDFium not found: run scripts/fetch-pdfium.sh");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("paper.pdf");
    std::fs::copy(source(), &pdf).unwrap();
    let grid = tiles(e, &pdf);
    eprintln!("{} with {} tiles per page", source().display(), grid.len());

    let mut g = c.benchmark_group("page_visible");
    g.measurement_time(Duration::from_secs(10)).sample_size(30);
    let mut bump = 0u64;
    g.bench_function("cold (reopen + low + all tiles)", |b| {
        b.iter_batched(
            || {
                // A new mtime makes the engine reopen the document: nothing cached.
                bump += 1;
                let f = std::fs::File::options().append(true).open(&pdf).unwrap();
                f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + bump)).unwrap();
            },
            |_| render_page(e, &pdf, &grid),
            BatchSize::PerIteration,
        )
    });
    g.bench_function("rerender (document open, no tile cache)", |b| b.iter(|| render_page(e, &pdf, &grid)));

    let disk = DiskCache::new(dir.path().join("tiles"), 1 << 30);
    let rendered = render_page(e, &pdf, &grid);
    for (k, v) in &rendered {
        disk.put(k, v);
    }
    g.bench_function("warm (disk cache)", |b| {
        b.iter(|| rendered.iter().map(|(k, _)| disk.get(k).unwrap().len()).sum::<usize>())
    });
    let mut mem = MemoryLru::new(256);
    for (k, v) in &rendered {
        mem.put(k.clone(), std::sync::Arc::new(v.clone()));
    }
    g.bench_function("warm (memory LRU)", |b| {
        b.iter(|| rendered.iter().map(|(k, _)| mem.get(k).unwrap().len()).sum::<usize>())
    });
    g.finish();

    let mut g = c.benchmark_group("text");
    g.measurement_time(Duration::from_secs(5)).sample_size(20);
    g.bench_function("text layer (cold page)", |b| {
        b.iter_batched(
            || {
                bump += 1;
                let f = std::fs::File::options().append(true).open(&pdf).unwrap();
                f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + bump)).unwrap();
            },
            |_| e.text_layer(&pdf, PAGE).unwrap(),
            BatchSize::PerIteration,
        )
    });
    g.bench_function("info (import extraction)", |b| {
        b.iter_batched(
            || {
                bump += 1;
                let f = std::fs::File::options().append(true).open(&pdf).unwrap();
                f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + bump)).unwrap();
            },
            |_| e.info(&pdf).unwrap(),
            BatchSize::PerIteration,
        )
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
