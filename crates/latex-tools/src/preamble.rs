//! Preamble of a foreign LaTeX document (Issue 6b): document class, body font
//! package, class size and citation style. Reads and patches the preamble only,
//! so comments and the body stay byte-identical.

use std::ops::Range;

use crate::Edit;
use crate::syntax::{Arg, args_from, command_name, line_range, trim_arg};
use crate::token::{self, TokenKind};

/// Curated pdfLaTeX font families: form label → TeX package (`None` = none,
/// i.e. Computer Modern).
pub const FONT_FAMILIES: &[(&str, Option<&str>)] = &[
    ("Latin Modern Roman", Some("lmodern")),
    ("Computer Modern", None),
    ("Times", Some("newtxtext")),
    ("Palatino", Some("newpxtext")),
    ("Libertinus Serif", Some("libertinus")),
    ("Charter", Some("XCharter")),
    ("Source Serif", Some("sourceserifpro")),
    ("Baskerville", Some("Baskervaldx")),
    ("EB Garamond", Some("ebgaramond")),
];

/// Obsolete/alternate packages still found in imported preambles.
const FONT_ALIASES: &[(&str, &str)] = &[
    ("mathptmx", "Times"),
    ("times", "Times"),
    ("mathpazo", "Palatino"),
    ("palatino", "Palatino"),
    ("libertine", "Libertinus Serif"),
    ("charter", "Charter"),
    ("baskervald", "Baskerville"),
];

/// biblatex styles offered for a foreign document.
pub const CITATION_STYLES: &[&str] = &["authoryear", "numeric", "alphabetic", "authortitle", "verbose"];

/// Labels of every curated pdfLaTeX font.
pub fn font_labels() -> Vec<String> {
    FONT_FAMILIES.iter().map(|(label, _)| (*label).to_string()).collect()
}

fn family(label: &str) -> Option<&'static (&'static str, Option<&'static str>)> {
    FONT_FAMILIES.iter().find(|(name, _)| *name == label)
}

fn font_label(package: &str) -> Option<&'static str> {
    if let Some((label, _)) = FONT_FAMILIES.iter().find(|(_, pkg)| *pkg == Some(package)) {
        return Some(label);
    }
    FONT_ALIASES.iter().find(|(pkg, _)| *pkg == package).map(|(_, label)| *label)
}

fn font_package(package: &str) -> bool {
    font_label(package).is_some()
}

/// `\documentclass{article}` → `article`.
pub fn document_class(text: &str) -> Option<String> {
    let sites = sites(text);
    let site = sites.iter().find(|s| s.name == "documentclass")?;
    let class = trim_arg(text, site.required.as_ref()?).trim();
    (!class.is_empty()).then(|| class.to_string())
}

/// Body size from the class options (`10pt|11pt|12pt`).
pub fn body_size(text: &str) -> Option<u32> {
    let sites = sites(text);
    let site = sites.iter().find(|s| s.name == "documentclass")?;
    let options = text[site.optional.clone()?].to_string();
    options.split(',').find_map(|item| item.trim().strip_suffix("pt")?.trim().parse().ok())
}

/// Body font label of the preamble.
///
/// `pdftex` documents use a known font package (`None` = none → Computer
/// Modern); Xe/LuaLaTeX documents use `\setmainfont`.
pub fn body_font(text: &str, pdftex: bool) -> Option<String> {
    if !pdftex {
        return main_font(text);
    }
    sites(text).iter().filter(|s| s.name == "usepackage").find_map(|s| {
        let packages = trim_arg(text, s.required.as_ref()?);
        packages.split(',').find_map(|pkg| font_label(pkg.trim()).map(str::to_string))
    })
}

/// `\setmainfont{Latin Modern Roman}` → `Latin Modern Roman`.
pub fn main_font(text: &str) -> Option<String> {
    let sites = sites(text);
    let site = sites.iter().find(|s| s.name == "setmainfont")?;
    let font = trim_arg(text, site.required.as_ref()?).trim();
    (!font.is_empty()).then(|| font.to_string())
}

