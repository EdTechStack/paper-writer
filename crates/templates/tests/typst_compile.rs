//! Scaffold → compile the built-in Blank Typst template with the real engine
//! (Issue 12 §4). Skips with a printed reason when `TW_ENGINE_BIN` is not set.
//!
//! `TW_WRITE_PREVIEWS=1 cargo test -p templates --test typst_compile -- --ignored`
//! also renders `templates/typst-blank/previews/default.png` from page 1.

use std::collections::BTreeMap;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use engine_protocol::{
    LocalPackage, OpenProject, PageText, Request, RequestFrame, Response, ResponseFrame, Severity, read_frame,
    write_frame,
};
use templates::{Scaffold, ScaffoldRequest, scaffold_project};
use tw_core::profile::{Degree, Profile};
use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectKind};

const TEMPLATE_ID: &str = "typst-blank";
const TEMPLATE_VERSION: &str = "1.0.0";

fn engine_bin() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("TW_ENGINE_BIN")?);
    path.is_file().then_some(path)
}

fn template_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates").join(TEMPLATE_ID)
}

/// Installed `fonts-thesis` folder (the app's data folder, or `TW_FONTS_DIR`).
fn font_dirs() -> Vec<PathBuf> {
    if let Some(dir) = std::env::var_os("TW_FONTS_DIR") {
        let dir = PathBuf::from(dir);
        return dir.is_dir().then_some(dir).into_iter().collect();
    }
    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        roots.push(home.join("Library/Application Support/Paper Writer/components"));
        roots.push(home.join(".local/share/paper-writer/components"));
        roots.push(home.join("AppData/Roaming/Paper Writer/components"));
    }
    if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
        roots.push(PathBuf::from(data).join("paper-writer/components"));
    }
    roots.into_iter().map(|r| r.join("fonts/thesis-1")).filter(|p| p.is_dir()).collect()
}

fn request(language: Language) -> ScaffoldRequest {
    ScaffoldRequest {
        params: CreateProjectParams {
            title: "Sparse vs Dense Retrieval: A Survey".into(),
            kind: ProjectKind::Paper,
            engine: EngineKind::Typst,
            template_id: TEMPLATE_ID.into(),
            template_variant: None,
            field: Some("Computer Science".into()),
            due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
            language,
            location: None,
            github: None,
        },
        profile: Profile {
            name: Some("Lena Hoffmann".into()),
            university: Some("University of Münster".into()),
            degree: Some(Degree::Master),
            email: Some("lena@uni-muenster.de".into()),
            ..Default::default()
        },
        components_dir: PathBuf::from("/nonexistent-components"),
    }
}

