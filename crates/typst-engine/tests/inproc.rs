//! In-process tests of the request handling (no subprocess): incremental
//! edits, rendering + cache, jumps, IDE features, document info, export.

use std::path::{Path, PathBuf};

use engine_protocol::{
    CompileResult, ExportPdf, JumpTarget, OpenProject, PageRange, PdfStandard, RenderFormat, RenderedFormat, Request,
    Response, TextEdit, Tooltip,
};
use typst_engine::{Engine, no_events};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Typst recurses deeply: run engine work on a thread with a big stack.
fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

struct Fixture {
    dir: tempfile::TempDir,
    engine: Engine,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixtures().join(name), dir.path());
        let mut engine = Engine::new(no_events());
        let open = OpenProject {
            root: dir.path().to_path_buf(),
            main: "main.typ".into(),
            system_fonts: true,
            ..Default::default()
        };
        assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
        Self { dir, engine }
    }

    fn req(&mut self, r: Request) -> Response {
        self.engine.handle(r).0
    }

    fn compile(&mut self, rev: u64) -> CompileResult {
        match self.req(Request::Compile { rev }) {
            Response::Compiled(c) => c,
            other => panic!("expected Compiled, got {other:?}"),
        }
    }

    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(path)).unwrap()
    }
}

fn offset_of(text: &str, needle: &str) -> u32 {
    text.find(needle).unwrap_or_else(|| panic!("{needle:?} not in text")) as u32
}

#[test]
fn incremental_edits_match_full_compile() {
    big_stack(|| {
        let mut a = Fixture::new("thesis");
        let first = a.compile(1);
        assert!(first.ok, "{:?}", first.diagnostics);
        assert_eq!(first.rev, 1);

        // Open the chapter as an overlay, then type a few edits.
        let path = "chapters/one.typ";
        let original = a.text(path);
        assert_eq!(a.req(Request::SetFile { path: path.into(), content: Some(original.clone()) }), Response::Ok);
        let at = offset_of(&original, "combines");
        let edits = vec![
            TextEdit { start: at, end: at, text: "quickly ".into() },
            TextEdit { start: at + 8, end: at + 16, text: "merges".into() },
        ];
        assert_eq!(a.req(Request::Update { path: path.into(), edits }), Response::Ok);
        // Keystrokes (with compiles in between), then delete them again.
        let mut pos = offset_of(&original, "This first") + 8;
        for (i, ch) in "wörld ".chars().enumerate() {
            let edit = TextEdit { start: pos, end: pos, text: ch.to_string() };
            assert_eq!(a.req(Request::Update { path: path.into(), edits: vec![edit] }), Response::Ok);
            pos += ch.len_utf8() as u32;
            if i % 2 == 0 {
                assert!(a.compile(10 + i as u64).ok);
            }
        }
        let typed = "wörld ".len() as u32;
        let edit = TextEdit { start: pos - typed, end: pos, text: String::new() };
        assert_eq!(a.req(Request::Update { path: path.into(), edits: vec![edit] }), Response::Ok);
        let incremental = a.compile(2);
        assert!(incremental.ok);
        assert_eq!(incremental.rev, 2);

        // The same final text compiled from scratch in a fresh engine.
        let expected = original.replacen("combines", "quickly merges", 1);
        let mut b = Fixture::new("thesis");
        std::fs::write(b.dir.path().join(path), &expected).unwrap();
        let full = b.compile(1);
        assert!(full.ok);
        assert_eq!(incremental.pages, full.pages, "incremental and full compile hash pages identically");
        assert_ne!(incremental.pages, first.pages);

        // Unchanged pages keep their hash (only the first chapter's page changed).
        let changed: Vec<usize> =
            (0..first.pages.len()).filter(|&i| first.pages[i].hash != incremental.pages[i].hash).collect();
        assert!(!changed.is_empty() && changed.len() < first.pages.len(), "changed pages: {changed:?}");

        // Bad edits are rejected without touching the buffer.
        match a.req(Request::Update {
            path: path.into(),
            edits: vec![TextEdit { start: 0, end: 99_999, text: "".into() }],
        }) {
            Response::Error { .. } => {}
            other => panic!("{other:?}"),
        }
    });
}

