//! `cargo xtask citation-examples` (Issue 11 §7): write the style picker's
//! examples from the real engines. Typst examples come from hayagriva (the
//! library Typst itself uses) with the same sources and sentences as §7 of the
//! issue file. Slice `latex` adds its engine to [`generate`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use hayagriva::archive::{ArchivedStyle, locales};
use hayagriva::citationberg::taxonomy::Locator;
use hayagriva::citationberg::{FontStyle, IndependentStyle, LocaleCode, Style};
use hayagriva::{
    BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, Library, LocatorPayload, SpecificLocator,
};
use serde::{Deserialize, Serialize};

/// The two sources of §7 (one author; three authors).
pub const SOURCES: &str = r#"
@book{khan2018,
  author    = {Khan, Rahim},
  title     = {On Office Letters},
  publisher = {UPL},
  address   = {Dhaka},
  year      = {2018},
}

@article{abernathy2020,
  author  = {Abernathy, M. and Ferraro, D. and Lind, J.},
  title   = {Paper trails in the modern office},
  journal = {Journal of Work History},
  volume  = {12},
  number  = {3},
  pages   = {441--462},
  year    = {2020},
}
"#;

/// The sentence quoted in §7's sample page.
pub const QUOTE: &str = "A letter from an office is never only a message. It is also a record of who was allowed to speak, in which order the facts were to be given, and what a clerk could promise without asking. The pattern outlives the people who use it.";

/// Where the picker reads the examples.
pub const EXAMPLES_PATH: &str = "ui/src/features/citations/styles/examples.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamplePart {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sup: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Examples {
    pub single: Vec<ExamplePart>,
    pub multi: Vec<ExamplePart>,
    pub quote: Vec<ExamplePart>,
    pub list: Vec<ExamplePart>,
    /// One-line example for the style row (`pattern¹` for note styles).
    pub row: Vec<ExamplePart>,
    /// The sample page (Issue 11 gate 2): sentences and references shown in the picker.
    pub page: PageExamples,
}

/// The sample page of one style: short text on top, references at the bottom,
/// footnotes under the references for note styles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageExamples {
    pub text: Vec<ExamplePart>,
    pub multi: Vec<ExamplePart>,
    pub quote: Vec<ExamplePart>,
    pub references: Vec<ReferenceExample>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub footnotes: Vec<Vec<ExamplePart>>,
}

/// One reference entry; numeric styles carry its label (`[1]`) separately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceExample {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub parts: Vec<ExamplePart>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Engines {
    pub typst: BTreeMap<String, Examples>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub latex: BTreeMap<String, Examples>,
}

impl Engines {
    /// The page mark covers only the page ("p. 4"), not the comma, space or bracket around it.
    fn with_exact_page_marks(mut self) -> Self {
        for ex in self.typst.values_mut().chain(self.latex.values_mut()) {
            let page = &mut ex.page;
            let lists = [&mut ex.single, &mut ex.multi, &mut ex.quote, &mut ex.list, &mut ex.row]
                .into_iter()
                .chain([&mut page.text, &mut page.multi, &mut page.quote])
                .chain(page.references.iter_mut().map(|r| &mut r.parts))
                .chain(page.footnotes.iter_mut());
            for parts in lists {
                *parts = std::mem::take(parts).into_iter().flat_map(exact_page_mark).collect();
            }
        }
        self
    }
}

fn exact_page_mark(part: ExamplePart) -> Vec<ExamplePart> {
    let inside = |c: char| c.is_alphanumeric();
    let (Some("page"), Some(from), Some(last)) =
        (part.part.as_deref(), part.text.find(inside), part.text.rfind(inside))
    else {
        return vec![part];
    };
    let to = last + part.text[last..].chars().next().map_or(0, char::len_utf8);
    [(&part.text[..from], None), (&part.text[from..to], part.part.clone()), (&part.text[to..], None)]
        .into_iter()
        .filter(|(text, _)| !text.is_empty())
        .map(|(text, mark)| ExamplePart { text: text.to_string(), part: mark, ..part.clone() })
        .collect()
}

/// Build the JSON string (pretty, trailing newline). `root` locates our MLA file.
/// Needs TeX (`TW_TEX_ROOT` or `lualatex`/`biber` on PATH) for the LaTeX examples.
pub fn generate(root: &Path) -> Result<String> {
    let Some(bin) = tex_bin() else { bail!("LaTeX examples need TeX: set TW_TEX_ROOT or install lualatex and biber") };
    let engines = Engines { typst: typst_examples(root)?, latex: latex_examples(&bin)? }.with_exact_page_marks();
    let mut out = serde_json::to_string_pretty(&engines)?;
    out.push('\n');
    Ok(out)
}

/// Typst-only JSON (no TeX needed; used by tests that do not run TeX).
#[cfg(test)]
fn generate_typst_only(root: &Path) -> Result<String> {
    let engines = Engines { typst: typst_examples(root)?, latex: BTreeMap::new() }.with_exact_page_marks();
    let mut out = serde_json::to_string_pretty(&engines)?;
    out.push('\n');
    Ok(out)
}

