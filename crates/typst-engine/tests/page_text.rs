//! `PageText` (Issue 2b §B1): text runs for the preview's selectable text layer.

use std::path::PathBuf;

use engine_protocol::{OpenProject, PageText, Request, Response, TextEdit};
use typst::layout::{Frame, FrameItem, Point, Transform};
use typst_engine::{Engine, no_events};

fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn open(name: &str) -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().unwrap();
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    for entry in std::fs::read_dir(&from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.path().join(entry.file_name())).unwrap();
    }
    let mut engine = Engine::new(no_events());
    let open = OpenProject {
        root: dir.path().to_path_buf(),
        main: "main.typ".into(),
        // Pin one known font: system fonts differ per OS and change line wrapping.
        system_fonts: false,
        font_dirs: vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/icons/src")],
        ..Default::default()
    };
    assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
    compile(&mut engine);
    (dir, engine)
}

fn compile(engine: &mut Engine) {
    match engine.handle(Request::Compile { rev: 1 }).0 {
        Response::Compiled(c) => assert!(c.ok, "{:?}", c.diagnostics),
        other => panic!("{other:?}"),
    }
}

fn page_text(engine: &mut Engine, page: u32) -> PageText {
    match engine.handle(Request::PageText { page }).0 {
        Response::PageText(t) => t,
        other => panic!("{other:?}"),
    }
}