#[test]
fn render_cache_and_failed_compile_keeps_last_document() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        let c = f.compile(1);
        assert!(c.ok);
        let svg = RenderFormat::Svg { fallback_scale: 2.0 };
        let rendered = match f.req(Request::RenderPages { pages: vec![0, 2], format: svg }) {
            Response::Rendered(r) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(rendered.len(), 2);
        assert_eq!(rendered[1].page, 2);
        assert_eq!(rendered[1].hash, c.pages[2].hash);
        assert_eq!(rendered[1].format, RenderedFormat::Svg);
        assert!(std::str::from_utf8(&rendered[1].bytes).unwrap().starts_with("<svg"));

        let png = match f.req(Request::RenderPages { pages: vec![1], format: RenderFormat::Png { scale: 1.0 } }) {
            Response::Rendered(r) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(png[0].format, RenderedFormat::Png);
        assert!(png[0].bytes.starts_with(b"\x89PNG"));

        // Viewport → eager rendering when idle.
        assert_eq!(f.req(Request::Viewport { pages: vec![3] }), Response::Ok);
        assert!(f.engine.has_idle_work());
        while f.engine.has_idle_work() {
            f.engine.idle_step();
        }

        // Error compile: pages of the last good build are kept.
        f.req(Request::SetFile { path: "chapters/two.typ".into(), content: Some("= Broken\n#nope\n".into()) });
        let bad = f.compile(2);
        assert!(!bad.ok);
        assert_eq!(bad.pages, c.pages);
        let d = &bad.diagnostics[0];
        assert_eq!(d.span.as_ref().unwrap().path, "chapters/two.typ");
        assert_eq!(d.span.as_ref().unwrap().line, 2);
        match f.req(Request::RenderPages { pages: vec![2], format: svg }) {
            Response::Rendered(r) => assert_eq!(r[0].hash, c.pages[2].hash),
            other => panic!("{other:?}"),
        }
        match f.req(Request::RenderPages { pages: vec![99], format: svg }) {
            Response::Error { .. } => {}
            other => panic!("{other:?}"),
        }
    });
}

#[test]
fn jumps_and_cursor_boxes() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        assert!(f.compile(1).ok);
        let one = f.text("chapters/one.typ");

        // Cursor in the first paragraph → one box on the chapter's page.
        let offset = offset_of(&one, "exactly");
        let boxes = match f.req(Request::JumpFromCursor { path: "chapters/one.typ".into(), offset }) {
            Response::CursorBoxes(b) => b,
            other => panic!("{other:?}"),
        };
        assert_eq!(boxes.len(), 1, "{boxes:?}");
        let b = boxes[0];
        assert_eq!(b.page, 2);
        assert!(b.top_pt < b.cursor_y_pt && b.cursor_y_pt <= b.bottom_pt + 1.0, "{b:?}");
        // Two lines of text → taller than one line.
        assert!(b.bottom_pt - b.top_pt > 20.0, "{b:?}");

        // Click on the cursor position → back into the same file near the offset.
        match f.req(Request::JumpFromClick { page: b.page, x_pt: b.cursor_x_pt + 1.0, y_pt: b.cursor_y_pt - 2.0 }) {
            Response::Jump(Some(JumpTarget::Source(pos))) => {
                assert_eq!(pos.path, "chapters/one.typ");
                assert!(pos.offset.abs_diff(offset) < 20, "{pos:?} vs {offset}");
            }
            other => panic!("{other:?}"),
        }

        // Second paragraph is a different box below the first one.
        let second = match f
            .req(Request::JumpFromCursor { path: "chapters/one.typ".into(), offset: offset_of(&one, "adaptive") })
        {
            Response::CursorBoxes(b) => b,
            other => panic!("{other:?}"),
        };
        assert_eq!(second.len(), 1);
        assert!(second[0].top_pt > b.bottom_pt, "{second:?} vs {b:?}");

        // Click on empty margin → nothing.
        match f.req(Request::JumpFromClick { page: 0, x_pt: 1.0, y_pt: 1.0 }) {
            Response::Jump(None) => {}
            other => panic!("{other:?}"),
        }
    });
}

