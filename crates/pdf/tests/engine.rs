//! PDFium integration tests on the generated fixtures (`tests/fixtures/make.py`).
//! They need the PDFium dylib (`scripts/fetch-pdfium.sh` or `TW_PDFIUM_LIB`); without
//! it they print a note and pass, so `cargo test --workspace` works on fresh machines.

use std::path::{Path, PathBuf};

use pdf::{PdfEngine, Priority, Rect, TILE_SIZE};
use tw_core::ErrorKind;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn engine() -> Option<&'static PdfEngine> {
    let e = PdfEngine::global();
    if e.library_path().is_none() {
        eprintln!("PDFium not found: skipping (run scripts/fetch-pdfium.sh)");
        return None;
    }
    Some(e)
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    let r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("valid PNG");
    let i = r.info();
    (i.width, i.height)
}

#[test]
fn info_extracts_metadata_and_ids() {
    let Some(e) = engine() else { return };
    let info = e.info(&fixture("text.pdf")).unwrap();
    assert_eq!(info.page_count, 2);
    assert_eq!(info.pages.len(), 2);
    assert_eq!((info.pages[0].w, info.pages[0].h), (612.0, 792.0));
    assert_eq!(info.meta_title, None, "\"Microsoft Word - draft.docx\" is not a title");
    assert_eq!(info.meta_author.as_deref(), Some("Dario Abernathy, Sven Ferraro"), "from XMP");
    assert_eq!(info.doi.as_deref(), Some("10.5555/2020.test-1"));
    assert_eq!(info.arxiv.as_deref(), Some("9912.10000"), "rotated margin stamp");
    assert_eq!(info.title_candidate.as_deref(), Some("Selecting Evidence before Writing Grounded Answers"));
    assert!(info.has_text);
    assert!(info.first_pages_text.contains("We combine retrieval with generation"), "{}", info.first_pages_text);
    let outline: Vec<(&str, u32, u32)> = info.outline.iter().map(|s| (s.title.as_str(), s.level, s.page)).collect();
    assert_eq!(outline, [("§1 Introduction", 1, 0), ("§2 Methods", 1, 1)]);
    // Top-left origin: "1 Introduction" sits at PDF y = 600 → about 792 - 600 - ascent.
    let y = info.outline[0].y;
    assert!((175.0..195.0).contains(&y), "{y}");
}

