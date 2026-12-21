//! Every diffmark case must compile, and every `<tw-change-N>` must come back as a
//! `MarkerKind::Change` position (protocol v4).

use std::path::Path;

use engine_protocol::{MarkerKind, OpenProject, Request, Response};
use typst_engine::{Engine, no_events};
use typst_tools::diffmark::{TW_DIFF_PATH, TW_DIFF_TYP, mark};

include!("../../typst-tools/tests/diffmark_cases.rs.in");

const BIB: &str = "@article{rag, title={RAG}, author={Abernathy, D.}, year={2020}}\n\
@article{selfrag, title={Tessera}, author={Corrigan, M.}, year={2024}}\n\
@article{realm, title={Quarry}, author={Bellweather, K.}, year={2020}}\n";

fn big_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(256 << 20).spawn(f).unwrap().join().unwrap()
}

fn compile(dir: &Path, engine: &mut Engine) -> Result<engine_protocol::DocumentInfo, String> {
    let open =
        OpenProject { root: dir.to_path_buf(), main: "main.typ".into(), system_fonts: true, ..Default::default() };
    assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
    match engine.handle(Request::Compile { rev: 1 }).0 {
        Response::Compiled(c) if c.ok => {}
        Response::Compiled(c) => {
            return Err(c.diagnostics.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("; "));
        }
        other => return Err(format!("{other:?}")),
    }
    match engine.handle(Request::DocumentInfo).0 {
        Response::DocumentInfo(i) => Ok(i),
        other => Err(format!("{other:?}")),
    }
}

#[test]
fn marked_cases_compile_and_report_changes() {
    big_stack(|| {
        let mut engine = Engine::new(no_events());
        let mut failures = Vec::new();
        for (name, base, target) in CASES {
            let dir = tempfile::tempdir().unwrap();
            let m = mark(base, target, 1);
            std::fs::write(dir.path().join("case.typ"), &m.source).unwrap();
            std::fs::write(dir.path().join(TW_DIFF_PATH), TW_DIFF_TYP).unwrap();
            std::fs::write(dir.path().join("refs.bib"), BIB).unwrap();
            std::fs::write(dir.path().join("main.typ"), "#include \"case.typ\"\n#bibliography(\"refs.bib\")\n")
                .unwrap();
            match compile(dir.path(), &mut engine) {
                Ok(info) => {
                    let found: Vec<&str> =
                        info.markers.iter().filter(|b| b.kind == MarkerKind::Change).map(|b| b.key.as_str()).collect();
                    let want: Vec<String> = m.changes.iter().map(|c| c.n.to_string()).collect();
                    if found != want {
                        failures.push(format!("{name}: markers {found:?}, want {want:?}"));
                    }
                }
                Err(e) => failures.push(format!("{name}: {e}\n{}", m.source)),
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    });
}

#[test]
fn helper_compiles_alone() {
    big_stack(|| {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(TW_DIFF_PATH), TW_DIFF_TYP).unwrap();
        std::fs::write(
            dir.path().join("main.typ"),
            "#import \"/tw-diff.typ\": *\nA #tw-ins[new]<tw-change-1> and #tw-del[old]<tw-change-2> word.\n\n\
             #tw-changed[#table(columns: 2, [a], [b])]<tw-change-3>\n\n#tw-removed-block(\"Table removed\")<tw-change-4>\n",
        )
        .unwrap();
        let mut engine = Engine::new(no_events());
        let info = compile(dir.path(), &mut engine).unwrap();
        let changes: Vec<_> = info.markers.iter().filter(|b| b.kind == MarkerKind::Change).collect();
        assert_eq!(changes.len(), 4);
        // Document order = increasing y on page 1.
        assert!(changes.windows(2).all(|w| w[0].y_pt <= w[1].y_pt), "{changes:?}");
        assert!(changes.iter().all(|c| c.page == 0 && c.y_pt > 0.0));
    });
}