#[test]
fn a_heading_marks_itself_not_its_outline_entry() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        assert!(f.compile(1).ok);
        let one = f.text("chapters/one.typ");
        // The outline (page 2) repeats "Introduction"; the heading itself is on page 3.
        let boxes = match f.req(Request::JumpFromCursor {
            path: "chapters/one.typ".into(),
            offset: offset_of(&one, "Introduction") + 3,
        }) {
            Response::CursorBoxes(b) => b,
            other => panic!("{other:?}"),
        };
        assert_eq!(boxes.iter().map(|b| b.page).collect::<Vec<_>>(), vec![2], "{boxes:?}");
        // One line: the heading only, not the paragraph after it.
        assert!(boxes[0].bottom_pt - boxes[0].top_pt < 20.0, "{boxes:?}");
    });
}

#[test]
fn every_block_bar_starts_at_the_text_edge() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        assert!(f.compile(1).ok);
        let one = f.text("chapters/one.typ");
        let mut boxes = |needle: &str| match f
            .req(Request::JumpFromCursor { path: "chapters/one.typ".into(), offset: offset_of(&one, needle) + 2 })
        {
            Response::CursorBoxes(b) => b,
            other => panic!("{other:?}"),
        };
        let paragraph = boxes("The second");
        // A numbered heading's bar starts at its number, like a paragraph's at its first word.
        for heading in ["Introduction", "Motivation"] {
            let b = boxes(heading);
            assert!((b[0].x_pt - paragraph[0].x_pt).abs() < 0.5, "{heading}: {b:?} vs {paragraph:?}");
        }
        // Inside inline markup (`#emph[…]`) the block is still the whole paragraph.
        let extent = |b: Vec<engine_protocol::CursorBox>| {
            b.iter().map(|b| (b.page, b.x_pt, b.top_pt, b.bottom_pt)).collect::<Vec<_>>()
        };
        assert_eq!(extent(boxes("adaptive")), extent(paragraph));
        assert_eq!(extent(boxes("really")), extent(boxes("care")));
    });
}

#[test]
fn a_template_numbered_heading_bar_starts_at_the_text_edge() {
    big_stack(|| {
        let mut f = Fixture::new("styled-heading");
        assert!(f.compile(1).ok);
        let main = f.text("main.typ");
        let mut x = |needle: &str| match f
            .req(Request::JumpFromCursor { path: "main.typ".into(), offset: offset_of(&main, needle) + 2 })
        {
            Response::CursorBoxes(b) => b[0].x_pt,
            other => panic!("{other:?}"),
        };
        let paragraph = x("Large language");
        for heading in ["Retrieval Strategies", "Token-level"] {
            assert!((x(heading) - paragraph).abs() < 0.5, "{heading}: {} vs {paragraph}", x(heading));
        }
    });
}

#[test]
fn completions_tooltips_definitions() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        assert!(f.compile(1).ok);
        let path = "chapters/one.typ";
        let mut text = f.text(path);
        text.push_str("\n#sh");
        let end = text.len() as u32;
        f.req(Request::SetFile { path: path.into(), content: Some(text.clone()) });

        let completions = match f.req(Request::Autocomplete { path: path.into(), offset: end, explicit: true }) {
            Response::Completions(Some(c)) => c,
            other => panic!("{other:?}"),
        };
        assert_eq!(completions.from, end - 2);
        assert!(
            completions.items.iter().any(|i| i.label == "shout"),
            "{:?}",
            completions.items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );

        // Labels after `@`.
        let mut with_ref = text.clone();
        with_ref.push_str("\n@");
        let end = with_ref.len() as u32;
        f.req(Request::SetFile { path: path.into(), content: Some(with_ref.clone()) });
        let labels = match f.req(Request::Autocomplete { path: path.into(), offset: end, explicit: true }) {
            Response::Completions(Some(c)) => c,
            other => panic!("{other:?}"),
        };
        assert!(labels.items.iter().any(|i| i.label == "fig:arch"), "{:?}", labels.items);

        // Tooltip on a std function.
        let at = offset_of(&with_ref, "upper(") + 2;
        match f.req(Request::Tooltip { path: path.into(), offset: at }) {
            Response::Tooltip(Some(Tooltip::Text(t))) => assert!(t.to_lowercase().contains("upper"), "{t}"),
            other => panic!("{other:?}"),
        }

        // Go to definition of `shout` (use site → `#let`).
        let use_site = offset_of(&with_ref, "#shout[") + 3;
        match f.req(Request::Definition { path: path.into(), offset: use_site }) {
            Response::Definition(Some(pos)) => {
                assert_eq!(pos.path, path);
                assert_eq!(pos.offset, offset_of(&with_ref, "shout(x)"));
            }
            other => panic!("{other:?}"),
        }
    });
}

