//! Reader service on the demo world with a fixture PDF stored like the library does:
//! open, text layer, find, section labels, `twpdf://` tiles through both caches and
//! `twthumb://paper` thumbnails. Skipped (passes) when PDFium is not available.

use std::path::{Path, PathBuf};

use tw_core::{ErrorKind, Paths, ProjectId};

use super::*;
use crate::cli::Cli;

struct World {
    _tmp: tempfile::TempDir,
    state: AppState,
    id: ProjectId,
    sha: String,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/tests/fixtures").join(name)
}

fn world() -> Option<World> {
    world_with(std::fs::read(fixture("text.pdf")).unwrap(), 2)
}

fn world_with(bytes: Vec<u8>, pages: u32) -> Option<World> {
    if PdfEngine::global().library_path().is_none() {
        eprintln!("PDFium not found: skipping (run scripts/fetch-pdfium.sh)");
        return None;
    }
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    let (_, sha) = pdf::hash_bytes(&bytes);
    std::fs::create_dir_all(root.join("library/pdf")).unwrap();
    std::fs::create_dir_all(root.join("library/papers")).unwrap();
    std::fs::write(root.join(library::model::pdf_rel_path(&sha)), &bytes).unwrap();
    std::fs::write(
        root.join(PaperFile::rel_path("zzfixture2020rag")),
        format!(
            "schema = 1\ncitekey = \"zzfixture2020rag\"\ntitle = \"Fixture\"\nadded = 2026-11-01T00:00:00Z\n\n\
             [[attachments]]\nsha = \"{sha}\"\npages = {pages}\nprimary = true\n\n[reading]\nstate = \"in_progress\"\npage = 7\n"
        ),
    )
    .unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    Some(World { _tmp: tmp, state, id, sha })
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap()
}

#[test]
fn open_text_layer_find_sections() {
    let Some(w) = world() else { return };
    rt().block_on(async {
        let doc = open(&w.state, w.id, "zzfixture2020rag".into(), None).await.unwrap();
        assert_eq!(doc.sha, w.sha);
        assert_eq!(doc.page_count, 2);
        assert_eq!(doc.last_page, 1, "page 7 clamped to the last page");
        assert!(doc.has_text);
        assert_eq!(
            doc.sections.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
            ["§1 Introduction", "§2 Methods"]
        );

        let layer = text_layer(&w.state, w.id, w.sha.clone(), 0).await.unwrap();
        assert!(!layer.lines.is_empty());
        let hits = find(&w.state, w.id, w.sha.clone(), "dense retriever".into()).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].page, 1);
        assert_eq!(
            section_at(&w.state, w.id, w.sha.clone(), 0, 400.0).await.unwrap().as_deref(),
            Some("§1 Introduction")
        );
        assert_eq!(section_at(&w.state, w.id, w.sha.clone(), 1, 300.0).await.unwrap().as_deref(), Some("§2 Methods"));
        assert_eq!(section_at(&w.state, w.id, w.sha.clone(), 0, 10.0).await.unwrap(), None);

        let e = open(&w.state, w.id, "no-such-key".into(), None).await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotFound);
        let e = open(&w.state, w.id, "../../etc".into(), None).await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::Invalid);
        let e = text_layer(&w.state, w.id, "../../../etc/pa".into(), 0).await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::Invalid);
        let e = text_layer(&w.state, w.id, "0123456789abcdef".into(), 0).await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotFound);
    });
}

#[test]
fn tiles_are_served_and_cached() {
    let Some(w) = world() else { return };
    let tile = format!("twpdf://{}/{}/0/2.00/1_1.png", w.id, w.sha);
    let first = serve_pdf_uri(&w.state, &tile).expect("tile");
    assert_eq!(&first[1..4], b"PNG");
    // Memory hit.
    assert_eq!(serve_pdf_uri(&w.state, &tile).unwrap(), first);
    // Disk hit after the memory cache is gone.
    lock(&w.state.reader.tiles).clear();
    let key = TileKey { sha: w.sha.clone(), page: 0, scale: 200, tile: Some((1, 1)) };
    assert_eq!(disk(&w.state).get(&key).unwrap(), first);
    assert_eq!(serve_pdf_uri(&w.state, &tile).unwrap(), first);
    let low = serve_pdf_uri(&w.state, &format!("http://twpdf.localhost/{}/{}/1/low.png", w.id, w.sha)).unwrap();
    assert_eq!(&low[1..4], b"PNG");
    assert!(cache_size(&w.state) >= (first.len() + low.len()) as u64);
    // Out of range / bad URLs are 404s, not panics.
    assert!(serve_pdf_uri(&w.state, &format!("twpdf://{}/{}/9/low.png", w.id, w.sha)).is_none());
    assert!(serve_pdf_uri(&w.state, &format!("twpdf://{}/{}/0/2.00/9_9.png", w.id, w.sha)).is_none());
    assert!(serve_pdf_uri(&w.state, "twpdf://garbage").is_none());
    clear_cache(&w.state).unwrap();
    assert_eq!(cache_size(&w.state), 0);
}

