//! Nothing set in `CreateProjectParams` (the new optional fields all `None`)
//! must produce byte-identical files to the code before Issue 11.
//! `fixtures_scaffold_before_11.txt` was generated from that code (hashes per case).
//! One later change on purpose: `twacl.sty` sets two columns.

use std::path::PathBuf;

use sha2::{Digest, Sha256};
use templates::{ScaffoldRequest, scaffold_project};
use tw_core::profile::{Degree, Profile};
use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectKind};

fn generate() -> String {
    let langs = [Language::En, Language::De, Language::EnDe];
    let cases: Vec<(&str, Option<&str>, EngineKind, ProjectKind)> = vec![
        ("plain-report", None, EngineKind::Typst, ProjectKind::Paper),
        ("plain-report", None, EngineKind::Typst, ProjectKind::MastersThesis),
        ("plain-report", None, EngineKind::Typst, ProjectKind::Expose),
        ("uni-ms-thesis", Some("master"), EngineKind::Typst, ProjectKind::MastersThesis),
        ("uni-ms-thesis", Some("bachelor"), EngineKind::Typst, ProjectKind::BachelorsThesis),
        ("uni-ms-thesis", Some("expose"), EngineKind::Typst, ProjectKind::Expose),
        ("latex-thesis", Some("master"), EngineKind::Latex, ProjectKind::MastersThesis),
        ("latex-thesis", Some("bachelor"), EngineKind::Latex, ProjectKind::BachelorsThesis),
        ("latex-thesis", Some("expose"), EngineKind::Latex, ProjectKind::Expose),
        ("acl-paper", None, EngineKind::Latex, ProjectKind::Paper),
        ("ieee-conference", None, EngineKind::Latex, ProjectKind::Paper),
        ("latex-blank", None, EngineKind::Latex, ProjectKind::Paper),
    ];
    let mut out = String::new();
    for (tpl, variant, engine, kind) in cases {
        for lang in langs {
            // G12 intentionally changes "English & German" for Münster (German abstract); covered by a unit test.
            if tpl == "uni-ms-thesis" && lang == Language::EnDe {
                continue;
            }
            let req = ScaffoldRequest {
                params: CreateProjectParams {
                    title: "When to Retrieve: \"Adaptive\" Retrieval\\Grounding".into(),
                    kind,
                    engine,
                    template_id: tpl.into(),
                    template_variant: variant.map(Into::into),
                    field: Some("Computer Science".into()),
                    due: chrono::NaiveDate::from_ymd_opt(2027, 2, 14),
                    language: lang,
                    location: None,
                    github: None,
                    citation_style: None,
                    body_font: None,
                    body_size: None,
                    parts: None,
                    page_limit: None,
                    abstract_languages: None,
                },
                profile: Profile {
                    name: Some("Lena Hoffmann".into()),
                    university: Some("University of Münster".into()),
                    degree: Some(Degree::Master),
                    email: Some("lena@uni-muenster.de".into()),
                    ..Default::default()
                },
                components_dir: PathBuf::from("/nonexistent-components"),
                citation_style: None,
                own_style: None,
            };
            let s = scaffold_project(&req).unwrap();
            let mut files = s.files.clone();
            files.sort_by(|a, b| a.path.cmp(&b.path));
            out.push_str(&format!(
                "CASE {tpl} {:?} {engine:?} {kind:?} {lang:?} main={} tver={} ever={} latex={:?} chapters={:?}\n",
                variant, s.main, s.template_version, s.engine_version, s.latex, s.chapters
            ));
            for f in files {
                let h = hex::encode(Sha256::digest(&f.contents));
                out.push_str(&format!("  {} {}\n", f.path.display(), h));
            }
        }
    }
    out
}

#[test]
fn nothing_set_matches_the_files_from_before_issue_11() {
    // `twthesis.sty` may differ from before Issue 11: new LaTeX styles need its
    // biblatex loading; the rendered default documents are byte-for-page equal.
    let expected = include_str!("fixtures_scaffold_before_11.txt").replace("\r\n", "\n");
    let actual = generate();
    if actual != expected {
        let (a, e): (Vec<_>, Vec<_>) = (actual.lines().collect(), expected.lines().collect());
        let first = (0..a.len().max(e.len())).find(|&i| a.get(i) != e.get(i)).unwrap_or(0);
        panic!(
            "scaffold output changed at line {}:\n  before: {:?}\n  after:  {:?}",
            first + 1,
            e.get(first),
            a.get(first)
        );
    }
}