#[test]
fn document_info() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        assert!(f.compile(1).ok);
        let info = match f.req(Request::DocumentInfo) {
            Response::DocumentInfo(i) => i,
            other => panic!("{other:?}"),
        };
        assert_eq!(info.page_count, 4, "{info:?}");
        assert_eq!(info.front_matter_pages, 2);
        let h: Vec<_> = info.headings.iter().map(|h| (h.level, h.text.as_str(), h.number.as_deref(), h.page)).collect();
        assert!(h.contains(&(1, "Introduction", Some("1"), 2)), "{h:?}");
        assert!(h.contains(&(2, "Motivation", Some("1.1"), 2)), "{h:?}");
        assert!(h.contains(&(1, "Method", Some("2"), 3)), "{h:?}");
        let intro = info.headings.iter().find(|h| h.text == "Introduction").unwrap();
        let span = intro.span.as_ref().unwrap();
        assert_eq!((span.path.as_str(), span.offset), ("chapters/one.typ", 0));

        assert_eq!(info.cited_keys, vec!["abernathy2020selecting".to_string(), "corrigan2024segmentlevel".to_string()]);
        let names: Vec<_> = info.labels.iter().map(|l| (l.name.as_str(), l.kind.as_str())).collect();
        assert!(names.contains(&("fig:arch", "figure")), "{names:?}");
        assert!(names.contains(&("ch:intro", "heading")), "{names:?}");

        assert_eq!(info.figures.len(), 2);
        assert_eq!(info.figures[0].caption, "The architecture");
        assert_eq!(info.figures[0].kind, "image");
        assert_eq!(info.figures[0].number.as_deref(), Some("1"));
        assert_eq!(info.figures[1].kind, "table");
        assert_eq!(info.figures[1].label.as_deref(), Some("tab:res"));

        // Body words: prose of both chapters (not the title page / outline,
        // not math, not cite keys or labels, not the bibliography).
        let one = "Introduction Retrieval augmented generation combines a retriever with a generator \
                   This first paragraph has exactly enough words to matter \
                   The second paragraph talks about adaptive retrieval as in \
                   Motivation We really care See";
        let caption = "The architecture";
        let two = "Method Some words about the method with math that is not counted A table a b";
        let expected = [one, caption, two].iter().map(|s| s.split_whitespace().count()).sum::<usize>();
        assert_eq!(info.body_words as usize, expected, "{info:?}");
    });
}