fn tex_bin() -> Option<PathBuf> {
    let arches =
        ["universal-darwin", "aarch64-apple-darwin", "x86_64-apple-darwin", "windows", "x86_64-linux", "aarch64-linux"];
    if let Ok(root) = std::env::var("TW_TEX_ROOT")
        && !root.is_empty()
    {
        for arch in arches {
            let dir = Path::new(&root).join("bin").join(arch);
            if tw_core::process::tool(&dir, "lualatex").is_file() && tw_core::process::tool(&dir, "biber").is_file() {
                return Some(dir);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .find(|d| tw_core::process::tool(d, "lualatex").is_file() && tw_core::process::tool(d, "biber").is_file())
}

fn latex_examples(bin: &Path) -> Result<BTreeMap<String, Examples>> {
    let mut out = BTreeMap::new();
    for style in tw_core::citation::styles().into_iter().filter(|s| s.biblatex.is_some()) {
        let biblatex = style.biblatex.as_ref().context("biblatex style")?;
        let examples = one_latex_style(bin, &biblatex.style, style.kind)?;
        out.insert(style.id, examples);
    }
    // Publisher template ACL: natbib plainnat, fixed by the template.
    out.insert("plainnat".into(), one_plainnat_style(bin)?);
    Ok(out)
}

/// ACL template example: natbib plainnat via pdflatex + bibtex, same sources and sentences.
fn one_plainnat_style(bin: &Path) -> Result<Examples> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("refs.bib"), SOURCES)?;
    let compile = |main: &str, pdf_pages: &Path| -> Result<()> {
        std::fs::write(dir.path().join("main.tex"), main)?;
        run_tool(bin, dir.path(), "pdflatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
        run_tool(bin, dir.path(), "bibtex", &["main"])?;
        run_tool(bin, dir.path(), "pdflatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
        run_tool(bin, dir.path(), "pdflatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
        std::fs::copy(dir.path().join("main.pdf"), pdf_pages)?;
        Ok(())
    };
    let preamble = r"\documentclass{article}\usepackage[paperwidth=100cm,paperheight=20cm,margin=1cm]{geometry}\pagestyle{empty}\usepackage[round]{natbib}\renewcommand{\refname}{}";
    let cites = format!(
        r#"{preamble}\begin{{document}}
\noindent XXSINGLEXX\citep[p. 4]{{khan2018}}XXENDXX
\newpage
\noindent XXMULTIXX\citep[p. 450]{{abernathy2020}}XXENDXX
\newpage
\noindent XXQUOTEXX“{QUOTE}” \citep[p. 4]{{khan2018}}XXENDXX
\newpage
\nocite{{khan2018,abernathy2020}}\bibliographystyle{{plainnat}}\bibliography{{refs}}
\end{{document}}
"#
    );
    let ref_doc = |key: &str| {
        format!(
            r#"{preamble}\begin{{document}}\nocite{{{key}}}\bibliographystyle{{plainnat}}\bibliography{{refs}}\end{{document}}"#
        )
    };
    let cites_pdf = dir.path().join("cites.pdf");
    compile(&cites, &cites_pdf)?;
    let khan_pdf = dir.path().join("khan.pdf");
    compile(&ref_doc("khan2018"), &khan_pdf)?;
    let aber_pdf = dir.path().join("aber.pdf");
    compile(&ref_doc("abernathy2020"), &aber_pdf)?;
    let pages = page_lines(&cites_pdf)?;
    let page = |i: usize| -> &[String] { pages.get(i).map(Vec::as_slice).unwrap_or(&[]) };
    let single_text = between(page(0), "XXSINGLEXX", "XXENDXX").context("plainnat single")?;
    let multi_text = between(page(1), "XXMULTIXX", "XXENDXX").context("plainnat multi")?;
    let quote_text = between(page(2), "XXQUOTEXX", "XXENDXX").context("plainnat quote")?;
    let khan_ref = styled_whole_pdf(&khan_pdf)?;
    let aber_ref = styled_whole_pdf(&aber_pdf)?;
    let single = citation_parts(&single_text, &["Khan"], "2018", "4", tw_core::citation::CitationKind::AuthorDate);
    let multi = citation_parts(&multi_text, &["Abernathy"], "2020", "450", tw_core::citation::CitationKind::AuthorDate);
    let prefix = format!("“{QUOTE}” ");
    let rest = quote_text.strip_prefix(&prefix).unwrap_or(&quote_text);
    let mut quote = vec![ExamplePart { text: prefix, part: None, italic: None, sup: None }];
    quote.extend(citation_parts(rest, &["Khan"], "2018", "4", tw_core::citation::CitationKind::AuthorDate));
    let khan_parts = reference_parts(&khan_ref, "On Office Letters", "2018");
    check_italics_from_pdf("khan reference", &khan_parts, &khan_ref)?;
    let aber_parts = reference_parts(&aber_ref, "Paper trails in the modern office", "2020");
    check_italics_from_pdf("abernathy reference", &aber_parts, &aber_ref)?;
    let list = khan_parts.clone();
    let (aber_label, aber_body) = split_label_parts(aber_parts);
    let (khan_label, khan_body) = split_label_parts(khan_parts);
    let references = vec![
        ReferenceExample { label: aber_label, parts: aber_body },
        ReferenceExample { label: khan_label, parts: khan_body },
    ];
    let (row, page) = sample_page(&single, &multi, references, Vec::new(), false);
    Ok(Examples { single, multi, quote, list, row, page })
}

fn run_tool(bin: &Path, dir: &Path, program: &str, args: &[&str]) -> Result<()> {
    let output = Command::new(tw_core::process::tool(bin, program))
        .args(args)
        .current_dir(dir)
        .env("PATH", tw_core::process::search_path(bin))
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("start {program}"))?;
    if !output.status.success() {
        let mut detail = String::new();
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stderr.trim().is_empty() {
            detail.push_str(stderr.trim());
            detail.push('\n');
        }
        if !stdout.trim().is_empty() {
            detail.push_str(stdout.trim());
            detail.push('\n');
        }
        let log = std::fs::read_to_string(dir.join("main.log")).unwrap_or_default();
        let tail: Vec<&str> = log.lines().rev().take(25).collect();
        for line in tail.into_iter().rev() {
            detail.push_str(line);
            detail.push('\n');
        }
        bail!("{program} failed in {}:\n{}", dir.display(), detail.trim_end());
    }
    Ok(())
}

fn page_lines(pdf: &Path) -> Result<Vec<Vec<String>>> {
    let info = pdf::PdfEngine::global().info(pdf)?;
    let mut pages = Vec::new();
    for index in 0..info.page_count {
        let layer = pdf::PdfEngine::global().text_layer(pdf, index)?;
        let lines: Vec<String> = layer
            .lines
            .into_iter()
            .map(|line| line.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
            .collect();
        pages.push(lines);
    }
    Ok(pages)
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").trim().to_string()
}

/// One character with the font style PDFium reported for it.
#[derive(Clone, Debug, Default)]
struct StyledText {
    text: String,
    italic: Vec<bool>,
}

impl StyledText {
    fn from_runs(runs: &[pdf::layout::StyleRun]) -> Self {
        let mut text = String::new();
        let mut italic = Vec::new();
        for run in runs {
            for c in run.text.chars() {
                text.push(c);
                italic.push(run.italic);
            }
        }
        Self { text, italic }
    }

    fn normalize(&self) -> Self {
        let mut text = String::new();
        let mut italic = Vec::new();
        let mut space = false;
        for (c, it) in self.text.chars().zip(self.italic.iter().copied()) {
            if c.is_whitespace() {
                if !text.is_empty() && !space {
                    text.push(' ');
                    italic.push(it);
                    space = true;
                }
            } else {
                text.push(c);
                italic.push(it);
                space = false;
            }
        }
        Self { text, italic }
    }

    fn char_at_byte(&self, byte: usize) -> usize {
        self.text[..byte].chars().count()
    }

    fn slice_bytes(&self, start: usize, end: usize) -> Self {
        let a = self.char_at_byte(start);
        let b = self.char_at_byte(end);
        let chars: Vec<char> = self.text.chars().collect();
        let text: String = chars[a..b].iter().collect();
        let italic = self.italic[a..b].to_vec();
        Self { text, italic }
    }
}

type StyledPage = Vec<Vec<pdf::layout::StyleRun>>;

fn styled_pages(pdf: &Path) -> Result<Vec<StyledPage>> {
    let info = pdf::PdfEngine::global().info(pdf)?;
    let mut pages = Vec::new();
    for index in 0..info.page_count {
        pages.push(pdf::PdfEngine::global().styled_lines(pdf, index)?);
    }
    Ok(pages)
}

fn flatten_styled(lines: &[Vec<pdf::layout::StyleRun>]) -> StyledText {
    let mut runs: Vec<pdf::layout::StyleRun> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            runs.push(pdf::layout::StyleRun { text: " ".into(), italic: false });
        }
        runs.extend(line.iter().cloned());
    }
    StyledText::from_runs(&runs).normalize()
}

fn styled_between(page: &[Vec<pdf::layout::StyleRun>], start: &str, end: &str) -> Option<StyledText> {
    let all = flatten_styled(page);
    let a = all.text.find(start)? + start.len();
    let b = all.text[a..].find(end)? + a;
    Some(all.slice_bytes(a, b).normalize())
}

fn styled_footnote_line(page: &[Vec<pdf::layout::StyleRun>], needle: &str) -> Option<StyledText> {
    page.iter()
        .map(|line| StyledText::from_runs(line).normalize())
        .find(|line| !line.text.contains("XX") && line.text.contains(needle))
}

fn styled_whole_pdf(pdf: &Path) -> Result<StyledText> {
    let pages = styled_pages(pdf)?;
    let mut lines = Vec::new();
    for page in &pages {
        lines.extend(page.iter().cloned());
    }
    Ok(flatten_styled(&lines))
}

fn push_styled(
    out: &mut Vec<ExamplePart>,
    styled: &StyledText,
    start: usize,
    end: usize,
    part: Option<&str>,
    sup: Option<bool>,
) {
    if start >= end {
        return;
    }
    let sub = styled.slice_bytes(start, end);
    let mut buf = String::new();
    let mut current: Option<bool> = None;
    let flush = |out: &mut Vec<ExamplePart>, buf: &mut String, italic: Option<bool>| {
        if !buf.is_empty() {
            let style = italic.filter(|it| *it).map(|_| true);
            push_part(out, buf, part, style, sup);
            buf.clear();
        }
    };
    for (c, it) in sub.text.chars().zip(sub.italic.iter().copied()) {
        if current != Some(it) {
            flush(out, &mut buf, current);
            current = Some(it);
        }
        buf.push(c);
    }
    flush(out, &mut buf, current);
}

/// Move a full stop after a final initial into the `who` part (`Lind, J` + `.` -> `Lind, J.`).
fn absorb_initial_period(parts: &mut Vec<ExamplePart>) {
    let mut i = 0;
    while i + 1 < parts.len() {
        if parts[i].part.as_deref() == Some("who") {
            let ends_initial = parts[i]
                .text
                .rsplit_once(", ")
                .is_some_and(|(_, last)| last.chars().count() == 1 && last.chars().all(|c| c.is_ascii_uppercase()));
            if ends_initial && parts[i + 1].text.starts_with('.') {
                parts[i].text.push('.');
                parts[i + 1].text.remove(0);
                if parts[i + 1].text.is_empty() {
                    parts.remove(i + 1);
                }
            }
        }
        i += 1;
    }
}

/// The italic flag of every letter/digit must come from the PDF font, not from
/// a title list; punctuation between italic words may be joined into the phrase.
fn check_italics_from_pdf(what: &str, parts: &[ExamplePart], styled: &StyledText) -> Result<()> {
    let from_parts: Vec<(char, bool)> = parts
        .iter()
        .flat_map(|p| p.text.chars().filter(|c| c.is_alphanumeric()).map(move |c| (c, p.italic == Some(true))))
        .collect();
    let from_pdf: Vec<(char, bool)> =
        styled.text.chars().zip(styled.italic.iter().copied()).filter(|(c, _)| c.is_alphanumeric()).collect();
    if from_parts != from_pdf {
        bail!("{what}: italic markup does not match the PDF font data");
    }
    Ok(())
}

/// Finish a styled run list: absorb an initial's full stop, join punctuation
/// between two italic runs (APA's journal name, comma, volume), mark titles and
/// merge equal neighbours.
fn finalize_styled_parts(mut parts: Vec<ExamplePart>, mark_titles: bool) -> Vec<ExamplePart> {
    absorb_initial_period(&mut parts);
    for i in 1..parts.len().saturating_sub(1) {
        let between_italic = parts[i - 1].italic == Some(true)
            && parts[i + 1].italic == Some(true)
            && parts[i].italic != Some(true)
            && parts[i].part.is_none()
            && parts[i].sup.is_none()
            && !parts[i].text.is_empty()
            && parts[i].text.chars().all(|c| !c.is_alphanumeric());
        if between_italic {
            parts[i].italic = Some(true);
        }
    }
    if mark_titles {
        for part in &mut parts {
            if part.part.is_none() && part.italic == Some(true) {
                part.part = Some("title".into());
            }
        }
    }
    let mut out = Vec::new();
    for part in parts {
        push_part(&mut out, &part.text, part.part.as_deref(), part.italic, part.sup);
    }
    out
}

fn between(lines: &[String], start: &str, end: &str) -> Option<String> {
    let all = lines.join(" ");
    let a = all.find(start)? + start.len();
    let b = all[a..].find(end)? + a;
    Some(clean(&all[a..b]))
}

fn one_latex_style(bin: &Path, biblatex: &str, kind: tw_core::citation::CitationKind) -> Result<Examples> {
    use tw_core::citation::CitationKind::*;
    let notes = kind == Notes;
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("refs.bib"), SOURCES)?;
    let cite = r"\autocite";
    let bib = if biblatex == "chicago-authordate" {
        r"\usepackage[backend=biber,authordate]{biblatex-chicago}".to_string()
    } else if biblatex == "chicago-notes" {
        r"\usepackage[backend=biber,notes]{biblatex-chicago}".to_string()
    } else {
        let sorting = if matches!(biblatex, "ieee" | "numeric") { "none" } else { "nyt" };
        format!(r"\usepackage[backend=biber,style={biblatex},sorting={sorting}]{{biblatex}}")
    };
    let preamble = format!(
        r"\documentclass{{article}}\usepackage[paperwidth=100cm,paperheight=20cm,margin=1cm]{{geometry}}\pagestyle{{empty}}{bib}\addbibresource{{refs.bib}}\begin{{document}}"
    );
    let reset1 = if notes { r"\setcounter{footnote}{1}" } else { "" };
    let reset2 = if notes { r"\setcounter{footnote}{2}" } else { "" };
    let main = format!(
        r#"{preamble}
\noindent XXSINGLEXX{cite}[4]{{khan2018}}XXENDXX
\newpage
{reset1}\noindent XXMULTIXX{cite}[450]{{abernathy2020}}XXENDXX
\newpage
{reset2}\noindent XXQUOTEXX“{QUOTE}” {cite}[4]{{khan2018}}XXENDXX
\newpage
\begin{{refsection}}\nocite{{khan2018}}\noindent XXREFKXX\printbibliography[heading=none]XXENDXX\end{{refsection}}
\newpage
\begin{{refsection}}\nocite{{abernathy2020}}\noindent XXREFAXX\printbibliography[heading=none]XXENDXX\end{{refsection}}
\end{{document}}
"#
    );
    std::fs::write(dir.path().join("main.tex"), main)?;
    run_tool(bin, dir.path(), "lualatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
    run_tool(bin, dir.path(), "biber", &["main"])?;
    run_tool(bin, dir.path(), "lualatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
    run_tool(bin, dir.path(), "lualatex", &["-interaction=nonstopmode", "-no-shell-escape", "main.tex"])?;
    let pdf_path = dir.path().join("main.pdf");
    let pages = page_lines(&pdf_path)?;
    let styled = styled_pages(&pdf_path)?;
    let page = |i: usize| -> &[String] { pages.get(i).map(Vec::as_slice).unwrap_or(&[]) };
    let spage = |i: usize| -> &[Vec<pdf::layout::StyleRun>] { styled.get(i).map(Vec::as_slice).unwrap_or(&[]) };

    let single_text = between(page(0), "XXSINGLEXX", "XXENDXX").context("single citation marker")?;
    let multi_text = between(page(1), "XXMULTIXX", "XXENDXX").context("multi citation marker")?;
    let quote_text = between(page(2), "XXQUOTEXX", "XXENDXX").context("quote citation marker")?;
    let khan_ref = styled_between(spage(3), "XXREFKXX", "XXENDXX").context("khan reference marker")?;
    let aber_ref = styled_between(spage(4), "XXREFAXX", "XXENDXX").context("abernathy reference marker")?;

    let single = if notes {
        let line = styled_footnote_line(spage(0), "Khan").context("single footnote")?;
        let parts = notes_citation_parts(&line);
        check_italics_from_pdf("single footnote", &parts, &line)?;
        parts
    } else {
        citation_parts(&single_text, &["Khan"], "2018", "4", kind)
    };
    let multi = if notes {
        let line = styled_footnote_line(spage(1), "Abernathy").context("multi footnote")?;
        let parts = notes_citation_parts(&line);
        check_italics_from_pdf("multi footnote", &parts, &line)?;
        parts
    } else {
        citation_parts(&multi_text, &["Abernathy"], "2020", "450", kind)
    };
    let quote = if notes {
        let prefix = format!("“{QUOTE}” ");
        let rest = quote_text.strip_prefix(&prefix).unwrap_or(&quote_text);
        let mut parts = vec![ExamplePart { text: prefix, part: None, italic: None, sup: None }];
        let mark: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
        if !mark.is_empty() {
            parts.push(ExamplePart { text: mark, part: None, italic: None, sup: Some(true) });
        }
        parts
    } else {
        let prefix = format!("“{QUOTE}” ");
        let rest = quote_text.strip_prefix(&prefix).unwrap_or(&quote_text);
        let mut parts = vec![ExamplePart { text: prefix, part: None, italic: None, sup: None }];
        parts.extend(citation_parts(rest, &["Khan"], "2018", "4", kind));
        parts
    };
    let khan_parts = reference_parts(&khan_ref, "On Office Letters", "2018");
    check_italics_from_pdf("khan reference", &khan_parts, &khan_ref)?;
    let aber_parts = reference_parts(&aber_ref, "Paper trails in the modern office", "2020");
    check_italics_from_pdf("abernathy reference", &aber_parts, &aber_ref)?;
    let list = khan_parts.clone();
    let (khan_label, khan_body) = split_label_parts(khan_parts);
    let (aber_label, aber_body) = split_label_parts(aber_parts);
    let references: Vec<ReferenceExample> = if matches!(kind, Numeric) {
        vec![
            ReferenceExample { label: khan_label.or_else(|| Some("[1]".into())), parts: khan_body },
            ReferenceExample { label: Some("[2]".into()), parts: aber_body },
        ]
    } else {
        vec![
            ReferenceExample { label: aber_label, parts: aber_body },
            ReferenceExample { label: khan_label, parts: khan_body },
        ]
    };
    let mut footnotes = Vec::new();
    if notes {
        let third_line = styled_footnote_line(spage(2), "Khan").context("third footnote")?;
        let third = notes_citation_parts(&third_line);
        check_italics_from_pdf("third footnote", &third, &third_line)?;
        footnotes = vec![single.clone(), multi.clone(), third];
    }
    let (row, page) = sample_page(&single, &multi, references, footnotes, notes);
    Ok(Examples { single, multi, quote, list, row, page })
}

/// Shared generated sample page (same sentences as the Typst examples).
fn sample_page(
    single: &[ExamplePart],
    multi: &[ExamplePart],
    references: Vec<ReferenceExample>,
    footnotes: Vec<Vec<ExamplePart>>,
    notes: bool,
) -> (Vec<ExamplePart>, PageExamples) {
    let plain = |text: &str| ExamplePart { text: text.into(), part: None, italic: None, sup: None };
    let marker = |n: u32| ExamplePart { text: n.to_string(), part: None, italic: None, sup: Some(true) };
    let row = if notes { vec![plain("pattern"), marker(1)] } else { single.to_vec() };
    let page = if notes {
        PageExamples {
            text: vec![plain("Text citations look like this."), marker(1)],
            multi: vec![plain("With two or more authors they look like this."), marker(2)],
            quote: vec![plain("A long quote is set apart, with its citation at the end."), marker(3)],
            references,
            footnotes,
        }
    } else {
        let sentence = |prefix: &str, citation: &[ExamplePart], suffix: &str| {
            let mut out = vec![plain(prefix)];
            out.extend(citation.iter().cloned());
            out.push(plain(suffix));
            out
        };
        PageExamples {
            text: sentence("Text citations look like this ", single, "."),
            multi: sentence("With two or more authors they look like this ", multi, "."),
            quote: sentence("A long quote is set apart, with its citation at the end. ", single, ""),
            references,
            footnotes: Vec::new(),
        }
    };
    (row, page)
}

fn push_part(out: &mut Vec<ExamplePart>, text: &str, part: Option<&str>, italic: Option<bool>, sup: Option<bool>) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.part == part.map(str::to_string)
        && last.italic == italic
        && last.sup == sup
    {
        last.text.push_str(text);
        return;
    }
    out.push(ExamplePart { text: text.to_string(), part: part.map(str::to_string), italic, sup });
}

fn page_span(text: &str, page: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(rel) = text[from..].find(page) {
        let at = from + rel;
        from = at + page.len();
        let before = &text[..at];
        if before.ends_with("2018") || before.ends_with("2020") || before.ends_with("2019") {
            continue;
        }
        if at > 0 && before.chars().last().is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let mut start = at;
        let mut prefix = 0;
        if text[..at].ends_with("p. ") {
            prefix = 3;
        } else if text[..at].ends_with("pp. ") {
            prefix = 4;
        }
        let with_label = at - prefix;
        let before_label = &text[..with_label];
        if before_label.ends_with(", ") {
            start = with_label - 2;
        } else if before_label.ends_with(' ') {
            start = with_label - 1;
        }
        return Some((start, at + page.len()));
    }
    None
}

fn mark_page_token(parts: &mut Vec<ExamplePart>, page: &str) {
    let token = format!("p. {page}");
    let mut out = Vec::new();
    for part in parts.drain(..) {
        if part.part.is_none()
            && let Some(at) = part.text.find(&token)
        {
            push_part(&mut out, &part.text[..at], None, part.italic, part.sup);
            push_part(&mut out, &part.text[at..at + token.len()], Some("page"), part.italic, part.sup);
            push_part(&mut out, &part.text[at + token.len()..], None, part.italic, part.sup);
        } else {
            out.push(part);
        }
    }
    *parts = out;
}

fn citation_parts(
    text: &str,
    families: &[&str],
    year: &str,
    page: &str,
    kind: tw_core::citation::CitationKind,
) -> Vec<ExamplePart> {
    use tw_core::citation::CitationKind::*;
    let mut out = Vec::new();
    if matches!(kind, Numeric | Label) && text.trim_start().starts_with('[') {
        let token = format!("p. {page}");
        if let Some(at) = text.find(&token) {
            push_part(&mut out, &text[..at], None, None, None);
            push_part(&mut out, &text[at..at + token.len()], Some("page"), None, None);
            push_part(&mut out, &text[at + token.len()..], None, None, None);
        } else {
            push_part(&mut out, text, None, None, None);
        }
        return out;
    }
    let page_range = page_span(text, page);
    let year_at = if year.is_empty() { None } else { text.find(year) };
    let who = families.iter().filter_map(|f| text.find(f)).min();
    let (Some(who_start), Some((page_start, _))) = (who, page_range) else {
        push_part(&mut out, text, None, None, None);
        return out;
    };
    let who_end = year_at.filter(|y| *y > who_start).unwrap_or(page_start);
    let mut who_trim = &text[who_start..who_end];
    while who_trim.ends_with([' ', ',']) {
        who_trim = &who_trim[..who_trim.len() - 1];
    }
    let who_end = who_start + who_trim.len();
    push_part(&mut out, &text[..who_start], None, None, None);
    push_part(&mut out, &text[who_start..who_end], Some("who"), None, None);
    let between_end = if let Some(y) = year_at.filter(|y| *y >= who_end && *y < page_start) {
        push_part(&mut out, &text[who_end..y], None, None, None);
        push_part(&mut out, &text[y..y + year.len()], Some("year"), None, None);
        y + year.len()
    } else {
        who_end
    };
    push_part(&mut out, &text[between_end..page_start], None, None, None);
    push_part(&mut out, &text[page_start..], Some("page"), None, None);
    out
}

fn notes_citation_parts(styled: &StyledText) -> Vec<ExamplePart> {
    let mut out = Vec::new();
    let line = styled.normalize();
    let text = &line.text;
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let digits_end: usize = text.chars().take(digits).map(char::len_utf8).sum();
    let mut body_start = if digits > 0 {
        push_part(&mut out, &text[..digits_end], None, None, Some(true));
        push_part(&mut out, " ", None, None, None);
        digits_end
    } else {
        0
    };
    while let Some(c) = text[body_start..].chars().next() {
        if c.is_whitespace() || c == '.' {
            body_start += c.len_utf8();
        } else {
            break;
        }
    }
    let body = &text[body_start..];
    let who_end = body.find(", ").unwrap_or(body.len());
    let who_end = body_start + who_end;
    push_styled(&mut out, &line, body_start, who_end, Some("who"), None);
    push_tagged_tail(&mut out, &line, who_end);
    finalize_styled_parts(out, false)
}

fn push_tagged_tail(out: &mut Vec<ExamplePart>, styled: &StyledText, start: usize) {
    let rest = styled.slice_bytes(start, styled.text.len());
    let year_at = ["2018", "2020"].iter().filter_map(|y| rest.text.find(y)).min();
    if let Some(at) = year_at {
        let year = &rest.text[at..at + 4];
        push_styled(out, styled, start, start + at, None, None);
        push_styled(out, styled, start + at, start + at + year.len(), Some("year"), None);
        push_styled(out, styled, start + at + year.len(), styled.text.len(), Some("page"), None);
    } else {
        push_styled(out, styled, start, styled.text.len(), None, None);
    }
}

/// One reference entry's parts with who/year marked and italics read from the PDF;
/// a leading `[1]`/`[AFL20]` stays unmarked for `split_label_parts`.
fn reference_parts(styled: &StyledText, title: &str, year: &str) -> Vec<ExamplePart> {
    let line = styled.normalize();
    let text = &line.text;
    let mut out = Vec::new();
    let mut body_start = 0;
    if text.starts_with('[')
        && let Some(close) = text.find(']')
        && text[close + 1..].starts_with(' ')
    {
        push_styled(&mut out, &line, 0, close + 1, None, None);
        body_start = close + 1;
    }
    let title_at = find_ci(&text[body_start..], title).map(|at| body_start + at);
    let year_at = text[body_start..].find(year).map(|at| body_start + at);
    let first_field = match (title_at, year_at) {
        (Some(t), Some(y)) => t.min(y),
        (Some(t), None) => t,
        (None, Some(y)) => y,
        (None, None) => text.len(),
    };
    let head = &text[body_start..first_field];
    let who = head.trim_end_matches([' ', ',', '.', '(', '“', '”', '"', ';', ':']);
    if !who.is_empty() {
        let who_end = body_start + who.len();
        push_styled(&mut out, &line, body_start, who_end, Some("who"), None);
        push_styled(&mut out, &line, who_end, first_field, None, None);
    } else {
        push_styled(&mut out, &line, body_start, first_field, None, None);
    }
    let mut cursor = first_field;
    if let Some(y) = year_at.filter(|y| *y >= first_field) {
        push_styled(&mut out, &line, cursor, y, None, None);
        push_styled(&mut out, &line, y, y + year.len(), Some("year"), None);
        cursor = y + year.len();
    }
    push_styled(&mut out, &line, cursor, text.len(), None, None);
    finalize_styled_parts(out, true)
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    let lower = haystack.to_lowercase();
    let n = needle.to_lowercase();
    lower.find(&n)
}

fn typst_examples(root: &Path) -> Result<BTreeMap<String, Examples>> {
    let library: Library = hayagriva::io::from_biblatex_str(SOURCES)
        .map_err(|e| anyhow::anyhow!("{e:?}"))
        .context("parse the example sources")?;
    let mut out = BTreeMap::new();
    for style in tw_core::citation::styles() {
        let Some(typst_name) = style.typst_name.as_deref() else { continue };
        let independent: IndependentStyle = if style.id == "mla" {
            let text = std::fs::read_to_string(root.join("crates/templates/resources/mla.csl"))?;
            IndependentStyle::from_xml(&text).map_err(|e| anyhow::anyhow!("mla.csl: {e}"))?
        } else {
            match ArchivedStyle::by_name(typst_name).map(ArchivedStyle::get) {
                Some(Style::Independent(s)) => s,
                Some(_) => bail!("style {typst_name} is not an independent style"),
                None => bail!("unknown citation style {typst_name}"),
            }
        };
        out.insert(style.id.clone(), one_style(&library, &independent, style.id == "chicago-notes", style.kind)?);
    }
    Ok(out)
}

fn one_style(
    library: &Library,
    style: &IndependentStyle,
    notes: bool,
    kind: tw_core::citation::CitationKind,
) -> Result<Examples> {
    let locale_files = locales();
    let locale = LocaleCode("en".into());
    let khan = library.get("khan2018").context("khan2018 source")?;
    let abernathy = library.get("abernathy2020").context("abernathy2020 source")?;
    let loc = |page: &'static str| SpecificLocator(Locator::Page, LocatorPayload::Str(page));

    let mut driver = BibliographyDriver::new();
    let khan_cite = CitationRequest::new(
        vec![CitationItem::with_locator(khan, Some(loc("4")))],
        style,
        Some(locale.clone()),
        &locale_files,
        notes.then_some(1),
    );
    let abernathy_cite = CitationRequest::new(
        vec![CitationItem::with_locator(abernathy, Some(loc("450")))],
        style,
        Some(locale.clone()),
        &locale_files,
        notes.then_some(2),
    );
    driver.citation(khan_cite);
    driver.citation(abernathy_cite);
    if notes {
        let again = CitationRequest::new(
            vec![CitationItem::with_locator(khan, Some(loc("4")))],
            style,
            Some(locale.clone()),
            &locale_files,
            Some(3),
        );
        driver.citation(again);
    }
    let rendered =
        driver.finish(BibliographyRequest { style, locale: Some(locale.clone()), locale_files: &locale_files });

    let citation_parts = |index: usize| -> Result<Vec<ExamplePart>> {
        let c = rendered.citations.get(index).context("rendered citation")?;
        let mut parts = Vec::new();
        if notes && let Some(n) = c.note_number {
            parts.push(ExamplePart { text: n.to_string(), part: None, italic: None, sup: Some(true) });
            parts.push(ExamplePart { text: " ".into(), part: None, italic: None, sup: None });
        }
        let mut walker = Walker { parts: Vec::new(), in_who: false, in_year: false };
        walker.walk_children(&c.citation, false, false);
        parts.extend(walker.parts);
        Ok(parts)
    };

    // Page locator structure: tag the label + value that belong to the locator
    // (hayagriva exposes no locator meta, so compare the known locator value).
    let tag_page = |parts: &mut Vec<ExamplePart>, page: &str| {
        let mut hit = false;
        for p in parts.iter_mut() {
            if p.part.is_none() && !p.text.trim().is_empty() && p.text.contains(page) {
                p.part = Some("page".into());
                hit = true;
            } else if p.part.is_none() && is_page_label(p.text.trim()) {
                p.part = Some("page".into());
            }
        }
        let _ = hit;
    };

    let mut single = citation_parts(0)?;
    if kind == tw_core::citation::CitationKind::Numeric {
        mark_page_token(&mut single, "4");
    } else {
        tag_page(&mut single, "4");
    }
    let mut multi = citation_parts(1)?;
    if kind == tw_core::citation::CitationKind::Numeric {
        mark_page_token(&mut multi, "450");
    } else {
        tag_page(&mut multi, "450");
    }

    // Quote: the sentence of §7 followed by the in-text citation. For note
    // styles the in-text form is just the footnote mark.
    let mut quote = vec![ExamplePart { text: format!("“{QUOTE}” "), part: None, italic: None, sup: None }];
    if notes {
        quote.push(ExamplePart { text: "1".into(), part: None, italic: None, sup: Some(true) });
    } else {
        quote.extend(single.clone());
    }

    // The list at the end (§7): the single-author entry.
    let bib = rendered.bibliography.context("rendered bibliography")?;
    let item = bib.items.iter().find(|i| i.key == "khan2018").context("khan2018 bibliography item")?;
    let list = item_parts(item);
    let references: Vec<ReferenceExample> = bib
        .items
        .iter()
        .map(|i| {
            let (label, parts) = split_label_parts(item_parts(i));
            ReferenceExample { label, parts }
        })
        .collect();

    let plain = |text: &str| ExamplePart { text: text.into(), part: None, italic: None, sup: None };
    let marker = |n: u32| ExamplePart { text: n.to_string(), part: None, italic: None, sup: Some(true) };
    let row = if notes { vec![plain("pattern"), marker(1)] } else { single.clone() };
    let page = if notes {
        PageExamples {
            text: vec![plain("Text citations look like this."), marker(1)],
            multi: vec![plain("With two or more authors they look like this."), marker(2)],
            quote: vec![plain("A long quote is set apart, with its citation at the end."), marker(3)],
            references,
            footnotes: vec![citation_parts(0)?, citation_parts(1)?, citation_parts(2)?],
        }
    } else {
        let sentence = |prefix: &str, citation: &[ExamplePart], suffix: &str| {
            let mut out = vec![plain(prefix)];
            out.extend(citation.iter().cloned());
            out.push(plain(suffix));
            out
        };
        PageExamples {
            text: sentence("Text citations look like this ", &single, "."),
            multi: sentence("With two or more authors they look like this ", &multi, "."),
            quote: sentence("A long quote is set apart, with its citation at the end. ", &single, ""),
            references,
            footnotes: Vec::new(),
        }
    };

    Ok(Examples { single, multi, quote, list, row, page })
}

/// Reference parts of one bibliography item, with italics marked as titles.
fn item_parts(item: &hayagriva::BibliographyItem) -> Vec<ExamplePart> {
    let mut parts = Vec::new();
    if let Some(first) = &item.first_field {
        let mut w = Walker { parts: Vec::new(), in_who: false, in_year: false };
        w.walk_child(first, false, false);
        parts.extend(w.parts);
        if !item.content.is_empty() {
            parts.push(ExamplePart { text: " ".into(), part: None, italic: None, sup: None });
        }
    }
    let mut w = Walker { parts: Vec::new(), in_who: false, in_year: false };
    w.walk_children(&item.content, false, false);
    parts.extend(w.parts);
    // hayagriva marks names and dates; italic runs are titles (or container titles).
    for p in &mut parts {
        if p.italic == Some(true) && p.part.is_none() {
            p.part = Some("title".into());
        }
    }
    absorb_initial_period(&mut parts);
    parts
}

/// Split a leading numeric label (`[1]`) off a reference entry.
fn split_label_parts(parts: Vec<ExamplePart>) -> (Option<String>, Vec<ExamplePart>) {
    let text: String = parts.iter().map(|p| p.text.as_str()).collect();
    let Some(rest) = text.strip_prefix('[') else { return (None, parts) };
    let Some(pos) = rest.find(']') else { return (None, parts) };
    let inside = &rest[..pos];
    if inside.is_empty() || inside.chars().any(char::is_whitespace) {
        return (None, parts);
    }
    let cut = pos + 2;
    let mut consumed = 0usize;
    let mut out = Vec::new();
    for p in parts {
        if consumed >= cut {
            out.push(p);
            continue;
        }
        let take = (cut - consumed).min(p.text.len());
        consumed += take;
        if take < p.text.len() {
            out.push(ExamplePart { text: p.text[take..].to_string(), ..p });
        }
    }
    if let Some(first) = out.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    (Some(format!("[{inside}]")), out)
}

fn is_page_label(s: &str) -> bool {
    matches!(s, "p." | "pp." | "S." | "p" | "pp")
}

struct Walker {
    parts: Vec<ExamplePart>,
    in_who: bool,
    in_year: bool,
}

impl Walker {
    fn walk_children(&mut self, children: &hayagriva::ElemChildren, in_who: bool, in_year: bool) {
        let who = in_who || self.in_who;
        let year = in_year || self.in_year;
        for child in &children.0 {
            self.walk_child(child, who, year);
        }
    }

    fn walk_child(&mut self, child: &hayagriva::ElemChild, in_who: bool, in_year: bool) {
        use hayagriva::ElemChild;
        use hayagriva::citationberg::VerticalAlign;
        match child {
            ElemChild::Text(t) => {
                if t.text.is_empty() {
                    return;
                }
                let part = if in_who {
                    Some("who")
                } else if in_year {
                    Some("year")
                } else {
                    None
                };
                let italic = (t.formatting.font_style == FontStyle::Italic).then_some(true);
                let sup = (t.formatting.vertical_align == VerticalAlign::Sup).then_some(true);
                self.push(ExamplePart { text: t.text.clone(), part: part.map(str::to_string), italic, sup });
            }
            ElemChild::Markup(m) => self.push(ExamplePart { text: m.clone(), part: None, italic: None, sup: None }),
            ElemChild::Link { text, .. } => {
                if text.text.is_empty() {
                    return;
                }
                let part = if in_who {
                    Some("who")
                } else if in_year {
                    Some("year")
                } else {
                    None
                };
                let italic = (text.formatting.font_style == FontStyle::Italic).then_some(true);
                let sup = (text.formatting.vertical_align == VerticalAlign::Sup).then_some(true);
                self.push(ExamplePart { text: text.text.clone(), part: part.map(str::to_string), italic, sup });
            }
            ElemChild::Elem(e) => {
                use hayagriva::ElemMeta;
                if std::env::var_os("TW_EXAMPLES_DEBUG").is_some() {
                    eprintln!("elem meta={:?} display={:?} ({})", e.meta, e.display, e);
                }
                let next_who = in_who || matches!(e.meta, Some(ElemMeta::Names(_)) | Some(ElemMeta::Name(_, _)));
                let next_year = in_year || matches!(e.meta, Some(ElemMeta::Date));
                self.walk_children(&e.children, next_who, next_year);
            }
            ElemChild::Transparent { .. } => {}
        }
    }

    fn push(&mut self, part: ExamplePart) {
        if let Some(last) = self.parts.last_mut()
            && last.part == part.part
            && last.italic == part.italic
            && last.sup == part.sup
        {
            last.text.push_str(&part.text);
            return;
        }
        self.parts.push(part);
    }
}

pub fn run(root: &Path) -> Result<()> {
    if tex_bin().is_none() {
        eprintln!("skipping: LaTeX citation examples need TeX (set TW_TEX_ROOT or install lualatex and biber)");
        return Ok(());
    }
    let json = generate(root)?;
    let path = root.join(EXAMPLES_PATH);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, json)?;
    println!("wrote {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn examples_are_up_to_date() {
        if tex_bin().is_none() {
            eprintln!("skipping LaTeX citation examples: no TeX (set TW_TEX_ROOT or install lualatex and biber)");
            return;
        }
        let generated = generate(&root()).unwrap();
        let on_disk = std::fs::read_to_string(root().join(EXAMPLES_PATH)).unwrap_or_default();
        assert_eq!(on_disk, generated, "run `cargo xtask citation-examples`");
        let engines: Engines = serde_json::from_str(&generated).unwrap();
        let latex = &engines.latex;
        assert_eq!(
            latex.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "alphabetic",
                "apa",
                "authoryear",
                "chicago-author-date",
                "chicago-notes",
                "ieee",
                "mla",
                "numeric",
                "plainnat"
            ]
        );
        let text = |style: &str, key: &str| -> String {
            let parts = match key {
                "single" => &latex[style].single,
                "multi" => &latex[style].multi,
                "quote" => &latex[style].quote,
                "list" => &latex[style].list,
                _ => panic!("unknown example {key}"),
            };
            parts.iter().map(|p| p.text.as_str()).collect()
        };
        let italic_runs = |parts: &[ExamplePart]| -> Vec<String> {
            parts.iter().filter(|p| p.italic == Some(true)).map(|p| p.text.clone()).collect::<Vec<_>>()
        };
        assert_eq!(text("apa", "single"), "(Khan, 2018, p. 4)");
        assert_eq!(text("ieee", "single"), "[1, p. 4]");
        assert_eq!(text("ieee", "multi"), "[2, p. 450]");
        assert_eq!(text("chicago-author-date", "single"), "(Khan 2018, 4)");
        assert_eq!(text("mla", "single"), "(Khan 4)");
        assert_eq!(text("authoryear", "single"), "(Khan 2018, p. 4)");
        assert_eq!(text("numeric", "multi"), "[2, p. 450]");
        assert!(text("alphabetic", "single").starts_with("[Kha18"));
        assert!(text("chicago-notes", "single").starts_with("1 Rahim Khan, "), "{}", text("chicago-notes", "single"));
        assert!(text("ieee", "list").starts_with("[1] R. Khan"));
        assert!(text("apa", "list").contains("On office letters"));
        // Every LaTeX style has its own sample page, never only a Typst example.
        // Italics come from the PDF font data: the article title upright, the
        // journal/volume or book title italic; never a guess from a title list.
        for (id, ex) in latex {
            assert!(!ex.row.is_empty(), "{id}: row example missing");
            assert!(!ex.single.is_empty(), "{id}: single citation missing");
            assert!(!ex.page.text.is_empty(), "{id}: page text missing");
            assert!(!ex.page.multi.is_empty(), "{id}: page multi missing");
            assert!(!ex.page.quote.is_empty(), "{id}: page quote missing");
            assert!(!ex.page.references.is_empty(), "{id}: page references missing");
            if id == "chicago-notes" {
                assert_eq!(ex.page.footnotes.len(), 3, "{id}: footnotes");
            } else {
                assert!(ex.page.footnotes.is_empty(), "{id}: unexpected footnotes");
            }
            let refs_italic =
                ex.page.references.iter().flat_map(|r| italic_runs(&r.parts)).collect::<Vec<_>>().join(" | ");
            assert!(!refs_italic.is_empty(), "{id}: references have no italic run");
            assert!(
                !refs_italic.to_lowercase().contains("paper trails"),
                "{id}: article title must be upright: {refs_italic}"
            );
            assert!(
                refs_italic.to_lowercase().contains("on office letters"),
                "{id}: book title must be italic: {refs_italic}"
            );
            if !ex.page.footnotes.is_empty() {
                let fn_italic = ex.page.footnotes.iter().flat_map(|f| italic_runs(f)).collect::<Vec<_>>().join(" | ");
                assert!(!fn_italic.is_empty(), "{id}: footnotes have no italic run");
                assert!(
                    !fn_italic.to_lowercase().contains("paper trails"),
                    "{id}: article title in footnotes must be upright: {fn_italic}"
                );
            }
        }
        // APA: journal name + volume is one italic phrase including the comma;
        // the book title is sentence case.
        assert_eq!(italic_runs(&latex["apa"].page.references[0].parts), ["Journal of Work History, 12"]);
        assert_eq!(italic_runs(&latex["apa"].page.references[1].parts), ["On office letters"]);
        // Note numbering continues across the sample page's three footnotes.
        let note_marks: Vec<String> =
            latex["chicago-notes"].page.footnotes.iter().map(|f| f.first().unwrap().text.clone()).collect();
        assert_eq!(note_marks, ["1", "2", "3"]);
        // Labels (numeric and alphabetic) live in `label`, not in the parts.
        assert_eq!(
            latex["alphabetic"].page.references.iter().filter_map(|r| r.label.clone()).collect::<Vec<_>>(),
            ["[AFL20]", "[Kha18]"]
        );
        assert_eq!(latex["ieee"].page.references[0].label.as_deref(), Some("[1]"));
        assert_eq!(latex["numeric"].page.references[1].label.as_deref(), Some("[2]"));
        // Numeric styles mark only the page token, not the label prefix.
        assert_eq!(
            latex["ieee"]
                .single
                .iter()
                .filter(|p| p.part.as_deref() == Some("page"))
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>(),
            ["p. 4"]
        );
        assert_eq!(
            latex["numeric"]
                .multi
                .iter()
                .filter(|p| p.part.as_deref() == Some("page"))
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>(),
            ["p. 450"]
        );
        assert_eq!(
            engines.typst["ieee"]
                .single
                .iter()
                .filter(|p| p.part.as_deref() == Some("page"))
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>(),
            ["p. 4"]
        );
        // Every page mark is the page alone, in both engines.
        for (id, ex) in engines.typst.iter().chain(&engines.latex) {
            for p in ex.single.iter().chain(&ex.page.text).filter(|p| p.part.as_deref() == Some("page")) {
                assert!(matches!(p.text.as_str(), "p. 4" | "4"), "{id}: {:?}", p.text);
            }
        }
        // The initial's full stop belongs to `who` in both engines.
        assert_eq!(latex["apa"].page.references[0].parts[0].text, "Abernathy, M., Ferraro, D., & Lind, J.");
        assert_eq!(engines.typst["apa"].page.references[0].parts[0].text, "Abernathy, M., Ferraro, D., & Lind, J.");
        assert_eq!(latex["apa"].page.references[1].parts[0].text, "Khan, R.");
        assert_eq!(engines.typst["apa"].page.references[1].parts[0].text, "Khan, R.");
    }

    #[test]
    fn typst_examples_match_the_issue_table() {
        let engines: Engines = serde_json::from_str(&generate_typst_only(&root()).unwrap()).unwrap();
        let text = |style: &str, key: &str| -> String {
            let ex = &engines.typst[style];
            let parts = match key {
                "single" => &ex.single,
                "multi" => &ex.multi,
                "quote" => &ex.quote,
                "list" => &ex.list,
                "row" => &ex.row,
                _ => panic!("unknown example {key}"),
            };
            parts.iter().map(|p| p.text.as_str()).collect()
        };
        assert_eq!(text("apa", "single"), "(Khan, 2018, p. 4)");
        assert_eq!(text("apa", "multi"), "(Abernathy et al., 2020, p. 450)");
        assert_eq!(text("harvard-cite-them-right", "multi"), "(Abernathy, Ferraro and Lind, 2020, p. 450)");
        assert_eq!(text("chicago-author-date", "single"), "(Khan 2018, 4)");
        assert_eq!(text("chicago-author-date", "multi"), "(Abernathy et al. 2020, 450)");
        assert_eq!(text("mla", "single"), "(Khan 4)");
        assert_eq!(text("mla", "multi"), "(Abernathy et al. 450)");
        assert_eq!(text("ieee", "single"), "[1, p. 4]");
        assert_eq!(text("ieee", "multi"), "[2, p. 450]");
        assert_eq!(text("chicago-notes", "single"), "1 Rahim Khan, On Office Letters (UPL, 2018), 4.");
        assert_eq!(text("chicago-notes", "list"), "Khan, Rahim. On Office Letters. UPL, 2018.");
        assert_eq!(text("apa", "list"), "Khan, R. (2018). On Office Letters. UPL.");
        assert_eq!(text("harvard-cite-them-right", "list"), "Khan, R. (2018) On Office Letters. Dhaka: UPL.");
        assert_eq!(text("chicago-author-date", "list"), "Khan, Rahim. 2018. On Office Letters. UPL.");
        assert_eq!(text("mla", "list"), "Khan, Rahim. On Office Letters. UPL, 2018.");
        assert_eq!(text("ieee", "list"), "[1] R. Khan, On Office Letters. Dhaka: UPL, 2018.");
        let page_text = |style: &str, key: &str| -> String {
            let page = &engines.typst[style].page;
            let parts = match key {
                "text" => &page.text,
                "multi" => &page.multi,
                "quote" => &page.quote,
                "refs" => {
                    return page
                        .references
                        .iter()
                        .map(|r| {
                            let label = r.label.clone().unwrap_or_default();
                            format!("{label}{}", r.parts.iter().map(|p| p.text.as_str()).collect::<String>())
                        })
                        .collect::<Vec<_>>()
                        .join("|");
                }
                "footnotes" => {
                    return page
                        .footnotes
                        .iter()
                        .map(|f| f.iter().map(|p| p.text.as_str()).collect::<String>())
                        .collect::<Vec<_>>()
                        .join("|");
                }
                _ => panic!("unknown page example {key}"),
            };
            parts.iter().map(|p| p.text.as_str()).collect()
        };
        assert_eq!(page_text("apa", "text"), "Text citations look like this (Khan, 2018, p. 4).");
        assert_eq!(page_text("ieee", "multi"), "With two or more authors they look like this [2, p. 450].");
        assert_eq!(
            page_text("apa", "quote"),
            "A long quote is set apart, with its citation at the end. (Khan, 2018, p. 4)"
        );
        assert!(page_text("apa", "refs").starts_with("Abernathy, M."));
        assert_eq!(page_text("chicago-notes", "text"), "Text citations look like this.1");
        assert_eq!(
            page_text("chicago-notes", "footnotes"),
            "1 Rahim Khan, On Office Letters (UPL, 2018), 4.|2 M. Abernathy et al., “Paper Trails in the Modern Office,” Journal of Work History 12, no. 3 (2020): 450.|3 Khan, On Office Letters, 4."
        );
        assert_eq!(text("chicago-notes", "row"), "pattern1");
    }
}
