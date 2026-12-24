//! Template markers (Issue 2b §B7–§B9): `<tw-field:KEY>` / metadata field
//! pairs, `<tw-part:KEY>`, `<tw-back-matter-start>`.

use std::path::PathBuf;

use engine_protocol::{CursorBox, DocumentInfo, JumpTarget, MarkerBox, MarkerKind, OpenProject, Request, Response};
use typst_engine::{Engine, no_events};

fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn open() -> (tempfile::TempDir, Engine) {
    let dir = tempfile::tempdir().unwrap();
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/markers");
    for entry in std::fs::read_dir(&from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.path().join(entry.file_name())).unwrap();
    }
    let mut engine = Engine::new(no_events());
    let open = OpenProject {
        root: dir.path().to_path_buf(),
        main: "main.typ".into(),
        system_fonts: true,
        ..Default::default()
    };
    assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
    match engine.handle(Request::Compile { rev: 1 }).0 {
        Response::Compiled(c) => assert!(c.ok, "{:?}", c.diagnostics),
        other => panic!("{other:?}"),
    }
    (dir, engine)
}

fn info(engine: &mut Engine) -> DocumentInfo {
    match engine.handle(Request::DocumentInfo).0 {
        Response::DocumentInfo(i) => i,
        other => panic!("{other:?}"),
    }
}

fn fields<'a>(info: &'a DocumentInfo, key: &str) -> Vec<&'a MarkerBox> {
    info.markers.iter().filter(|m| m.kind == MarkerKind::Field && m.key == key).collect()
}

fn cursor(engine: &mut Engine, offset: usize) -> Vec<CursorBox> {
    match engine.handle(Request::JumpFromCursor { path: "main.typ".into(), offset: offset as u32 }).0 {
        Response::CursorBoxes(b) => b,
        other => panic!("{other:?}"),
    }
}

fn click_center(engine: &mut Engine, m: &MarkerBox) -> Option<JumpTarget> {
    let click =
        Request::JumpFromClick { page: m.page, x_pt: m.x_pt + m.width_pt / 2.0, y_pt: m.y_pt + m.height_pt / 2.0 };
    match engine.handle(click).0 {
        Response::Jump(j) => j,
        other => panic!("{other:?}"),
    }
}

#[test]
fn identical_field_values_get_their_own_boxes() {
    big_stack(|| {
        let (dir, mut engine) = open();
        let main = std::fs::read_to_string(dir.path().join("main.typ")).unwrap();
        let info = info(&mut engine);

        // Supervisor: title page + declaration; First assessor: title page only.
        let sup = fields(&info, "supervisor");
        let first = fields(&info, "first-assessor");
        assert_eq!(sup.iter().map(|m| m.page).collect::<Vec<_>>(), vec![0, 3], "{:#?}", info.markers);
        assert_eq!(first.len(), 1, "{:#?}", info.markers);
        let (s, f) = (sup[0], first[0]);
        assert_eq!(f.page, 0);
        // Same text, one line apart, about the same width.
        assert!(f.y_pt >= s.y_pt + s.height_pt - 1.0, "first assessor below supervisor: {s:?} {f:?}");
        assert!((s.width_pt - f.width_pt).abs() < 0.01 && s.width_pt > 50.0, "{s:?} {f:?}");
        assert!(s.height_pt > 5.0 && s.height_pt < 20.0, "{s:?}");

        // Metadata pair convention + labelled title.
        let second = fields(&info, "second-assessor");
        assert_eq!(second.len(), 1, "{:#?}", info.markers);
        assert!(second[0].y_pt > f.y_pt && second[0].width_pt > 40.0, "{:?}", second[0]);
        let title = fields(&info, "title");
        assert_eq!(title.len(), 1);
        assert!(title[0].height_pt > 1.5 * s.height_pt && title[0].y_pt < s.y_pt, "{:?}", title[0]);

        // Cursor in each literal → that field's boxes (not the first text match).
        let sup_at = main.find("\"Prof").unwrap();
        let first_at = main[sup_at + 1..].find("\"Prof").unwrap() + sup_at + 1;
        let boxes = cursor(&mut engine, sup_at + 4);
        assert_eq!(boxes.len(), 2, "{boxes:?}");
        assert_eq!((boxes[0].page, boxes[0].top_pt), (0, s.y_pt));
        assert_eq!(boxes[1].page, 3);
        let boxes = cursor(&mut engine, first_at + 4);
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        assert_eq!((boxes[0].page, boxes[0].x_pt, boxes[0].top_pt), (0, f.x_pt, f.y_pt));
        // Also on the key of the pair.
        let key_at = main.find("first-assessor:").unwrap();
        assert_eq!(cursor(&mut engine, key_at + 2), boxes);

        // Click on each box → that field's literal (inside the quotes).
        let target = |offset: usize| Some(JumpTarget::Source(source("main.typ", offset)));
        assert_eq!(click_center(&mut engine, s), target(sup_at + 1));
        assert_eq!(click_center(&mut engine, f), target(first_at + 1));
        assert_eq!(click_center(&mut engine, sup[1]), target(sup_at + 1));
        let second_at = main.find("\"Dr. Max").unwrap();
        assert_eq!(click_center(&mut engine, second[0]), target(second_at + 1));
    });
}

fn source(path: &str, offset: usize) -> engine_protocol::SourcePos {
    engine_protocol::SourcePos { path: path.into(), package: None, offset: offset as u32 }
}

#[test]
fn parts_and_back_matter() {
    big_stack(|| {
        let (_dir, mut engine) = open();
        let info = info(&mut engine);
        let parts: Vec<_> = info
            .markers
            .iter()
            .filter(|m| m.kind == MarkerKind::Part)
            .map(|m| (m.key.as_str(), m.page, m.x_pt, m.y_pt, m.width_pt, m.height_pt))
            .collect();
        assert_eq!(parts, vec![("abstract", 1, 0.0, 0.0, 300.0, 400.0), ("declaration", 3, 0.0, 0.0, 300.0, 400.0)]);
        let labels: Vec<_> = info.labels.iter().map(|l| (l.name.as_str(), l.kind.as_str(), l.page)).collect();
        assert!(labels.contains(&("tw-part:abstract", "part", Some(1))), "{labels:?}");
        assert!(labels.contains(&("tw-part:declaration", "part", Some(3))), "{labels:?}");
        assert!(!labels.iter().any(|l| l.0.starts_with("tw-field:")), "{labels:?}");

        assert_eq!(info.page_count, 4);
        assert_eq!(info.front_matter_pages, 2);
        assert_eq!(info.back_matter_page, Some(3));
        // Only the main text: "Introduction One two three four five." (not
        // the abstract, title page or declaration, although tpl.typ is a
        // project file).
        assert_eq!(info.body_words, 6, "{info:?}");
    });
}