/// Citation style from the biblatex `style=` option, else `\bibliographystyle`.
pub fn citation_style(text: &str) -> Option<String> {
    if let Some(options) = biblatex_options(text) {
        for item in options.split(',') {
            if let Some(value) = item.trim().strip_prefix("style=") {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    let sites = sites(text);
    let site = sites.iter().find(|s| s.name == "bibliographystyle")?;
    Some(trim_arg(text, site.required.as_ref()?).trim().to_string())
}

/// Swap the body font package (or `\setmainfont`); adds `T1` fontenc for
/// pdfLaTeX when missing.
pub fn set_body_font(text: &str, label: &str, pdftex: bool) -> Result<Vec<Edit>, String> {
    if !pdftex {
        return Ok(set_main_font(text, label));
    }
    let Some((_, package)) = family(label) else {
        return Err(format!("Unknown LaTeX font {label}"));
    };
    let mut edits = Vec::new();
    let mut sites = sites(text);
    sites.retain(|s| {
        s.name == "usepackage"
            && trim_arg(text, s.required.as_ref().expect("required")).split(',').any(|p| font_package(p.trim()))
    });
    let fontenc_missing = !has_package(text, "fontenc");
    if sites.is_empty() {
        let mut block = String::new();
        if fontenc_missing {
            block.push_str("\\usepackage[T1]{fontenc}\n");
        }
        if let Some(package) = package {
            block.push_str(&format!("\\usepackage{{{package}}}\n"));
        }
        if !block.is_empty() {
            edits.push(insert_after_documentclass(text, &block));
        }
        return Ok(edits);
    }
    for (index, site) in sites.iter().enumerate() {
        let span = command_span(text, site);
        if index == 0 {
            if let Some(package) = package {
                edits.push(Edit { range: span, text: format!("\\usepackage{{{package}}}") });
            } else {
                edits.push(Edit { range: span, text: String::new() });
            }
        } else {
            edits.push(Edit { range: span, text: String::new() });
        }
    }
    if fontenc_missing {
        edits.push(insert_after_documentclass(text, "\\usepackage[T1]{fontenc}\n"));
    }
    Ok(edits)
}

fn set_main_font(text: &str, label: &str) -> Vec<Edit> {
    let sites = sites(text);
    match sites.iter().find(|s| s.name == "setmainfont") {
        Some(site) => {
            vec![Edit { range: site.required.as_ref().expect("required").content.clone(), text: label.to_string() }]
        }
        None => vec![insert_after_documentclass(text, &format!("\\setmainfont{{{label}}}\n"))],
    }
}

/// Replace the class size option (`10pt|11pt|12pt`).
pub fn set_body_size(text: &str, size: u32) -> Vec<Edit> {
    let sites = sites(text);
    let Some(site) = sites.iter().find(|s| s.name == "documentclass") else { return Vec::new() };
    let value = format!("{size}pt");
    match (&site.optional, &site.required) {
        (Some(options), _) => {
            let mut items: Vec<String> =
                text[options.clone()].split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
            match items.iter_mut().find(|item| is_size(item)) {
                Some(item) => *item = value,
                None => items.insert(0, value),
            }
            vec![Edit { range: options.clone(), text: items.join(",") }]
        }
        (None, Some(required)) => {
            vec![Edit { range: required.whole.start..required.whole.start, text: format!("[{value}]") }]
        }
        _ => Vec::new(),
    }
}

/// Set the biblatex style; `\bibliographystyle` (BibTeX) stays read-only.
pub fn set_citation_style(text: &str, style: &str) -> Result<Vec<Edit>, String> {
    if !style.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("Unknown citation style {style}"));
    }
    let sites = sites(text);
    let Some(site) = sites.iter().find(|s| s.name == "usepackage" && biblatex(text, s)) else {
        if sites.iter().any(|s| s.name == "bibliographystyle") {
            return Err("The citation style comes from \\bibliographystyle; edit it in the source".into());
        }
        return Err("There is no biblatex setup to change the citation style".into());
    };
    let Some(options) = &site.optional else {
        return Ok(vec![Edit {
            range: site.required.as_ref().expect("required").whole.start
                ..site.required.as_ref().expect("required").whole.start,
            text: format!("[style={style}]"),
        }]);
    };
    let mut items: Vec<String> =
        text[options.clone()].split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
    let mut found = false;
    for item in &mut items {
        let key = item.split_once('=').map(|(k, _)| k.trim()).unwrap_or("");
        if key == "style" {
            *item = format!("style={style}");
            found = true;
            break;
        }
    }
    if !found {
        items.push(format!("style={style}"));
    }
    Ok(vec![Edit { range: options.clone(), text: items.join(",") }])
}

/// Remove the biblatex `style=` option again (Undo of a document that had none).
pub fn remove_citation_style(text: &str) -> Result<Vec<Edit>, String> {
    let sites = sites(text);
    let Some(site) = sites.iter().find(|s| s.name == "usepackage" && biblatex(text, s)) else {
        if sites.iter().any(|s| s.name == "bibliographystyle") {
            return Err("The citation style comes from \\bibliographystyle; edit it in the source".into());
        }
        return Err("There is no biblatex setup to change the citation style".into());
    };
    let Some(options) = &site.optional else { return Ok(Vec::new()) };
    let items: Vec<&str> = text[options.clone()].split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    let kept: Vec<&str> =
        items.iter().copied().filter(|item| item.split_once('=').map(|(k, _)| k.trim()) != Some("style")).collect();
    if kept.len() == items.len() {
        return Ok(Vec::new());
    }
    if kept.is_empty() {
        let start = options.start.saturating_sub(1);
        let end = options.end + 1;
        if text.as_bytes().get(start) == Some(&b'[') && text.as_bytes().get(options.end) == Some(&b']') {
            return Ok(vec![Edit { range: start..end, text: String::new() }]);
        }
    }
    Ok(vec![Edit { range: options.clone(), text: kept.join(",") }])
}

fn is_size(item: &str) -> bool {
    item.strip_suffix("pt").is_some_and(|n| n.parse::<u32>().is_ok())
}

fn biblatex(text: &str, site: &Site) -> bool {
    site.required.as_ref().is_some_and(|r| trim_arg(text, r).split(',').any(|p| p.trim() == "biblatex"))
}

fn biblatex_options(text: &str) -> Option<String> {
    let sites = sites(text);
    let site = sites.iter().find(|s| (s.name == "usepackage" || s.name == "RequirePackage") && biblatex(text, s))?;
    Some(text[site.optional.clone()?].to_string())
}

fn has_package(text: &str, package: &str) -> bool {
    sites(text).iter().any(|s| {
        (s.name == "usepackage" || s.name == "RequirePackage")
            && s.required.as_ref().is_some_and(|r| trim_arg(text, r).split(',').any(|p| p.trim() == package))
    })
}

/// Package names loaded with `\usepackage` or `\RequirePackage` (comments ignored).
pub fn packages(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for site in sites(text) {
        if site.name != "usepackage" && site.name != "RequirePackage" {
            continue;
        }
        let Some(required) = &site.required else { continue };
        for package in trim_arg(text, required).split(',') {
            let name = package.trim();
            if !name.is_empty() {
                out.push(name.to_string());
            }
        }
    }
    out
}

fn uses_command(text: &str, names: &[&str]) -> bool {
    let tokens = token::tokenize(text);
    tokens
        .iter()
        .enumerate()
        .any(|(i, token)| token.kind == TokenKind::ControlWord && names.contains(&command_name(text, &tokens, i)))
}

/// biblatex is loaded (directly or by a package) or the document adds a bib resource.
pub fn uses_biblatex(text: &str) -> bool {
    has_package(text, "biblatex") || uses_command(text, &["addbibresource"])
}

/// natbib is loaded or the preamble uses one of its cite commands.
pub fn uses_natbib(text: &str) -> bool {
    has_package(text, "natbib") || uses_command(text, &["citep", "citet", "citealp", "citeauthor", "citeyearpar"])
}

/// csquotes is loaded.
pub fn uses_csquotes(text: &str) -> bool {
    has_package(text, "csquotes")
}

/// A `\documentclass`/`\usepackage`/`\bibliographystyle`/`\setmainfont` command.
#[derive(Debug, Clone)]
struct Site {
    name: String,
    /// Content range of the optional argument.
    optional: Option<Range<usize>>,
    required: Option<Arg>,
    /// Whole command including its arguments.
    whole: Range<usize>,
    /// Line around it (including a trailing newline).
    line: Range<usize>,
}

fn sites(text: &str) -> Vec<Site> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if !matches!(name, "documentclass" | "usepackage" | "RequirePackage" | "setmainfont" | "bibliographystyle") {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 1);
        let optional = args.iter().find(|a| a.optional).map(|a| a.content.clone());
        let required = args.iter().find(|a| !a.optional).cloned();
        let end = args.last().map_or(token.range.end, |a| a.whole.end);
        out.push(Site {
            name: name.to_string(),
            optional,
            required,
            whole: token.range.start..end,
            line: line_range(text, token.range.start),
        });
    }
    out
}