/// Three pages with an unrenderable middle page (MediaBox too large): the PDF opens,
/// its text works, only that page's raster fails.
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
fn failing_page_never_blocks_others_or_persists_across_reopen() {
    let Some(w) = world_with(one_unrenderable_page(), 3) else { return };
    rt().block_on(async {
        let doc = open(&w.state, w.id, "zzfixture2020rag".into(), None).await.unwrap();
        assert_eq!(doc.page_count, 3, "one bad page does not make the paper unopenable");
        assert_eq!(text_layer(&w.state, w.id, w.sha.clone(), 1).await.unwrap().lines.len(), 1, "text still works");
    });
    let url = |page: u32| format!("twpdf://{}/{}/{page}/low.png", w.id, w.sha);
    let first = serve_pdf_uri(&w.state, &url(0)).expect("page 1 renders");
    assert!(serve_pdf_uri(&w.state, &url(2)).is_some(), "page 3 renders");
    // The broken page is a 404, not a panic or a wedged queue; nothing is cached for it.
    assert!(serve_pdf_uri(&w.state, &url(1)).is_none());
    let bad = TileKey { sha: w.sha.clone(), page: 1, scale: 25, tile: None };
    assert!(disk(&w.state).get(&bad).is_none(), "failed render is not cached");
    // Reopening (fresh memory cache) serves the good page from disk and the bad page still fails alone.
    lock(&w.state.reader.tiles).clear();
    assert_eq!(serve_pdf_uri(&w.state, &url(0)).unwrap(), first);
    assert!(serve_pdf_uri(&w.state, &url(1)).is_none());
    assert!(serve_pdf_uri(&w.state, &url(2)).is_some());
}

#[test]
fn paper_thumbnails_render_once() {
    let Some(w) = world() else { return };
    let uri = format!("twthumb://paper/{}/{}", w.id, w.sha);
    let path = crate::schemes::resolve_thumb(&w.state, &uri).expect("thumbnail");
    assert_eq!(path, thumbnail_path(&w.state, &w.sha));
    let png = std::fs::read(&path).unwrap();
    let r = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    assert_eq!(r.info().width, pdf::THUMB_WIDTH);
    // Cached: served without the project PDF.
    let root = w.state.store.get_project(w.id).unwrap().unwrap().path;
    std::fs::remove_file(root.join(library::model::pdf_rel_path(&w.sha))).unwrap();
    assert!(crate::schemes::resolve_thumb(&w.state, &uri).is_some());
    assert!(crate::schemes::resolve_thumb(&w.state, &format!("twthumb://paper/{}/zzzz", w.id)).is_none());
}

#[test]
fn paper_thumbnail_cache_keeps_the_500_most_recent() {
    let dir = tempfile::tempdir().unwrap();
    let t0 = std::time::SystemTime::UNIX_EPOCH;
    for i in 0..503u64 {
        let p = dir.path().join(format!("{i:016x}.png"));
        std::fs::write(&p, b"png").unwrap();
        let f = std::fs::File::options().append(true).open(&p).unwrap();
        f.set_modified(t0 + std::time::Duration::from_secs(i)).unwrap();
    }
    prune_thumbnails(dir.path(), THUMBNAIL_CAP);
    let left: Vec<String> =
        std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into()).collect();
    assert_eq!(left.len(), THUMBNAIL_CAP);
    assert!(!left.contains(&"0000000000000000.png".to_string()), "oldest dropped");
    assert!(left.contains(&"00000000000001f6.png".to_string()), "newest kept");
    // At or below the cap nothing is removed.
    prune_thumbnails(dir.path(), THUMBNAIL_CAP);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), THUMBNAIL_CAP);
}
