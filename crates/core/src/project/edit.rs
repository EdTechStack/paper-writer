//! Comment-preserving single-setting edits of `thesis.toml` (Issue 13 §4).
//! One change is applied with `toml_edit`, so comments, unknown keys and the
//! layout of everything not changed survive; the result is written through
//! [`crate::fsutil::write_toml_backup`] (atomic + last good `.bak`).

use std::path::Path;

use chrono::NaiveDate;
use serde::Serialize;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

use super::{ExportPreset, MANIFEST_FILE, Manifest, ProjectKind, ProjectStatus};
use crate::{AppError, AppResult, fsutil};

/// One project setting edit (the domain half of `project_settings_update`).
#[derive(Debug, Clone, PartialEq)]
pub enum ManifestChange {
    Kind(ProjectKind),
    Field(Option<String>),
    Due(Option<NaiveDate>),
    PageLimit(Option<u32>),
    Status(ProjectStatus),
    /// `None` = remove the project override; `Some(vec![])` = spell check off only here.
    SpellLanguages(Option<Vec<String>>),
    /// `None` = clear the project's own default export mark.
    DefaultPreset(Option<String>),
}

impl ManifestChange {
    /// Apply this change to a `thesis.toml` document, preserving everything else.
    pub fn apply(&self, current: &str) -> AppResult<String> {
        let mut doc = parse_doc(current, "thesis.toml")?;
        match self {
            Self::Kind(kind) => set_doc_value(&mut doc, "kind", Value::from(kind.slug())),
            Self::Field(field) => set_optional_string(&mut doc, "field", field.as_deref()),
            Self::Due(due) => match due {
                Some(date) => set_doc_value(&mut doc, "due", date_value(*date)),
                None => {
                    doc.remove("due");
                }
            },
            Self::PageLimit(limit) => match limit {
                Some(n) => set_doc_value(&mut doc, "page_limit", Value::from(i64::from(*n))),
                None => {
                    doc.remove("page_limit");
                }
            },
            Self::Status(status) => set_doc_value(&mut doc, "status", Value::from(status_slug(*status))),
            Self::SpellLanguages(langs) => edit_spell_languages(&mut doc, langs.as_deref())?,
            Self::DefaultPreset(id) => edit_default_preset(&mut doc, current, id.as_deref())?,
        }
        let out = doc.to_string();
        // Validate the whole document before it reaches disk.
        Manifest::parse(&out)?;
        Ok(out)
    }
}

/// Read, apply one change, write atomically with `.bak`, and return the parsed manifest.
/// Writes only when the document actually changed.
pub fn edit_manifest(root: &Path, change: &ManifestChange) -> AppResult<Manifest> {
    let path = root.join(MANIFEST_FILE);
    let current = std::fs::read_to_string(&path).map_err(|e| {
        AppError::internal("Could not read thesis.toml").with_detail(format!("{}: {e}", path.display()))
    })?;
    let next = change.apply(&current)?;
    if next != current {
        fsutil::write_toml_backup(&path, &next)?;
    }
    Manifest::parse(&next)
}

fn parse_doc(text: &str, what: &str) -> AppResult<DocumentMut> {
    text.parse().map_err(|e| AppError::internal(format!("Could not read {what}")).with_detail(format!("{e}")))
}

/// Replace a root scalar, keeping the value's comment decoration.
fn set_doc_value(doc: &mut DocumentMut, key: &str, value: Value) {
    if let Some(item) = doc.get_mut(key) {
        let mut value = value;
        if let Some(old) = item.as_value() {
            copy_decor(old, &mut value);
        }
        *item = Item::Value(value);
    } else {
        doc.insert(key, Item::Value(value));
    }
}

/// Replace a table key's scalar, keeping the value's comment decoration.
fn set_table_value(table: &mut Table, key: &str, value: Value) {
    if let Some(item) = table.get_mut(key) {
        let mut value = value;
        if let Some(old) = item.as_value() {
            copy_decor(old, &mut value);
        }
        *item = Item::Value(value);
    } else {
        table.insert(key, Item::Value(value));
    }
}

fn copy_decor(old: &Value, new: &mut Value) {
    if let Some(prefix) = old.decor().prefix() {
        new.decor_mut().set_prefix(prefix.clone());
    }
    if let Some(suffix) = old.decor().suffix() {
        new.decor_mut().set_suffix(suffix.clone());
    }
}

fn set_optional_string(doc: &mut DocumentMut, key: &str, value: Option<&str>) {
    match value {
        Some(v) => set_doc_value(doc, key, Value::from(v)),
        None => {
            doc.remove(key);
        }
    }
}

fn date_value(date: NaiveDate) -> Value {
    use chrono::Datelike;
    Value::from(toml_edit::Datetime::from(toml_edit::Date {
        year: date.year() as u16,
        month: date.month() as u8,
        day: date.day() as u8,
    }))
}

