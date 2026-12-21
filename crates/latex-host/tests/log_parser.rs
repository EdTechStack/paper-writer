//! The log parser against real TeX Live 2026 logs (committed fixtures).
//!
//! Regenerate with pdfLaTeX/LuaLaTeX (+ biber/makeindex/makeglossaries) from the
//! documents named in the tests; the fixtures keep the exact TeX wording.

use std::path::Path;

use engine_host::Severity;
use latex_host::log;

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/logs").join(format!("{name}.log"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn corpus_has_at_least_ten_real_logs_and_all_parse() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/logs");
    let logs: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "log"))
        .collect();
    assert!(logs.len() >= 10, "found {} logs", logs.len());
    for path in logs {
        let text = std::fs::read_to_string(&path).unwrap();
        let parsed = log::parse(&text);
        assert!(parsed.diagnostics.len() < 200, "{} produced noise", path.display());
    }
}

#[test]
fn undefined_control_sequence_has_file_line_and_token() {
    let parsed = log::parse(&read("undefined-command"));
    assert!(parsed.fatal);
    let d = parsed.diagnostics.iter().find(|d| d.severity == Severity::Error).unwrap();
    assert_eq!(d.file.as_deref(), Some("main.tex"));
    assert_eq!(d.line, Some(3));
    assert_eq!(d.message, "Undefined control sequence: \\autocitee");
}

#[test]
fn missing_dollar_and_alignment_tab() {
    let parsed = log::parse(&read("missing-dollar"));
    assert_eq!(parsed.errors(), 2);
    assert!(parsed.diagnostics.iter().all(|d| d.message.starts_with("Missing $ inserted")));

    let parsed = log::parse(&read("alignment-tab"));
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("Misplaced alignment tab")));
}

#[test]
fn runaway_argument_is_fatal() {
    let parsed = log::parse(&read("runaway-argument"));
    assert!(parsed.fatal);
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("File ended while scanning use of")));
}

#[test]
fn missing_begin_document_is_fatal() {
    let parsed = log::parse(&read("missing-begin-document"));
    assert!(parsed.fatal);
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("Missing \\begin{document}")));
}

#[test]
fn undefined_environment_and_extra_brace() {
    let parsed = log::parse(&read("environment-undefined"));
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("Environment tabel undefined")));

    let parsed = log::parse(&read("extra-brace"));
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("Too many }")));
}

#[test]
fn undefined_reference_is_a_warning_and_asks_for_a_rerun() {
    let parsed = log::parse(&read("undefined-reference"));
    assert!(!parsed.fatal);
    assert!(parsed.rerun);
    let d = parsed.diagnostics.iter().find(|d| d.message.contains("Reference")).unwrap();
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.line, Some(3));
}

#[test]
fn missing_package_names_the_file() {
    let parsed = log::parse(&read("missing-package"));
    assert!(parsed.fatal);
    assert_eq!(parsed.missing_files, ["siunitxx.sty"]);
}

#[test]
fn overfull_box_is_a_layout_diagnostic() {
    let parsed = log::parse(&read("overfull"));
    assert!(!parsed.fatal);
    let d = parsed.diagnostics.iter().find(|d| d.layout).unwrap();
    assert_eq!(d.severity, Severity::Warning);
    assert_eq!(d.line, Some(3));
}

#[test]
fn biblatex_first_pass_asks_for_biber() {
    let parsed = log::parse(&read("biblatex-rerun"));
    assert!(!parsed.fatal);
    assert!(parsed.rerun);
    assert!(
        !parsed.diagnostics.iter().any(|d| d.message.contains("Please (re)run")),
        "rerun hints are not diagnostics"
    );
}

#[test]
fn undefined_citation_is_a_warning() {
    let parsed = log::parse(&read("undefined-citation"));
    assert!(!parsed.fatal);
    let d = parsed.diagnostics.iter().find(|d| d.message.contains("Citation")).unwrap();
    assert_eq!(d.severity, Severity::Warning);
    assert!(d.message.contains("corrigan2024sirg"));
}

#[test]
fn font_and_title_errors() {
    let parsed = log::parse(&read("font-missing"));
    assert!(parsed.fatal);
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("cannot be found")));

    let parsed = log::parse(&read("missing-title"));
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("No \\title given")));

    let parsed = log::parse(&read("double-superscript"));
    assert!(parsed.diagnostics.iter().any(|d| d.message.contains("Double superscript")));
}

#[test]
fn clean_logs_have_no_errors() {
    for name in ["index", "glossaries"] {
        let parsed = log::parse(&read(name));
        assert_eq!(parsed.errors(), 0, "{name}: {:?}", parsed.diagnostics);
    }
}
