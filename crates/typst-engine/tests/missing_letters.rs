//! Missing-letter detection (Issue 12 §4): glyphs without a font.
//!
//! Also holds a small 100-page timing check (`--ignored --nocapture`) used for
//! the issue report: a cold compile, then warm one-character edits.

use std::path::PathBuf;
use std::time::Instant;

use engine_protocol::{CompileResult, OpenProject, Request, Response, Severity, TextEdit};
use typst_engine::{Engine, no_events};

const PAGE_EDITS: usize = 30;

/// DMSans has Latin letters only, so CJK names are deterministic missing glyphs.
fn font_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/icons/src")
}

fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn open_engine(dir: &std::path::Path, system_fonts: bool) -> Engine {
    let mut engine = Engine::new(no_events());
    let open = OpenProject {
        root: dir.to_path_buf(),
        main: "main.typ".into(),
        font_dirs: vec![font_dir()],
        system_fonts,
        ..Default::default()
    };
    assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
    engine
}

/// Same setup as the "before" timing run: system fonts, no component fonts.
fn open_engine_plain(dir: &std::path::Path) -> Engine {
    let mut engine = Engine::new(no_events());
    let open =
        OpenProject { root: dir.to_path_buf(), main: "main.typ".into(), system_fonts: true, ..Default::default() };
    assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
    engine
}

fn compile(engine: &mut Engine) -> CompileResult {
    match engine.handle(Request::Compile { rev: 1 }).0 {
        Response::Compiled(c) => c,
        other => panic!("expected Compiled, got {other:?}"),
    }
}

fn project(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("main.typ"), text).unwrap();
    dir
}

/// Project that names the one deterministic font (DM Sans, Latin only).
fn letter_project(text: &str) -> tempfile::TempDir {
    project(&format!("#set text(font: \"DM Sans 9pt\")\n{text}"))
}

fn missing(c: &CompileResult) -> Vec<&engine_protocol::Diagnostic> {
    c.diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning && d.message.starts_with("Missing letters:"))
        .collect()
}

#[test]
fn reports_one_warning_with_count_letters_and_first_place() {
    big_stack(|| {
        let dir = letter_project(
            "= Certificate\n\nTo whom it may concern,\n\nThis is to certify that 王小明 served as Assistant Teacher.\n",
        );
        let mut engine = open_engine(dir.path(), false);
        let c = compile(&mut engine);
        assert!(c.ok, "{:?}", c.diagnostics);
        let w = missing(&c);
        assert_eq!(w.len(), 1, "one warning per document: {:?}", c.diagnostics);
        assert_eq!(w[0].message, "Missing letters: 3 letters (王小明)");
        assert_eq!(w[0].hints, ["System fonts are off."]);
        let span = w[0].span.as_ref().expect("first place");
        assert_eq!(span.path, "main.typ");
        assert_eq!(span.line, 6);
        let text = std::fs::read_to_string(dir.path().join("main.typ")).unwrap();
        assert_eq!(&text[span.start as usize..span.end as usize], "王小明", "the whole name is marked");
    });
}

#[test]
fn spaces_control_chars_and_joiners_do_not_count() {
    big_stack(|| {
        let dir = letter_project("A\u{200D}\u{200B}\u{00AD}\u{0007} B 王\n");
        let mut engine = open_engine(dir.path(), false);
        let c = compile(&mut engine);
        assert!(c.ok, "{:?}", c.diagnostics);
        let w = missing(&c);
        assert_eq!(w.len(), 1, "{:?}", c.diagnostics);
        assert_eq!(w[0].message, "Missing letters: 1 letter (王)");
    });
}

#[test]
fn one_warning_spans_pages_and_keeps_reading_order() {
    big_stack(|| {
        let dir = letter_project("王\n#pagebreak()\n小明\n");
        let mut engine = open_engine(dir.path(), false);
        let c = compile(&mut engine);
        assert!(c.ok, "{:?}", c.diagnostics);
        assert_eq!(c.page_count, 2);
        let w = missing(&c);
        assert_eq!(w.len(), 1, "{:?}", c.diagnostics);
        assert_eq!(w[0].message, "Missing letters: 3 letters (王小明)");
        assert_eq!(w[0].span.as_ref().map(|s| s.line), Some(2));
    });
}

