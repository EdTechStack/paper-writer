//! Real-engine tests from the Issue 11 `styles` brief (§3 table, reference
//! lists per style, MLA file compiling from `template.typ`). Skipped without
//! `TW_ENGINE_BIN`; a skipped run proves nothing.

use std::path::Path;

use engine_host::{EngineConfig, EngineHost, OpenProject, Request, Response};

use templates::MLA_CSL;

fn engine() -> Option<EngineHost> {
    let bin = std::env::var_os("TW_ENGINE_BIN")?;
    if !Path::new(&bin).is_file() {
        eprintln!("skipped: TW_ENGINE_BIN is not a file");
        return None;
    }
    Some(EngineHost::new(EngineConfig::new(std::path::PathBuf::from(bin))))
}

const KHAN: &str = r#"
@book{khan2018,
  author    = {Khan, Rahim},
  title     = {On Office Letters},
  publisher = {UPL},
  address   = {Dhaka},
  year      = {2018},
}
"#;

const SOURCES: &str = r#"
@article{art1, author = {Ada One}, title = {A one-author article}, journal = {Journal of Tests}, volume = {1}, number = {2}, pages = {1--10}, year = {2020}}
@article{art2, author = {Ada One and Ben Two}, title = {A two-author article}, journal = {Journal of Tests}, volume = {1}, number = {2}, pages = {11--20}, year = {2020}}
@article{art3, author = {Ada One and Ben Two and Cyd Three}, title = {A three-author article}, journal = {Journal of Tests}, volume = {1}, number = {2}, pages = {21--30}, year = {2020}}
@article{art21, author = {Ada One and Ben Two and Cyd Three and Dan Four and Eve Five and Fay Six and Gus Seven and Hal Eight and Ivy Nine and Jo Ten and Kim Eleven and Lou Twelve and Max Thirteen and Ned Fourteen and Ola Fifteen and Pat Sixteen and Quin Seventeen and Ray Eighteen and Sam Nineteen and Tia Twenty and Uma Twentyone}, title = {A 21-author article}, journal = {Journal of Tests}, volume = {1}, number = {2}, pages = {31--40}, year = {2020}}
@book{book1, author = {Ada One}, title = {A one-author book}, publisher = {Press}, address = {Berlin}, year = {2021}}
@book{book2, author = {Ada One and Ben Two}, title = {A two-author book}, publisher = {Press}, address = {Berlin}, year = {2021}}
@book{book3, author = {Ada One and Ben Two and Cyd Three}, title = {A three-author book}, publisher = {Press}, address = {Berlin}, year = {2021}}
@book{book21, author = {Ada One and Ben Two and Cyd Three and Dan Four and Eve Five and Fay Six and Gus Seven and Hal Eight and Ivy Nine and Jo Ten and Kim Eleven and Lou Twelve and Max Thirteen and Ned Fourteen and Ola Fifteen and Pat Sixteen and Quin Seventeen and Ray Eighteen and Sam Nineteen and Tia Twenty and Uma Twentyone}, title = {A 21-author book}, publisher = {Press}, address = {Berlin}, year = {2021}}
@incollection{chap1, author = {Ada One}, title = {A one-author chapter}, booktitle = {Collected Tests}, publisher = {Press}, address = {Berlin}, pages = {1--12}, year = {2022}}
@incollection{chap2, author = {Ada One and Ben Two}, title = {A two-author chapter}, booktitle = {Collected Tests}, publisher = {Press}, address = {Berlin}, pages = {13--24}, year = {2022}}
@incollection{chap3, author = {Ada One and Ben Two and Cyd Three}, title = {A three-author chapter}, booktitle = {Collected Tests}, publisher = {Press}, address = {Berlin}, pages = {25--36}, year = {2022}}
@incollection{chap21, author = {Ada One and Ben Two and Cyd Three and Dan Four and Eve Five and Fay Six and Gus Seven and Hal Eight and Ivy Nine and Jo Ten and Kim Eleven and Lou Twelve and Max Thirteen and Ned Fourteen and Ola Fifteen and Pat Sixteen and Quin Seventeen and Ray Eighteen and Sam Nineteen and Tia Twenty and Uma Twentyone}, title = {A 21-author chapter}, booktitle = {Collected Tests}, publisher = {Press}, address = {Berlin}, pages = {37--48}, year = {2022}}
@online{web1, author = {Ada One}, title = {A one-author website}, url = {https://example.org/one}, year = {2023}}
@online{web2, author = {Ada One and Ben Two}, title = {A two-author website}, url = {https://example.org/two}, year = {2023}}
@online{web3, author = {Ada One and Ben Two and Cyd Three}, title = {A three-author website}, url = {https://example.org/three}, year = {2023}}
@online{web21, author = {Ada One and Ben Two and Cyd Three and Dan Four and Eve Five and Fay Six and Gus Seven and Hal Eight and Ivy Nine and Jo Ten and Kim Eleven and Lou Twelve and Max Thirteen and Ned Fourteen and Ola Fifteen and Pat Sixteen and Quin Seventeen and Ray Eighteen and Sam Nineteen and Tia Twenty and Uma Twentyone}, title = {A 21-author website}, url = {https://example.org/21}, year = {2023}}
@phdthesis{thesis1, author = {Ada One}, title = {A one-author thesis}, school = {University}, address = {Berlin}, year = {2024}}
@phdthesis{thesis2, author = {Ada One and Ben Two}, title = {A two-author thesis}, school = {University}, address = {Berlin}, year = {2024}}
@phdthesis{thesis3, author = {Ada One and Ben Two and Cyd Three}, title = {A three-author thesis}, school = {University}, address = {Berlin}, year = {2024}}
@phdthesis{thesis21, author = {Ada One and Ben Two and Cyd Three and Dan Four and Eve Five and Fay Six and Gus Seven and Hal Eight and Ivy Nine and Jo Ten and Kim Eleven and Lou Twelve and Max Thirteen and Ned Fourteen and Ola Fifteen and Pat Sixteen and Quin Seventeen and Ray Eighteen and Sam Nineteen and Tia Twenty and Uma Twentyone}, title = {A 21-author thesis}, school = {University}, address = {Berlin}, year = {2024}}
"#;

async fn compile_text(host: &EngineHost, dir: &Path) -> String {
    let open =
        OpenProject { root: dir.to_path_buf(), main: "main.typ".into(), system_fonts: true, ..Default::default() };
    host.call(Request::Open(open)).await.expect("open project");
    let compiled = host.call(Request::Compile { rev: 1 }).await.expect("compile request");
    let Response::Compiled(c) = compiled else { panic!("not compiled: {compiled:?}") };
    assert!(c.ok, "compile failed: {:?}", c.diagnostics);
    let mut out = String::new();
    for page in 0..c.page_count {
        let Response::PageText(t) = host.call(Request::PageText { page }).await.expect("page text") else {
            panic!("no page text");
        };
        for run in t.runs {
            out.push_str(&run.text);
            out.push('\n');
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn issue_table_prints_every_style_on_the_real_engine() {
    let Some(host) = engine() else { return };
    let cases: [(&str, &str, &str, &str); 6] = [
        ("apa", "\"apa\"", "@khan2018[p. 4]", "(Khan, 2018, p. 4)"),
        ("ieee", "\"ieee\"", "@khan2018[p. 4]", "[1, p. 4]"),
        ("harvard-cite-them-right", "\"harvard-cite-them-right\"", "@khan2018[p. 4]", "(Khan, 2018, p. 4)"),
        ("chicago-author-date", "\"chicago-author-date\"", "@khan2018[4]", "(Khan 2018, 4)"),
        ("chicago-notes", "\"chicago-notes\"", "@khan2018[4]", "Rahim Khan, On Office Letters (UPL, 2018), 4."),
        ("mla", "path(\"styles/mla.csl\")", "@khan2018[4]", "(Khan 4)"),
    ];
    for (id, style, cite, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("refs.bib"), KHAN).unwrap();
        if id == "mla" {
            std::fs::create_dir_all(dir.path().join("styles")).unwrap();
            std::fs::write(dir.path().join("styles/mla.csl"), MLA_CSL).unwrap();
        }
        let main = format!(
            "#set page(width: 16cm, height: 8cm, margin: 1cm)\n#set bibliography(style: {style})\n{cite}\n#bibliography(\"refs.bib\")\n"
        );
        std::fs::write(dir.path().join("main.typ"), main).unwrap();
        let text = compile_text(&host, dir.path()).await;
        eprintln!("--- {id} ---\n{text}");
        assert!(text.contains(expected), "{id}: expected {expected:?} in:\n{text}");
    }
    host.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reference_lists_cover_types_and_author_counts_in_every_style() {
    let Some(host) = engine() else { return };
    for style in tw_core::citation::styles().into_iter().filter(|s| s.typst_name.is_some()) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("refs.bib"), SOURCES).unwrap();
        let use_style = if style.id == "mla" {
            std::fs::create_dir_all(dir.path().join("styles")).unwrap();
            std::fs::write(dir.path().join("styles/mla.csl"), MLA_CSL).unwrap();
            "path(\"styles/mla.csl\")".to_string()
        } else {
            format!("\"{}\"", style.typst_name.clone().unwrap())
        };
        let keys: Vec<&str> = SOURCES
            .lines()
            .filter_map(|l| {
                l.trim().strip_prefix('@').and_then(|r| r.split_once('{')).map(|(_, r)| r.split(',').next().unwrap())
            })
            .collect();
        let cites = keys.iter().map(|k| format!("@{k}")).collect::<Vec<_>>().join(" ");
        let main = format!(
            "#set page(width: 22cm, height: 200cm, margin: 1cm)\n#set bibliography(style: {use_style})\n{cites}\n#bibliography(\"refs.bib\")\n"
        );
        std::fs::write(dir.path().join("main.typ"), main).unwrap();
        let text = compile_text(&host, dir.path()).await;
        let lower = text.to_lowercase();
        for k in &keys {
            assert!(!text.contains(&format!("@{k}")), "{}: unresolved @{k}", style.id);
        }
        for title in [
            "one-author article",
            "two-author article",
            "three-author article",
            "21-author article",
            "one-author book",
            "two-author book",
            "three-author book",
            "21-author book",
            "one-author chapter",
            "two-author chapter",
            "three-author chapter",
            "21-author chapter",
            "one-author website",
            "two-author website",
            "three-author website",
            "21-author website",
            "one-author thesis",
            "two-author thesis",
            "three-author thesis",
            "21-author thesis",
        ] {
            assert!(lower.contains(title), "{}: missing {title:?} in:\n{text}", style.id);
        }
        eprintln!("=== {} bibliography ===\n{text}", style.id);
    }
    host.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mla_template_typ_reads_the_project_style_file() {
    let Some(host) = engine() else { return };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("refs.bib"), KHAN).unwrap();
    std::fs::create_dir_all(dir.path().join("styles")).unwrap();
    std::fs::write(dir.path().join("styles/mla.csl"), MLA_CSL).unwrap();
    std::fs::write(
        dir.path().join("template.typ"),
        "#let config = (\n  citation-style: path(\"styles/mla.csl\"),\n)\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("main.typ"),
        "#import \"template.typ\": config\n#set bibliography(style: config.citation-style)\n@khan2018[4]\n#bibliography(\"refs.bib\")\n",
    )
    .unwrap();
    let text = compile_text(&host, dir.path()).await;
    assert!(text.contains("(Khan 4)"), "{text}");
    host.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn published_examples_match_where_they_agree() {
    let Some(host) = engine() else { return };
    // One matching published-style example per style (complete lists are in
    // the report; Typst repeats the book title of a chapter in some styles).
    let cases: [(&str, &str, &str); 6] = [
        ("apa", "\"apa\"", "One, A. (2020). A one-author article. Journal of Tests, 1(2), 1–10."),
        (
            "ieee",
            "\"ieee\"",
            "[2] A. One, B. Two, and C. Three, “A three-author article,” Journal of Tests, vol. 1, no. 2, pp. 21–30, 2020.",
        ),
        (
            "chicago-author-date",
            "\"chicago-author-date\"",
            "One, Ada. 2020. “A One-Author Article.” Journal of Tests 1 (2): 1–10.",
        ),
        (
            "harvard-cite-them-right",
            "\"harvard-cite-them-right\"",
            "One, A. (2020) “A one-author article,” Journal of Tests, 1(2), pp. 1–10.",
        ),
        (
            "chicago-notes",
            "\"chicago-notes\"",
            "One, Ada. “A One-Author Article.” Journal of Tests 1, no. 2 (2020): 1–10.",
        ),
        (
            "mla",
            "path(\"styles/mla.csl\")",
            "One, Ada. “A One-Author Article.” Journal of Tests, vol. 1, no. 2, 2020, pp. 1–10.",
        ),
    ];
    for (id, style, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("refs.bib"), SOURCES).unwrap();
        if id == "mla" {
            std::fs::create_dir_all(dir.path().join("styles")).unwrap();
            std::fs::write(dir.path().join("styles/mla.csl"), MLA_CSL).unwrap();
        }
        let main = format!(
            "#set page(width: 22cm, height: 100cm, margin: 1cm)\n#set bibliography(style: {style})\n@art1 @art3\n#bibliography(\"refs.bib\")\n"
        );
        std::fs::write(dir.path().join("main.typ"), main).unwrap();
        let text = compile_text(&host, dir.path()).await;
        let flat: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let expected_flat: String = expected.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(flat.contains(&expected_flat), "{id}: published example differs:\n{text}");
    }
    host.shutdown().await;
}

/// `SOURCES` shares one author and year, so styles shorten names to tell them apart.
/// Different sources show the real rule: APA writes up to 20 authors out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apa_writes_out_every_author_of_unrelated_sources() {
    let Some(host) = engine() else { return };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("refs.bib"),
        r#"
@article{khan, author={Khan, Rahim}, title={Letters and order}, journal={Journal of Work}, volume={3}, number={1}, pages={1--10}, year={2018}}
@article{abernathy, author={Abernathy, Mia and Ferraro, Dan and Lind, Jo}, title={Paper trails}, journal={Journal of Work}, volume={12}, number={3}, pages={441--462}, year={2020}}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("main.typ"),
        "#set page(width: 30cm, height: 20cm)\n#set bibliography(style: \"apa\")\n@khan @abernathy\n#bibliography(\"refs.bib\")\n",
    )
    .unwrap();
    let flat = compile_text(&host, dir.path()).await.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(flat.contains("Abernathy, M., Ferraro, D., & Lind, J. (2020). Paper trails."), "{flat}");
    host.shutdown().await;
}