fn write(scaffold: &Scaffold, dir: &Path) {
    for file in &scaffold.files {
        let path = dir.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
}

struct Engine {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Engine {
    fn start(bin: &Path) -> Self {
        let mut child = Command::new(bin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start engine");
        let stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let hello = read_frame::<_, ResponseFrame>(&mut stdout).unwrap().expect("hello frame");
        assert!(
            matches!(hello.response, Response::Hello { protocol, .. } if protocol == engine_protocol::PROTOCOL_VERSION),
            "unexpected handshake: {:?}",
            hello.response
        );
        Self { child, stdin, stdout, next: 1 }
    }

    fn call(&mut self, request: Request) -> Response {
        let id = self.next;
        self.next += 1;
        write_frame(&mut self.stdin, &RequestFrame { id, request }).unwrap();
        self.stdin.flush().unwrap();
        loop {
            let frame = read_frame::<_, ResponseFrame>(&mut self.stdout).unwrap().expect("engine closed");
            if frame.id == id {
                return frame.response;
            }
        }
    }

    fn open(&mut self, root: &Path) {
        let open = OpenProject {
            root: root.to_path_buf(),
            main: "main.typ".into(),
            inputs: BTreeMap::from([("tw-mode".to_string(), "final".to_string())]),
            font_dirs: font_dirs(),
            system_fonts: false,
            package_cache: None,
            allow_package_downloads: false,
            local_packages: vec![LocalPackage {
                spec: format!("@tw/{TEMPLATE_ID}:{TEMPLATE_VERSION}"),
                path: template_dir(),
            }],
            package_namespaces: Vec::new(),
        };
        match self.call(Request::Open(open)) {
            Response::Ok => {}
            other => panic!("open failed: {other:?}"),
        }
    }

    fn compile(&mut self) -> engine_protocol::CompileResult {
        match self.call(Request::Compile { rev: 1 }) {
            Response::Compiled(c) => c,
            other => panic!("compile failed: {other:?}"),
        }
    }

    fn page_text(&mut self, page: u32) -> PageText {
        match self.call(Request::PageText { page }) {
            Response::PageText(t) => t,
            other => panic!("page text failed: {other:?}"),
        }
    }

    fn thumbnail(&mut self, page: u32, width_px: u32) -> Vec<u8> {
        match self.call(Request::RenderThumbnail { page, width_px }) {
            Response::Thumbnail { png, .. } => png,
            other => panic!("thumbnail failed: {other:?}"),
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = write_frame(&mut self.stdin, &RequestFrame { id: self.next, request: Request::Shutdown });
        let _ = self.stdin.flush();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn page_words(text: &PageText) -> String {
    text.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ")
}

fn file_text(scaffold: &Scaffold, path: &str) -> String {
    let f = scaffold.files.iter().find(|f| f.path == Path::new(path)).unwrap_or_else(|| panic!("{path} missing"));
    String::from_utf8(f.contents.clone()).unwrap()
}

#[test]
fn typst_blank_scaffold_en_and_de() {
    let en = scaffold_project(&request(Language::En)).unwrap();
    assert_eq!(en.template_version, TEMPLATE_VERSION);
    assert_eq!(en.main, "main.typ");
    assert!(en.latex.is_none());
    assert_eq!(en.chapters, [("start.typ".into(), "Document".into())]);
    assert!(!en.files.iter().any(|f| f.path.starts_with("chapters")), "no chapters folder");
    let t = file_text(&en, "template.typ");
    assert!(t.contains("#import \"@tw/typst-blank:1.0.0\": thesis"), "{t}");
    assert!(t.contains("  lang: \"en\",\n"));
    assert!(t.contains("  title: \"Sparse vs Dense Retrieval: A Survey\",\n"));
    assert!(t.contains("  author: \"Lena Hoffmann\",\n"));
    assert!(t.contains("  submission: datetime(year: 2027, month: 2, day: 14),\n"));
    assert!(t.contains("  citation-style: \"ieee\",\n"));
    assert!(!t.contains("parts-before"));
    let main = file_text(&en, "main.typ");
    assert!(main.contains("#show: thesis.with(..config)"));
    assert!(main.contains("#include \"start.typ\""));
    assert!(main.contains("#bibliography(\"refs.bib\")"));
    assert_eq!(file_text(&en, "start.typ"), "Start writing here. Replace this paragraph with your own text.\n");
    assert!(file_text(&en, "refs.bib").contains("@book{harrow2015thesis"));
    file_text(&en, "figures/.gitkeep");

    let de = scaffold_project(&request(Language::De)).unwrap();
    assert_eq!(de.chapters, [("start.typ".into(), "Dokument".into())]);
    let t = file_text(&de, "template.typ");
    assert!(t.contains("  lang: \"de\",\n"));
    assert!(t.contains("  kind: \"Artikel\",\n"));
    assert_eq!(
        file_text(&de, "start.typ"),
        "Schreiben Sie hier Ihren Text. Ersetzen Sie diesen Absatz durch Ihren eigenen Text.\n"
    );
    let main = file_text(&de, "main.typ");
    assert!(main.contains("#include \"start.typ\""));
    assert!(main.contains("#bibliography(\"refs.bib\")"));
}

#[test]
fn typst_blank_compiles_with_the_real_engine_en_and_de() {
    let Some(bin) = engine_bin() else {
        eprintln!("skipping Blank Typst engine test: TW_ENGINE_BIN not set");
        return;
    };
    let mut engine = Engine::start(&bin);
    for (language, starter, date) in [
        (Language::En, "Start writing here. Replace this paragraph with your own text.", "February 14, 2027"),
        (
            Language::De,
            "Schreiben Sie hier Ihren Text. Ersetzen Sie diesen Absatz durch Ihren eigenen Text.",
            "14. Februar 2027",
        ),
    ] {
        let scaffold = scaffold_project(&request(language)).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        write(&scaffold, tmp.path());
        engine.open(tmp.path());
        let compiled = engine.compile();
        let warnings: Vec<_> = compiled.diagnostics.iter().filter(|d| d.severity == Severity::Warning).collect();
        assert!(compiled.ok, "{language:?}: {:#?}", compiled.diagnostics);
        assert!(warnings.is_empty(), "{language:?}: warnings {warnings:#?}");
        assert_eq!(compiled.page_count, 1, "{language:?}: exactly one page");
        let text = page_words(&engine.page_text(0));
        for expected in ["Sparse vs Dense Retrieval: A Survey", "Lena Hoffmann", date, starter] {
            assert!(text.contains(expected), "{language:?}: page lacks {expected:?}\n{text}");
        }
        assert!(!text.contains("Table of Contents") && !text.contains("Inhaltsverzeichnis"), "{language:?}: no TOC");
    }
}

#[test]
fn typst_blank_citation_prints_a_bibliography() {
    let Some(bin) = engine_bin() else {
        eprintln!("skipping Blank Typst citation test: TW_ENGINE_BIN not set");
        return;
    };
    let scaffold = scaffold_project(&request(Language::En)).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    write(&scaffold, tmp.path());
    std::fs::write(tmp.path().join("start.typ"), "See @harrow2015thesis.\n").unwrap();
    let mut engine = Engine::start(&bin);
    engine.open(tmp.path());
    let compiled = engine.compile();
    assert!(compiled.ok && compiled.diagnostics.is_empty(), "{:#?}", compiled.diagnostics);
    assert_eq!(compiled.page_count, 1);
    let text = page_words(&engine.page_text(0));
    assert!(text.contains("Harrow") && text.contains("Writing a Thesis"), "bibliography missing:\n{text}");
}

/// Render the committed gallery preview from the fresh English scaffold.
#[test]
#[ignore = "writes templates/typst-blank/previews/default.png"]
fn write_typst_previews() {
    if std::env::var("TW_WRITE_PREVIEWS").as_deref() != Ok("1") {
        eprintln!("set TW_WRITE_PREVIEWS=1 to write previews");
        return;
    }
    let Some(bin) = engine_bin() else {
        eprintln!("skipping preview render: TW_ENGINE_BIN not set");
        return;
    };
    let scaffold = scaffold_project(&request(Language::En)).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    write(&scaffold, tmp.path());
    let mut engine = Engine::start(&bin);
    engine.open(tmp.path());
    let compiled = engine.compile();
    assert!(compiled.ok && compiled.page_count == 1, "{:#?}", compiled.diagnostics);
    let png = engine.thumbnail(0, 240);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates").join(TEMPLATE_ID).join("previews");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("default.png"), png).unwrap();
}