#[test]
fn text_layer_words_lines_in_display_space() {
    let Some(e) = engine() else { return };
    let layer = e.text_layer(&fixture("text.pdf"), 0).unwrap();
    assert_eq!((layer.page, layer.w, layer.h), (0, 612.0, 792.0));
    let lines: Vec<String> =
        layer.lines.iter().map(|l| l.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect();
    assert_eq!(lines[0], "Selecting Evidence before");
    assert_eq!(lines[1], "Writing Grounded Answers");
    assert!(lines.iter().all(|l| !l.contains("arXiv")), "rotated stamp is not in the layer: {lines:?}");
    let first = &layer.lines[0];
    assert!(first.y0 < first.y1 && first.y1 < layer.lines[1].y0 + 1.0);
    assert!((72.0..73.0).contains(&first.words[0].x0), "{}", first.words[0].x0);
    // Baseline at PDF y = 700 with 20 pt type → display top ≈ 792 - 700 - 20.
    assert!((65.0..80.0).contains(&first.y0), "{}", first.y0);
    for l in &layer.lines {
        for w in &l.words {
            assert!(w.x0 >= 0.0 && w.x1 <= layer.w && w.x0 <= w.x1);
        }
    }
    // JSON shape `{ w, h, lines: [{ y0, y1, words: [{x0, x1, text}] }] }`.
    let json = serde_json::to_string(&layer).unwrap();
    assert!(json.starts_with(r#"{"page":0,"w":612.0,"h":792.0,"lines":[{"y0":"#), "{json}");
}

#[test]
fn full_text_and_find() {
    let Some(e) = engine() else { return };
    let pdf = fixture("text.pdf");
    let text = e.full_text(&pdf).unwrap();
    assert_eq!(text.len(), 2);
    assert!(text[0].contains("We combine retrieval with generation"), "{}", text[0]);
    assert!(text[1].starts_with("2 Methods"));
    let hits = e.find(&pdf, "RETRIEVAL").unwrap();
    let pages: Vec<u32> = hits.iter().map(|h| h.page).collect();
    // The hyphenated "retrie-/val" (2 rects) on page 1 and page 2's "retrieval-augmented".
    assert_eq!(pages, [0, 1], "{hits:?}");
    assert_eq!(hits[0].rects.len(), 2, "match across the hyphenated line break");
    for h in &hits {
        for r in &h.rects {
            assert!(r.x0 < r.x1 && r.y0 < r.y1 && r.x1 <= 612.0 && r.y1 <= 792.0);
        }
        assert!(!h.context.is_empty());
    }
    assert!(e.find(&pdf, "  ").unwrap().is_empty());
    assert!(e.find(&pdf, "no such phrase").unwrap().is_empty());
}

#[test]
fn renders_tiles_pages_thumbnails_regions() {
    let Some(e) = engine() else { return };
    let pdf = fixture("text.pdf");
    // 612×792 pt at scale 2 → 1224×1584 px → 3×4 tiles; edge tiles are smaller.
    let t = e.render_tile(&pdf, 0, 2.0, (0, 0), Priority::Visible).unwrap();
    assert_eq!(png_size(&t), (TILE_SIZE, TILE_SIZE));
    let t = e.render_tile(&pdf, 0, 2.0, (2, 3), Priority::Visible).unwrap();
    assert_eq!(png_size(&t), (1224 - 1024, 1584 - 1536));
    assert_eq!(e.render_tile(&pdf, 0, 2.0, (3, 0), Priority::Visible).unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(e.render_tile(&pdf, 7, 2.0, (0, 0), Priority::Visible).unwrap_err().kind, ErrorKind::NotFound);
    assert_eq!(e.render_tile(&pdf, 0, 0.0, (0, 0), Priority::Visible).unwrap_err().kind, ErrorKind::Invalid);
    let low = e.render_page(&pdf, 1, pdf::LOW_RES_SCALE, Priority::Visible).unwrap();
    assert_eq!(png_size(&low), (153, 198));
    let thumb = e.thumbnail(&pdf).unwrap();
    assert_eq!(png_size(&thumb), (240, 311));
    let region = e.render_region(&pdf, 0, Rect { x0: 72.0, y0: 70.0, x1: 372.0, y1: 120.0 }, 2.0).unwrap();
    assert_eq!(png_size(&region), (600, 100));
    // Tiles are not blank: the title's ink shows up in the top-left tile.
    let t = e.render_tile(&pdf, 0, 2.0, (0, 0), Priority::Visible).unwrap();
    let mut r = png::Decoder::new(std::io::Cursor::new(t)).read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size().unwrap()];
    r.next_frame(&mut buf).unwrap();
    assert!(buf.iter().any(|&b| b < 64), "dark pixels expected");
    assert!(buf.iter().filter(|&&b| b == 255).count() > buf.len() / 2, "white background expected");
}

#[test]
fn page_labels_are_cached_with_the_pdf_info() {
    let Some(e) = engine() else { return };
    let info = e.info(&fixture("labels.pdf")).unwrap();
    assert_eq!(info.page_count, 4);
    assert_eq!(
        info.page_labels.as_deref(),
        Some(&["i".to_string(), "ii".to_string(), "4455".to_string(), "4456".to_string()][..])
    );
    // No /PageLabels → PDFium's default 1, 2, 3… is not a printed page label.
    assert_eq!(e.info(&fixture("text.pdf")).unwrap().page_labels, None);
    assert_eq!(e.info(&fixture("scanned.pdf")).unwrap().page_labels, None);
}

#[test]
fn scanned_pdf_has_an_empty_text_layer() {
    let Some(e) = engine() else { return };
    let pdf = fixture("scanned.pdf");
    let info = e.info(&pdf).unwrap();
    assert!(!info.has_text);
    assert_eq!(info.title_candidate, None);
    assert!(info.outline.is_empty());
    assert_eq!(info.first_pages_text, "");
    let layer = e.text_layer(&pdf, 0).unwrap();
    assert!(layer.lines.is_empty());
    assert_eq!((layer.w, layer.h), (595.0, 842.0));
    assert_eq!(e.full_text(&pdf).unwrap(), [""]);
    assert!(e.find(&pdf, "anything").unwrap().is_empty());
    assert!(!e.render_page(&pdf, 0, 0.25, Priority::Visible).unwrap().is_empty());
}

#[test]
fn rotated_page_with_crop_box_and_outline() {
    let Some(e) = engine() else { return };
    let pdf = fixture("rotated.pdf");
    let info = e.info(&pdf).unwrap();
    // CropBox 512×692, displayed rotated → 692 wide, 512 high.
    assert_eq!((info.pages[0].w, info.pages[0].h), (692.0, 512.0));
    assert_eq!(info.outline.len(), 1);
    assert_eq!(info.outline[0].title, "§1 Overview");
    assert_eq!(info.outline[0].page, 0);
    let layer = e.text_layer(&pdf, 0).unwrap();
    let words: Vec<&str> = layer.lines.iter().flat_map(|l| l.words.iter().map(|w| w.text.as_str())).collect();
    assert_eq!(words, ["1", "Overview", "Rotated", "page", "text."]);
    for l in &layer.lines {
        assert!(l.y0 >= 0.0 && l.y1 <= 512.0, "{l:?}");
        for w in &l.words {
            assert!(w.x0 >= 0.0 && w.x1 <= 692.0, "{w:?}");
        }
    }
    assert!(layer.lines[0].y1 <= layer.lines[1].y0 + 0.5, "heading above body");
    let t = e.render_tile(&pdf, 0, 1.0, (1, 0), Priority::Visible).unwrap();
    assert_eq!(png_size(&t), (692 - 512, 512));
}

/// Three letter pages with a middle page whose MediaBox is too large to render.
/// The document opens and its text works; only that page's raster fails.
fn one_unrenderable_page() -> Vec<u8> {
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R] /Count 3 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ];
    for i in 0..3 {
        let page = 4 + 2 * i;
        let media = if i == 1 { "100000000 100000000" } else { "612 792" };
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {media}] /Contents {} 0 R \
             /Resources << /Font << /F1 3 0 R >> >> >>",
            page + 1
        ));
        let ops = format!("BT /F1 12 Tf 72 700 Td (Page {} text) Tj ET", i + 1);
        objects.push(format!("<< /Length {} >>\nstream\n{ops}\nendstream", ops.len()));
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(body.bytes());
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    out
}