/// Every glyph of the frame: (baseline y, pen x, char) in page coordinates.
fn glyphs(frame: &Frame, ts: Transform, out: &mut Vec<(f64, f64, char)>) {
    for (pos, item) in frame.items() {
        match item {
            FrameItem::Group(g) => {
                let ts = ts.pre_concat(Transform::translate(pos.x, pos.y)).pre_concat(g.transform);
                glyphs(&g.frame, ts, out);
            }
            FrameItem::Text(text) => {
                let mut x = pos.x;
                for g in &text.glyphs {
                    let c = text.text[g.range()].chars().next().unwrap_or(' ');
                    let p = Point::new(x, pos.y).transform(ts);
                    out.push((p.y.to_pt(), p.x.to_pt(), c));
                    x += g.x_advance.at(text.size);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn geometry_matches_frame_glyphs() {
    big_stack(|| {
        let (_dir, mut engine) = open("page-text");
        let text = page_text(&mut engine, 0);
        assert!(!text.runs.is_empty());

        // Every visible glyph of the frame is a char of a run, at the same
        // place (well within the 0.75 pt = 1 px budget).
        let mut frame_glyphs = Vec::new();
        glyphs(&engine.document().unwrap().pages()[0].frame, Transform::identity(), &mut frame_glyphs);
        for &(baseline, x, c) in frame_glyphs.iter().filter(|g| !g.2.is_whitespace()) {
            let found = text.runs.iter().any(|r| {
                (r.baseline_pt - baseline).abs() < 0.01
                    && r.text
                        .chars()
                        .zip(&r.char_x)
                        .any(|(rc, &cx)| rc == c && (r.x_pt + f64::from(cx) - x).abs() < 0.01)
            });
            assert!(found, "glyph {c:?} at ({x}, {baseline}) not in runs: {:#?}", text.runs);
        }

        for r in &text.runs {
            assert_eq!(r.char_x.len(), r.text.chars().count(), "{r:?}");
            assert!((r.size_pt - 10.0).abs() < 1e-6, "{r:?}");
            assert!(r.y_pt < r.baseline_pt && r.y_pt + r.height_pt > r.baseline_pt, "{r:?}");
            assert!(r.char_x.windows(2).all(|w| w[0] <= w[1]), "monotonic: {r:?}");
        }

        // The first line starts at the left margin, includes the spaces
        // between words and runs through the italic word (merged runs).
        let first = &text.runs[0];
        assert!((first.x_pt - 20.0).abs() < 1e-6, "{first:?}");
        assert!(first.text.starts_with("Hello world. The quick brown fox"), "{first:?}");
        let line0: String =
            text.runs.iter().filter(|r| r.line == 0).map(|r| r.text.as_str()).collect::<Vec<_>>().join("");
        assert!(line0.starts_with("Hello world. The quick brown fox"), "{line0:?}");
        let merged = text.runs.iter().find(|r| r.text.contains("lazy")).expect("italic word present");
        assert!(merged.text.contains("over the lazy"), "{merged:?}");
        assert_eq!(text.runs.iter().filter(|r| r.line == 0).count(), 1, "one merged run per line");
        // Justified: the first line ends at the right margin (a comma may hang into it).
        let end = first.x_pt + first.width_pt;
        assert!(end > 279.5 && end < 284.0, "{first:?}");

        // Source of the first run: main.typ, at "Hello".
        let src = first.source.as_ref().expect("source");
        let main = std::fs::read_to_string(_dir.path().join("main.typ")).unwrap();
        assert_eq!(src.path, "main.typ");
        assert_eq!(src.offset as usize, main.find("Hello").unwrap());

        // Reading order: the whole left column before the right column, then
        // the table row by row; line indices never decrease.
        let all: String = text.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ");
        let at = |s: &str| all.find(s).unwrap_or_else(|| panic!("{s:?} not in {all:?}"));
        assert!(at("Hello") < at("Left column"));
        assert!(at("theta") < at("Right column"), "{all}");
        assert!(at("eight") < at("Cell A1"));
        assert!(at("Cell A1") < at("Cell B1") && at("Cell B1") < at("Cell A2") && at("Cell A2") < at("Cell B2"));
        assert!(text.runs.windows(2).all(|w| w[0].line <= w[1].line));
        // Table cells on one row share a line but are separate runs.
        let a1 = text.runs.iter().find(|r| r.text == "Cell A1").unwrap();
        let b1 = text.runs.iter().find(|r| r.text == "Cell B1").unwrap();
        assert_eq!(a1.line, b1.line);
        // Left and right column share baselines but not line indices.
        let left = text.runs.iter().find(|r| r.text.starts_with("Left")).unwrap();
        let right = text.runs.iter().find(|r| r.text.starts_with("Right")).unwrap();
        assert!((left.baseline_pt - right.baseline_pt).abs() < 0.01);
        assert_ne!(left.line, right.line);

        // Errors: a page that doesn't exist.
        assert!(matches!(engine.handle(Request::PageText { page: 9 }).0, Response::Error { .. }));
    });
}

#[test]
fn cached_by_page_hash_with_fresh_sources() {
    big_stack(|| {
        let (dir, mut engine) = open("page-text");
        let first = page_text(&mut engine, 0);
        assert_eq!(engine.page_text_cache_stats(), (0, 1));
        let again = page_text(&mut engine, 0);
        assert_eq!(again, first);
        assert_eq!(engine.page_text_cache_stats(), (1, 1));

        // An edit that doesn't change the page's look (a comment before the
        // text) keeps the hash → cache hit, but sources follow the new offsets.
        let main = std::fs::read_to_string(dir.path().join("main.typ")).unwrap();
        let at = main.find("Hello").unwrap() as u32;
        let edit = TextEdit { start: at, end: at, text: "// x\n".into() };
        assert_eq!(engine.handle(Request::Update { path: "main.typ".into(), edits: vec![edit] }).0, Response::Ok);
        compile(&mut engine);
        let shifted = page_text(&mut engine, 0);
        assert_eq!(engine.page_text_cache_stats(), (2, 1));
        assert_eq!(shifted.hash, first.hash);
        assert_eq!(shifted.runs[0].text, first.runs[0].text);
        let offset = |t: &PageText| t.runs[0].source.as_ref().unwrap().offset;
        assert_eq!(offset(&shifted), offset(&first) + 5);

        // A visible edit → new hash → miss.
        let edit = TextEdit { start: at + 5, end: at + 10, text: "Howdy".into() };
        engine.handle(Request::Update { path: "main.typ".into(), edits: vec![edit] });
        compile(&mut engine);
        let changed = page_text(&mut engine, 0);
        assert_ne!(changed.hash, first.hash);
        assert!(changed.runs[0].text.starts_with("Howdy world"), "{:?}", changed.runs[0]);
        assert_eq!(engine.page_text_cache_stats(), (2, 2));
    });
}