#[test]
fn export_pdf_with_inputs_ranges_and_pdfa() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        f.req(Request::SetFile {
            path: "main.typ".into(),
            content: Some(f.text("main.typ").replace(
                "#set page(paper: \"a5\", numbering: \"i\")",
                "#set page(paper: \"a5\", numbering: \"i\")\n#if sys.inputs.at(\"tw-mode\", default: \"\") == \"review\" [Review copy #pagebreak()]",
            )),
        });
        let editor = f.compile(1);
        assert!(editor.ok, "{:?}", editor.diagnostics);
        let out = f.dir.path().join("exports/review.pdf");
        let export = |inputs, pages, standard| {
            Request::ExportPdf(ExportPdf {
                out: out.clone(),
                standard,
                pages,
                inputs,
                ident: Some("01PROJECTID".into()),
            })
        };
        let review = std::collections::BTreeMap::from([("tw-mode".to_string(), "review".to_string())]);
        match f.req(export(Some(review), None, None)) {
            Response::Exported { pages, bytes, .. } => {
                assert_eq!(pages, editor.page_count + 1, "review input adds a page");
                assert_eq!(std::fs::read(&out).unwrap().len() as u64, bytes);
            }
            other => panic!("{other:?}"),
        }
        // Editor inputs restored: the next compile is unchanged.
        assert_eq!(f.compile(2).pages, editor.pages);

        let ranges = vec![PageRange { start: 1, end: Some(2) }];
        match f.req(export(None, Some(ranges), Some(PdfStandard::A2b))) {
            Response::Exported { pages, .. } => assert_eq!(pages, 2),
            other => panic!("{other:?}"),
        }
        let pdf = std::fs::read(&out).unwrap();
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.contains("pdfaid:part") || s.contains("pdfaid"), "PDF/A metadata present");
        // Stable ident → same document id across exports: the first string of the last
        // `/ID [(…)(…)]`; the second names this very export and changes with its time.
        // Read the bytes: a lossy string slice could land inside a multi-byte
        // replacement char or inside a compressed stream.
        let doc_id = |pdf: &[u8]| -> Vec<u8> {
            let at = pdf.windows(3).rposition(|w| w == b"/ID").expect("PDF trailer /ID");
            let rest = &pdf[at..];
            let open = rest.iter().position(|&b| b == b'[').expect("document id array");
            let end = rest[open..].iter().position(|&b| b == b')').expect("document id array end");
            rest[open..open + end].to_vec()
        };
        let first_id = doc_id(&pdf);
        match f.req(export(None, Some(vec![PageRange { start: 1, end: Some(2) }]), Some(PdfStandard::A2b))) {
            Response::Exported { .. } => {}
            other => panic!("{other:?}"),
        }
        let again = std::fs::read(&out).unwrap();
        assert_eq!(first_id, doc_id(&again));
    });
}

#[test]
fn fonts_and_errors_without_project() {
    big_stack(|| {
        let mut engine = Engine::new(no_events());
        assert!(matches!(engine.handle(Request::Compile { rev: 1 }).0, Response::Error { .. }));
        assert!(matches!(engine.handle(Request::ListFonts).0, Response::Error { .. }));
        let mut f = Fixture::new("thesis");
        let fonts = match f.req(Request::ListFonts) {
            Response::Fonts(f) => f,
            other => panic!("{other:?}"),
        };
        assert!(!fonts.is_empty());
    });
}

#[test]
fn format_references_plain_text() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        let req = |style: &str| {
            Request::FormatReferences(engine_protocol::FormatReferences {
                bib_paths: vec!["refs.bib".into()],
                keys: vec!["corrigan2024segmentlevel".into(), "abernathy2020selecting".into(), "missing".into()],
                style: style.into(),
                locale: "en".into(),
            })
        };
        let refs = match f.req(req("ieee")) {
            Response::References(r) => r,
            other => panic!("{other:?}"),
        };
        assert_eq!(refs.len(), 2, "{refs:?}");
        assert_eq!(refs[0].key, "corrigan2024segmentlevel");
        assert!(refs[0].text.starts_with("[1] M. Corrigan"), "{refs:?}");
        assert!(refs[1].text.contains("Selecting Evidence"), "{refs:?}");
        let apa = match f.req(req("apa")) {
            Response::References(r) => r,
            other => panic!("{other:?}"),
        };
        assert!(apa[0].text.starts_with("Corrigan, M."), "{apa:?}");
        assert!(matches!(f.req(req("no-such-style")), Response::Error { .. }));
    });
}

#[test]
fn format_references_reads_a_project_csl_file() {
    big_stack(|| {
        let mut f = Fixture::new("thesis");
        std::fs::create_dir_all(f.dir.path().join("styles")).unwrap();
        std::fs::write(f.dir.path().join("styles/mla.csl"), include_str!("../../templates/resources/mla.csl")).unwrap();
        let req = Request::FormatReferences(engine_protocol::FormatReferences {
            bib_paths: vec!["refs.bib".into()],
            keys: vec!["abernathy2020selecting".into()],
            style: "styles/mla.csl".into(),
            locale: "en".into(),
        });
        let Response::References(refs) = f.req(req) else { panic!("expected references") };
        assert_eq!(refs.len(), 1);
        assert!(refs[0].text.contains("Abernathy"), "{refs:?}");
    });
}
