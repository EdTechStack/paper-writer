//! `cargo xtask citation-examples` (Issue 11 §7): write the style picker's
//! examples from the real engines. Typst examples come from hayagriva (the
//! library Typst itself uses) with the same sources and sentences as §7 of the
//! issue file. Slice `latex` adds its engine to [`generate`].

use std::collections::BTreeMap;
use std::path::Path;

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

/// Build the JSON string (pretty, trailing newline). `root` locates our MLA file.
pub fn generate(root: &Path) -> Result<String> {
    // Slice `latex` fills `latex` alongside `typst` (biblatex projects).
    let engines = Engines { typst: typst_examples(root)?, latex: BTreeMap::new() };
    let mut out = serde_json::to_string_pretty(&engines)?;
    out.push('\n');
    Ok(out)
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
        out.insert(style.id.clone(), one_style(&library, &independent, style.id == "chicago-notes")?);
    }
    Ok(out)
}

fn one_style(library: &Library, style: &IndependentStyle, notes: bool) -> Result<Examples> {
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
    tag_page(&mut single, "4");
    let mut multi = citation_parts(1)?;
    tag_page(&mut multi, "450");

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
    parts
}

/// Split a leading numeric label (`[1]`) off a reference entry.
fn split_label_parts(parts: Vec<ExamplePart>) -> (Option<String>, Vec<ExamplePart>) {
    let text: String = parts.iter().map(|p| p.text.as_str()).collect();
    let Some(rest) = text.strip_prefix('[') else { return (None, parts) };
    let Some(pos) = rest.find(']') else { return (None, parts) };
    let inside = &rest[..pos];
    if inside.is_empty() || !inside.chars().all(|c| c.is_ascii_digit()) {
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
        let generated = generate(&root()).unwrap();
        let on_disk = std::fs::read_to_string(root().join(EXAMPLES_PATH)).unwrap_or_default();
        assert_eq!(on_disk, generated, "run `cargo xtask citation-examples`");
    }

    #[test]
    fn typst_examples_match_the_issue_table() {
        let engines: Engines = serde_json::from_str(&generate(&root()).unwrap()).unwrap();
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