#[test]
fn one_unrenderable_page_does_not_block_the_others() {
    let Some(e) = engine() else { return };
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("broken-page.pdf");
    std::fs::write(&pdf, one_unrenderable_page()).unwrap();
    let info = e.info(&pdf).unwrap();
    assert_eq!(info.page_count, 3);
    assert_eq!(info.pages.len(), 3);
    // The broken page fails fast and deterministically…
    assert_eq!(e.render_page(&pdf, 1, 0.25, Priority::Visible).unwrap_err().kind, ErrorKind::Invalid);
    // …while every other page still renders, before and after the failure (reopen = new calls).
    for _ in 0..2 {
        assert!(!e.render_page(&pdf, 0, 0.25, Priority::Visible).unwrap().is_empty());
        assert!(!e.render_page(&pdf, 2, 0.25, Priority::Visible).unwrap().is_empty());
        assert!(e.render_page(&pdf, 1, 0.25, Priority::Visible).is_err());
    }
    // Text extraction and the full-document text layer keep working for the broken page too.
    assert_eq!(e.text_layer(&pdf, 1).unwrap().lines.len(), 1);
    assert_eq!(e.full_text(&pdf).unwrap().len(), 3);
}

#[test]
fn broken_and_missing_files_are_errors_not_panics() {
    let Some(e) = engine() else { return };
    let corrupt = fixture("corrupt.pdf");
    assert_eq!(e.info(&corrupt).unwrap_err().kind, ErrorKind::Invalid);
    assert!(e.validate(&corrupt).is_err());
    assert!(e.render_tile(&corrupt, 0, 1.0, (0, 0), Priority::Visible).is_err());
    let missing = fixture("missing.pdf");
    assert_eq!(e.text_layer(&missing, 0).unwrap_err().kind, ErrorKind::NotFound);
    let dir = tempfile::tempdir().unwrap();
    let not_pdf = dir.path().join("notes.pdf");
    std::fs::write(&not_pdf, "just text, renamed to .pdf").unwrap();
    assert_eq!(e.validate(&not_pdf).unwrap_err().message, "This file is not a PDF");
    assert_eq!(e.validate(&fixture("text.pdf")).unwrap(), 2);
    // The engine still works afterwards.
    assert_eq!(e.validate(&fixture("scanned.pdf")).unwrap(), 1);
}

#[test]
fn many_callers_share_the_owner_thread() {
    let Some(e) = engine() else { return };
    // A private copy: `cancel` must not touch other tests' jobs.
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("copy.pdf");
    std::fs::copy(fixture("text.pdf"), &pdf).unwrap();
    let handles: Vec<_> = (0..16)
        .map(|i| {
            let pdf = pdf.clone();
            std::thread::spawn(move || {
                let e = PdfEngine::global();
                let p = if i % 2 == 0 { Priority::Visible } else { Priority::Background };
                e.render_tile(&pdf, i % 2, 1.0 + (i as f32) / 10.0, (0, 0), p).map(|b| b.len())
            })
        })
        .collect();
    for h in handles {
        assert!(h.join().unwrap().unwrap() > 0);
    }
    assert_eq!(e.cancel(&pdf), 0, "nothing left queued");
}

#[test]
fn extract_pages_keeps_the_selected_page() {
    let Some(e) = engine() else { return };
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("one.pdf");
    e.extract_pages(&fixture("text.pdf"), &out, &[1]).unwrap();
    let info = e.info(&out).unwrap();
    assert_eq!(info.page_count, 1);
    let text = e.full_text(&out).unwrap().join("\n");
    assert!(text.contains("Methods"), "{text}");
}

#[test]
fn italic_words_keep_the_space_before_them() {
    let Some(e) = engine() else { return };
    let text = e.full_text(&fixture("italic.pdf")).unwrap();
    assert_eq!(text.len(), 1);
    assert!(
        text[0].contains("Roman words before Journal of Work History and after."),
        "italic f overhang lost the space: {:?}",
        text[0]
    );
    let styled = e.styled_lines(&fixture("italic.pdf"), 0).unwrap();
    let italic: Vec<String> = styled
        .iter()
        .flat_map(|line| line.iter().filter(|r| r.italic).map(|r| r.text.trim().to_string()))
        .filter(|t| !t.is_empty())
        .collect();
    assert_eq!(italic, ["Journal of Work History"]);
}
