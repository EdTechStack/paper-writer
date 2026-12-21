//! Extraction + timing on a real arXiv PDF (not in the repo). Run with:
//!
//!   curl -fsSL -o /tmp/rag.pdf https://arxiv.org/pdf/9912.10000v4
//!   TW_REAL_PDF=/tmp/rag.pdf cargo test -p pdf --release --test real_pdf -- --ignored --nocapture

use std::path::PathBuf;
use std::time::Instant;

use pdf::{LOW_RES_SCALE, PdfEngine, Priority, TILE_SIZE};

#[test]
#[ignore = "needs TW_REAL_PDF and PDFium"]
fn real_arxiv_pdf() {
    let Some(path) = std::env::var_os("TW_REAL_PDF").map(PathBuf::from) else {
        eprintln!("TW_REAL_PDF not set");
        return;
    };
    let e = PdfEngine::global();
    assert!(e.library_path().is_some(), "PDFium not found");
    // Private copy so the document is cold.
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("paper.pdf");
    std::fs::copy(&path, &pdf).unwrap();

    let t = Instant::now();
    e.validate(&pdf).unwrap(); // loads PDFium + opens the document
    eprintln!("open (incl. PDFium load): {:?}", t.elapsed());

    // Cold page: low-res preview + every tile of page 3 at 100 % zoom on a 2× display
    // (pages are 620 px wide at 100 % → scale = 620 / 612 × 2).
    let scale = (620.0 / 612.0 * 2.0 * 100.0f32).round() / 100.0;
    let t = Instant::now();
    let low = e.render_page(&pdf, 3, LOW_RES_SCALE, Priority::Visible).unwrap();
    let low_ms = t.elapsed();
    let info_size = e.info(&pdf).unwrap().pages[3];
    let (pw, ph) = ((info_size.w * scale).round() as u32, (info_size.h * scale).round() as u32);
    let (nx, ny) = (pw.div_ceil(TILE_SIZE), ph.div_ceil(TILE_SIZE));
    let t = Instant::now();
    let mut bytes = 0;
    for ty in 0..ny {
        for tx in 0..nx {
            bytes += e.render_tile(&pdf, 4, scale, (tx, ty), Priority::Visible).unwrap().len();
        }
    }
    eprintln!(
        "cold: low.png {:?} ({} B); {}×{} tiles of page 5 at scale {scale}: {:?} ({} KB)",
        low_ms,
        low.len(),
        nx,
        ny,
        t.elapsed(),
        bytes / 1024
    );

    let t = Instant::now();
    let info = e.info(&pdf).unwrap();
    eprintln!("info: {:?}", t.elapsed());
    eprintln!(
        "  pages={} title={:?}\n  candidate={:?}\n  author={:?} doi={:?} arxiv={:?} has_text={}",
        info.page_count, info.meta_title, info.title_candidate, info.meta_author, info.doi, info.arxiv, info.has_text
    );
    for s in info.outline.iter().take(12) {
        eprintln!("  {} (L{} p{} y{})", s.title, s.level, s.page, s.y);
    }
    let t = Instant::now();
    let layer = e.text_layer(&pdf, 1).unwrap();
    eprintln!(
        "text layer p2 (cached text): {:?}, {} lines, {} B json",
        t.elapsed(),
        layer.lines.len(),
        serde_json::to_string(&layer).unwrap().len()
    );
    for l in layer.lines.iter().take(6) {
        eprintln!("  {}", l.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "));
    }
    let t = Instant::now();
    let full = e.full_text(&pdf).unwrap();
    eprintln!("full text: {:?}, {} chars", t.elapsed(), full.iter().map(|s| s.len()).sum::<usize>());
    let t = Instant::now();
    let hits = e.find(&pdf, "retrieval").unwrap();
    eprintln!("find 'retrieval': {} hits in {:?}", hits.len(), t.elapsed());
    let t = Instant::now();
    let thumb = e.thumbnail(&pdf).unwrap();
    eprintln!("thumbnail: {:?} ({} B)", t.elapsed(), thumb.len());
    assert!(info.has_text && info.page_count > 3);
}