fn status_slug(status: ProjectStatus) -> &'static str {
    match status {
        ProjectStatus::Writing => "writing",
        ProjectStatus::Submitted => "submitted",
        ProjectStatus::Archived => "archived",
    }
}

fn string_array(values: &[String]) -> Value {
    let mut arr = Array::new();
    for value in values {
        arr.push(value.clone());
    }
    Value::Array(arr)
}

fn edit_spell_languages(doc: &mut DocumentMut, langs: Option<&[String]>) -> AppResult<()> {
    match langs {
        Some(langs) => {
            if doc.get("writing").is_none() {
                doc.insert("writing", Item::Table(Table::new()));
            }
            let table = doc
                .get_mut("writing")
                .and_then(Item::as_table_mut)
                .ok_or_else(|| AppError::internal("thesis.toml [writing] is not a table"))?;
            set_table_value(table, "spell_languages", string_array(langs));
        }
        None => {
            let mut drop_writing = false;
            if let Some(table) = doc.get_mut("writing").and_then(Item::as_table_mut) {
                table.remove("spell_languages");
                drop_writing = table.is_empty();
            }
            if drop_writing {
                doc.remove("writing");
            }
        }
    }
    Ok(())
}

#[derive(Serialize)]
struct PresetsDoc<'a> {
    presets: &'a [ExportPreset],
}

fn serialize_presets(presets: &[ExportPreset]) -> AppResult<Item> {
    let snippet = toml::to_string_pretty(&PresetsDoc { presets })
        .map_err(|e| AppError::internal("Could not write thesis.toml").with_detail(e.to_string()))?;
    let doc = parse_doc(&snippet, "export presets")?;
    doc.get("presets").cloned().ok_or_else(|| AppError::internal("Could not serialize export presets"))
}

fn set_presets(doc: &mut DocumentMut, presets: &[ExportPreset]) -> AppResult<()> {
    let item = serialize_presets(presets)?;
    if doc.get("export").is_none() {
        doc.insert("export", Item::Table(Table::new()));
    }
    let export = doc
        .get_mut("export")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| AppError::internal("thesis.toml [export] is not a table"))?;
    export.insert("presets", item);
    Ok(())
}

fn remove_presets(doc: &mut DocumentMut) {
    let mut drop_export = false;
    if let Some(export) = doc.get_mut("export").and_then(Item::as_table_mut) {
        export.remove("presets");
        drop_export = export.is_empty();
    }
    if drop_export {
        doc.remove("export");
    }
}

fn same_as_defaults_ignoring_default(presets: &[ExportPreset]) -> bool {
    let defaults = ExportPreset::defaults();
    if presets.len() != defaults.len() {
        return false;
    }
    presets.iter().zip(&defaults).all(|(a, b)| {
        let mut a = a.clone();
        let mut b = b.clone();
        a.default = false;
        b.default = false;
        a == b
    })
}

fn edit_default_preset(doc: &mut DocumentMut, current: &str, preset_id: Option<&str>) -> AppResult<()> {
    let manifest = Manifest::parse(current)?;
    match preset_id {
        Some(id) => {
            if !manifest.export.effective_presets().iter().any(|p| p.id == id) {
                return Err(AppError::not_found(format!("No export preset {id}")));
            }
            if manifest.export.presets.is_empty() {
                let mut presets = ExportPreset::defaults();
                for p in &mut presets {
                    p.default = p.id == id;
                }
                set_presets(doc, &presets)?;
            } else {
                edit_preset_tables(doc, &manifest, Some(id))?;
            }
        }
        None => {
            if manifest.export.presets.is_empty() {
                return Ok(());
            }
            if same_as_defaults_ignoring_default(&manifest.export.presets) {
                remove_presets(doc);
            } else {
                edit_preset_tables(doc, &manifest, None)?;
            }
        }
    }
    Ok(())
}