#[test]
fn warning_range_stays_on_the_name_after_edit_elsewhere() {
    big_stack(|| {
        let text = "#set text(font: \"DM Sans 9pt\")\n= One\n\nThis is to certify that 王小明 served.\n";
        let dir = project(text);
        let mut engine = open_engine(dir.path(), false);
        let first = compile(&mut engine);
        assert!(first.ok, "{:?}", first.diagnostics);
        let first_w = missing(&first);
        assert_eq!(first_w.len(), 1, "{:?}", first.diagnostics);
        let span = first_w[0].span.as_ref().expect("first place");
        assert_eq!(&text[span.start as usize..span.end as usize], "王小明");

        // An empty expression before the name renders nothing (same page hash) but
        // adds source bytes and nodes inside the paragraph.
        let added = "#[]";
        let at = text.find('王').unwrap() as u32;
        let after = format!("{}{}{}", &text[..at as usize], added, &text[at as usize..]);
        engine.handle(Request::SetFile { path: "main.typ".into(), content: Some(text.to_string()) });
        engine.handle(Request::Update {
            path: "main.typ".into(),
            edits: vec![TextEdit { start: at, end: at, text: added.into() }],
        });
        let edited = compile(&mut engine);
        assert!(edited.ok, "{:?}", edited.diagnostics);
        assert_eq!(edited.pages[0].hash, first.pages[0].hash, "page looks the same");
        let w = missing(&edited);
        assert_eq!(w.len(), 1, "{:?}", edited.diagnostics);
        let span = w[0].span.as_ref().expect("first place after the edit");
        assert_eq!(span.path, "main.typ");
        assert_eq!(span.line, 4);
        assert_eq!(&after[span.start as usize..span.end as usize], "王小明", "warning must still mark the name");
    });
}

#[test]
fn page_walk_is_cached_by_page_hash() {
    big_stack(|| {
        let dir = letter_project("王\n#pagebreak()\nLena\n");
        let mut engine = open_engine(dir.path(), false);
        let first = compile(&mut engine);
        assert!(first.ok);
        assert_eq!(engine.missing_cache_stats(), (0, 2), "cold: walks both pages once");
        let second = compile(&mut engine);
        assert_eq!(second.pages, first.pages);
        assert_eq!(engine.missing_cache_stats(), (2, 2), "unchanged: both pages cached");
        // Edit page 2 only: page 1 stays a cache hit; only page 2 is walked again.
        let text = std::fs::read_to_string(dir.path().join("main.typ")).unwrap();
        let at = text.find("Lena").unwrap() as u32;
        engine.handle(Request::SetFile { path: "main.typ".into(), content: Some(text.clone()) });
        engine.handle(Request::Update {
            path: "main.typ".into(),
            edits: vec![TextEdit { start: at, end: at + 4, text: "Lina".into() }],
        });
        let edited = compile(&mut engine);
        assert_ne!(edited.pages[1].hash, first.pages[1].hash);
        assert_eq!(edited.pages[0].hash, first.pages[0].hash);
        assert_eq!(engine.missing_cache_stats(), (3, 3), "only the changed page is walked");
    });
}

fn hundred_page_doc() -> String {
    let mut s = String::from("#set page(paper: \"a5\")\n#set text(size: 10pt)\n");
    for i in 0..100 {
        if i > 0 {
            s.push_str("#pagebreak()\n");
        }
        s.push_str(&format!("= Chapter {i}\n\n"));
        for j in 0..8 {
            s.push_str(&format!(
                "Paragraph {j} of page {i} has enough ordinary words to fill the page and make the layout real. \
                 The quick brown fox jumps over the lazy dog 1234567890.\n\n"
            ));
        }
    }
    s
}

#[test]
#[ignore = "timing check: cargo test -p typst-engine --test missing_letters -- --ignored --nocapture"]
fn hundred_pages_timing() {
    big_stack(|| {
        let dir = project(&hundred_page_doc());
        let mut engine = open_engine_plain(dir.path());
        let cold = {
            let t = Instant::now();
            let c = compile(&mut engine);
            assert!(c.ok, "{:?}", c.diagnostics);
            assert!(c.page_count >= 95, "expected about 100 pages, got {}", c.page_count);
            t.elapsed().as_secs_f64() * 1000.0
        };
        let text = hundred_page_doc();
        let path = "main.typ";
        engine.handle(Request::SetFile { path: path.into(), content: Some(text.clone()) });
        let at = text.find("Paragraph 3 of page 50").unwrap() as u32;
        let mut warm = Vec::new();
        let mut changed_pages = 0u64;
        let mut prev_pages = compile(&mut engine).pages;
        for i in 0..PAGE_EDITS {
            let edit = if i % 2 == 0 {
                TextEdit { start: at, end: at, text: "x".into() }
            } else {
                TextEdit { start: at, end: at + 1, text: String::new() }
            };
            engine.handle(Request::Update { path: path.into(), edits: vec![edit] });
            let t = Instant::now();
            let c = compile(&mut engine);
            warm.push(t.elapsed().as_secs_f64() * 1000.0);
            assert!(c.ok, "{:?}", c.diagnostics);
            changed_pages += (0..c.pages.len()).filter(|&p| c.pages[p].hash != prev_pages[p].hash).count() as u64;
            prev_pages = c.pages.clone();
        }
        warm.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = warm[warm.len() / 2];
        let mean = warm.iter().sum::<f64>() / warm.len() as f64;
        eprintln!(
            "100 pages: cold compile {:.1} ms; warm one-page edit: median {:.1} ms, mean {:.1} ms ({} edits, {} changed pages, cache {:?})",
            cold,
            median,
            mean,
            PAGE_EDITS,
            changed_pages,
            engine.missing_cache_stats()
        );
    });
}
