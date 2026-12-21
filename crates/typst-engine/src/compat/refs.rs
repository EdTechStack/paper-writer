//! Bibliography formatting (Issue 3's citation views) with hayagriva, the
//! library Typst itself uses: same parsers, same archived CSL styles/locales,
//! plain-text output.

use engine_protocol::{FormatReferences, FormattedReference};
use hayagriva::archive::{ArchivedStyle, locales};
use hayagriva::citationberg::{IndependentStyle, LocaleCode, Style};
use hayagriva::{BibliographyDriver, BibliographyRequest, BufWriteFormat, CitationItem, CitationRequest, Library};
use typst::World;

use super::EngineWorld;
use super::world::file_id;

pub fn format_references(world: &EngineWorld, req: &FormatReferences) -> Result<Vec<FormattedReference>, String> {
    let read = |path: &str| -> Result<String, String> {
        let bytes = world.file(file_id(path)?).map_err(|e| format!("{path}: {e}"))?;
        String::from_utf8(bytes.to_vec()).map_err(|_| format!("{path}: not UTF-8"))
    };

    let mut library = Library::new();
    for path in &req.bib_paths {
        let text = read(path)?;
        let lower = path.to_ascii_lowercase();
        let parsed = if lower.ends_with(".yml") || lower.ends_with(".yaml") {
            hayagriva::io::from_yaml_str(&text).map_err(|e| format!("{path}: {e}"))?
        } else {
            hayagriva::io::from_biblatex_str(&text).map_err(|errors| {
                format!("{path}: {}", errors.iter().map(|e| format!("{e:?}")).collect::<Vec<_>>().join("; "))
            })?
        };
        for entry in parsed {
            library.push(&entry);
        }
    }

    let style: IndependentStyle = if req.style.to_ascii_lowercase().ends_with(".csl") {
        IndependentStyle::from_xml(&read(&req.style)?).map_err(|e| format!("{}: {e}", req.style))?
    } else {
        match ArchivedStyle::by_name(&req.style).map(ArchivedStyle::get) {
            Some(Style::Independent(s)) => s,
            Some(_) => return Err(format!("style {} is not an independent style", req.style)),
            None => return Err(format!("unknown citation style {}", req.style)),
        }
    };
    let locale_files = locales();

    let mut driver = BibliographyDriver::new();
    for key in &req.keys {
        if let Some(entry) = library.get(key) {
            driver.citation(CitationRequest::from_items(vec![CitationItem::with_entry(entry)], &style, &locale_files));
        }
    }
    let locale = (!req.locale.is_empty()).then(|| LocaleCode(req.locale.clone()));
    let rendered = driver.finish(BibliographyRequest { style: &style, locale, locale_files: &locale_files });
    let Some(bibliography) = rendered.bibliography else { return Ok(Vec::new()) };

    let mut out: Vec<FormattedReference> = bibliography
        .items
        .into_iter()
        .map(|item| {
            let mut text = String::new();
            if let Some(first) = &item.first_field {
                let _ = first.write_buf(&mut text, BufWriteFormat::Plain);
                text.push(' ');
            }
            let _ = item.content.write_buf(&mut text, BufWriteFormat::Plain);
            FormattedReference { key: item.key, text: text.split_whitespace().collect::<Vec<_>>().join(" ") }
        })
        .collect();
    // Requested order (styles may sort the bibliography differently).
    out.sort_by_key(|r| req.keys.iter().position(|k| *k == r.key).unwrap_or(usize::MAX));
    Ok(out)
}