fn edit_preset_tables(doc: &mut DocumentMut, manifest: &Manifest, preset_id: Option<&str>) -> AppResult<()> {
    let editable = matches!(
        doc.get("export").and_then(Item::as_table).and_then(|t| t.get("presets")),
        Some(Item::ArrayOfTables(_))
    );
    if !editable {
        // Inline arrays or unusual shapes: rebuild only the presets list from the typed model.
        let mut presets = manifest.export.presets.clone();
        for p in &mut presets {
            p.default = preset_id == Some(p.id.as_str());
        }
        return set_presets(doc, &presets);
    }
    if let Some(Item::ArrayOfTables(aot)) =
        doc.get_mut("export").and_then(Item::as_table_mut).and_then(|t| t.get_mut("presets"))
    {
        for table in aot.iter_mut() {
            let id = table.get("id").and_then(Item::as_str).unwrap_or("");
            if preset_id == Some(id) {
                set_table_value(table, "default", Value::from(true));
            } else {
                table.remove("default");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"# Keep this comment.
schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4"
title = "When to Retrieve"
kind = "masters-thesis" # kind comment
status = "writing"
language = "en"
field = "Computer Science"
due = 2027-02-14
page_limit = 80
created = 2026-10-01T09:12:00Z
future_key = "kept"

[engine]
kind = "typst"
version = "0.15.1"
main = "main.typ"

[template]
id = "uni-ms-thesis"
version = "0.1.0+tw.2"
variant = "master"

[outline]
chapters = []

[export]
future_export = true
"#;

    #[test]
    fn changes_keep_comments_unknown_keys_and_other_fields() {
        let changes = [
            ManifestChange::Kind(ProjectKind::Paper),
            ManifestChange::Field(Some("History".into())),
            ManifestChange::Due(NaiveDate::from_ymd_opt(2027, 3, 15)),
            ManifestChange::PageLimit(Some(120)),
            ManifestChange::Status(ProjectStatus::Submitted),
            ManifestChange::SpellLanguages(Some(vec!["de_DE".into()])),
            ManifestChange::SpellLanguages(Some(vec![])),
            ManifestChange::DefaultPreset(Some("review".into())),
        ];
        for change in changes {
            let out = change.apply(SAMPLE).unwrap();
            assert!(out.contains("# Keep this comment."), "{change:?} lost the comment:\n{out}");
            assert!(out.contains("future_key = \"kept\""), "{change:?} lost the unknown key:\n{out}");
            let m = Manifest::parse(&out).unwrap();
            assert_eq!(m.id.to_string(), "01JC8ZK6Q3MZ2T5YH0A1B2C3D4");
            assert_eq!(m.title, "When to Retrieve");
            assert_eq!(m.language, super::super::Language::En);
        }
        let kind = ManifestChange::Kind(ProjectKind::Paper).apply(SAMPLE).unwrap();
        assert!(kind.contains("kind = \"paper\" # kind comment"), "{kind}");
        let cleared = ManifestChange::SpellLanguages(None).apply(&kind).unwrap();
        assert_eq!(cleared, kind, "no override to clear = no change");
    }

    #[test]
    fn spell_override_round_trips_empty_and_clear() {
        let added = ManifestChange::SpellLanguages(Some(vec!["de_DE".into()])).apply(SAMPLE).unwrap();
        let m = Manifest::parse(&added).unwrap();
        assert_eq!(m.writing.spell_languages, Some(vec!["de_DE".into()]));
        assert!(added.contains("[writing]") && added.contains("spell_languages"));

        let off = ManifestChange::SpellLanguages(Some(vec![])).apply(&added).unwrap();
        let m = Manifest::parse(&off).unwrap();
        assert_eq!(m.writing.spell_languages, Some(vec![]));
        assert!(off.contains("spell_languages = []"), "{off}");

        let cleared = ManifestChange::SpellLanguages(None).apply(&off).unwrap();
        let m = Manifest::parse(&cleared).unwrap();
        assert_eq!(m.writing.spell_languages, None);
        assert!(!cleared.contains("[writing]"), "{cleared}");
    }

    #[test]
    fn default_preset_marks_and_clears_materialized_builtins() {
        let marked = ManifestChange::DefaultPreset(Some("review".into())).apply(SAMPLE).unwrap();
        let m = Manifest::parse(&marked).unwrap();
        assert_eq!(m.export.project_default().as_deref(), Some("review"));
        assert_eq!(m.export.presets.len(), 3);
        assert!(marked.contains("[[export.presets]]"), "{marked}");
        assert!(marked.contains("future_export = true"), "other export keys stay:\n{marked}");

        let cleared = ManifestChange::DefaultPreset(None).apply(&marked).unwrap();
        let m = Manifest::parse(&cleared).unwrap();
        assert_eq!(m.export.project_default(), None);
        assert!(m.export.presets.is_empty(), "built-ins written only for the mark are removed");
        assert!(cleared.contains("future_export = true"), "{cleared}");
        assert!(!cleared.contains("[[export.presets]]"), "{cleared}");

        assert_eq!(
            ManifestChange::DefaultPreset(Some("nope".into())).apply(SAMPLE).unwrap_err().kind,
            crate::ErrorKind::NotFound
        );
    }

    #[test]
    fn clearing_keeps_custom_presets_and_removes_only_the_mark() {
        let custom = format!(
            "{SAMPLE}\n# Presets comment.\n[[export.presets]]\nid = \"submission\"\nname = \"Mine\"\ndefault = true\n"
        );
        let cleared = ManifestChange::DefaultPreset(None).apply(&custom).unwrap();
        let m = Manifest::parse(&cleared).unwrap();
        assert_eq!(m.export.presets.len(), 1);
        assert_eq!(m.export.presets[0].name, "Mine");
        assert_eq!(m.export.project_default(), None);
        assert!(cleared.contains("# Presets comment."), "{cleared}");
        assert!(!cleared.contains("default = true"), "{cleared}");
    }
}