/// Replace the whole line when the command sits alone on it (comments kept),
/// else only the command.
fn command_span(text: &str, site: &Site) -> Range<usize> {
    let line = &text[site.line.clone()];
    let before = &line[..site.whole.start - site.line.start];
    let after = &line[site.whole.end - site.line.start..];
    if before.trim().is_empty() && (after.trim().is_empty() || after.trim_start().starts_with('%')) {
        site.line.clone()
    } else {
        site.whole.clone()
    }
}

fn insert_after_documentclass(text: &str, block: &str) -> Edit {
    let sites = sites(text);
    if let Some(site) = sites.iter().find(|s| s.name == "documentclass") {
        return Edit { range: site.line.end..site.line.end, text: block.to_string() };
    }
    if let Some(at) = text.find("\\begin{document}") {
        return Edit { range: at..at, text: block.to_string() };
    }
    let prefix = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    Edit { range: text.len()..text.len(), text: format!("{prefix}{block}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apply_edits;

    fn demo() -> String {
        std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/demo/projects/sparse-vs-dense-retrieval/main.tex"
        ))
        .unwrap()
    }

    #[test]
    fn reads_class_font_size_and_style() {
        let text = demo();
        assert_eq!(document_class(&text).as_deref(), Some("article"));
        assert_eq!(body_size(&text), Some(11));
        assert_eq!(body_font(&text, true).as_deref(), Some("Latin Modern Roman"));
        assert_eq!(citation_style(&text).as_deref(), Some("numeric"));
        assert_eq!(body_font(&text.replace("\\usepackage{lmodern}", ""), true), None);
    }

    #[test]
    fn swaps_the_font_package_and_keeps_fontenc() {
        let text = demo();
        let out = apply_edits(&text, &set_body_font(&text, "Palatino", true).unwrap());
        assert!(out.contains("\\usepackage{newpxtext}"));
        assert!(!out.contains("\\usepackage{lmodern}"));
        assert_eq!(body_font(&out, true).as_deref(), Some("Palatino"));
        assert_eq!(out.matches("\\usepackage[T1]{fontenc}").count(), 1);
    }

    #[test]
    fn adds_fontenc_when_missing() {
        let text = "\\documentclass{article}\n\\usepackage{graphicx}\n\\begin{document}\n\\end{document}\n";
        let out = apply_edits(text, &set_body_font(text, "Charter", true).unwrap());
        assert!(out.contains("\\usepackage{XCharter}"));
        assert!(out.contains("\\usepackage[T1]{fontenc}"));
    }

    #[test]
    fn sets_the_class_size_in_place() {
        let text = demo();
        let out = apply_edits(&text, &set_body_size(&text, 12));
        assert!(out.contains("\\documentclass[12pt,a4paper]{article}"));
        assert_eq!(body_size(&out), Some(12));
    }

    #[test]
    fn sets_and_reads_the_biblatex_style() {
        let text = demo();
        let out = apply_edits(&text, &set_citation_style(&text, "authoryear").unwrap());
        assert!(out.contains("style=authoryear"));
        assert_eq!(citation_style(&out).as_deref(), Some("authoryear"));
    }

    #[test]
    fn removes_the_biblatex_style_option_again() {
        let bare = "\\documentclass{article}\n\\usepackage[backend=biber,sorting=none]{biblatex}\n";
        let with = apply_edits(bare, &set_citation_style(bare, "apa").unwrap());
        assert!(with.contains("style=apa"));
        let back = apply_edits(&with, &remove_citation_style(&with).unwrap());
        assert_eq!(back, bare);
        let only = "\\documentclass{article}\n\\usepackage[style=apa]{biblatex}\n";
        assert_eq!(
            apply_edits(only, &remove_citation_style(only).unwrap()),
            "\\documentclass{article}\n\\usepackage{biblatex}\n"
        );
    }

    #[test]
    fn bibliographystyle_is_read_but_read_only() {
        let text = "\\documentclass{article}\n\\begin{document}\n\\bibliographystyle{alpha}\n\\bibliography{refs}\n\\end{document}\n";
        assert_eq!(citation_style(text).as_deref(), Some("alpha"));
        assert!(set_citation_style(text, "numeric").is_err());
    }

    #[test]
    fn reads_the_bibliography_setup() {
        let biblatex = "\\documentclass{article}\n\\RequirePackage[backend=biber,style=apa]{biblatex}\n";
        assert!(uses_biblatex(biblatex));
        assert!(!uses_natbib(biblatex));
        assert!(!uses_csquotes(biblatex));
        let natbib =
            "\\documentclass{article}\n\\usepackage[round]{natbib}\n\\begin{document}\\citep{x}\\end{document}\n";
        assert!(!uses_biblatex(natbib));
        assert!(uses_natbib(natbib));
        let plain = "\\documentclass{article}\n\\begin{document}\\cite{x}\\end{document}\n";
        assert!(!uses_biblatex(plain) && !uses_natbib(plain));
        assert!(uses_csquotes("\\usepackage{csquotes}\n"));
        assert_eq!(
            packages("\\usepackage{graphicx,csquotes}\\RequirePackage{twthesis}"),
            ["graphicx", "csquotes", "twthesis"]
        );
    }

    #[test]
    fn setmainfont_reads_and_writes() {
        let text = "\\documentclass{article}\n\\usepackage{fontspec}\n\\setmainfont{Latin Modern Roman}\n\\begin{document}\n\\end{document}\n";
        assert_eq!(body_font(text, false).as_deref(), Some("Latin Modern Roman"));
        let out = apply_edits(text, &set_body_font(text, "Palatino", false).unwrap());
        assert!(out.contains("\\setmainfont{Palatino}"));
        assert_eq!(body_font(&out, false).as_deref(), Some("Palatino"));
    }
}
