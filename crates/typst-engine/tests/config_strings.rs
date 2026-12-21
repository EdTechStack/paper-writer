//! Title & Front Matter (04A): `config` string literals ⇄ page text. Strings
//! carry no spans, so the engine matches them by content (`compat::strings`).

use std::path::{Path, PathBuf};

use engine_protocol::{JumpTarget, OpenProject, Request, Response};
use typst_engine::{Engine, no_events};

fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
    }
}

#[test]
fn string_literal_cursor_boxes_and_click_back() {
    big_stack(|| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config-strings"), dir.path());
        let main = std::fs::read_to_string(dir.path().join("main.typ")).unwrap();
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

        // Cursor inside the title literal → the (wrapped, 22 pt) title on page 0.
        let title_at = main.find("\"Adaptive").unwrap();
        let boxes =
            match engine.handle(Request::JumpFromCursor { path: "main.typ".into(), offset: title_at as u32 + 3 }).0 {
                Response::CursorBoxes(b) => b,
                other => panic!("{other:?}"),
            };
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        let t = boxes[0];
        assert_eq!(t.page, 0);
        assert!(t.bottom_pt - t.top_pt > 40.0, "two lines of 22 pt: {t:?}");

        // The author literal → below the title.
        let author_at = main.find("\"Lena").unwrap();
        let author =
            match engine.handle(Request::JumpFromCursor { path: "main.typ".into(), offset: author_at as u32 + 1 }).0 {
                Response::CursorBoxes(b) => b,
                other => panic!("{other:?}"),
            };
        assert_eq!(author.len(), 1);
        assert!(author[0].top_pt > t.bottom_pt, "{author:?} vs {t:?}");

        // Click on the title's first line → inside the title literal (not tpl.typ).
        let click = Request::JumpFromClick { page: 0, x_pt: t.x_pt + 10.0, y_pt: t.top_pt + 12.0 };
        match engine.handle(click).0 {
            Response::Jump(Some(JumpTarget::Source(pos))) => {
                assert_eq!(pos.path, "main.typ");
                assert_eq!(pos.offset as usize, title_at + 1);
            }
            other => panic!("{other:?}"),
        }

        // Markup text keeps its span jump (the heading on page 1).
        let body_at = main.find("Body text").unwrap();
        let body =
            match engine.handle(Request::JumpFromCursor { path: "main.typ".into(), offset: body_at as u32 + 2 }).0 {
                Response::CursorBoxes(b) => b,
                other => panic!("{other:?}"),
            };
        assert_eq!(body.first().map(|b| b.page), Some(1), "{body:?}");
    });
}
