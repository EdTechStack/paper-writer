use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::ProjectId;

/// `thesis.toml`. Authoritative schema (overview §5.2). Extend, never rename.
/// Unknown keys are preserved round-trip through `extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub id: ProjectId,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_title: Option<String>,
    pub kind: ProjectKind,
    #[serde(default)]
    pub status: ProjectStatus,
    #[serde(default)]
    pub language: Language,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, with = "crate::tomldate::opt_date", skip_serializing_if = "Option::is_none")]
    pub due: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_limit: Option<u32>,
    #[serde(with = "crate::tomldate::datetime")]
    pub created: DateTime<Utc>,
    pub engine: EngineSpec,
    pub template: TemplateRef,
    #[serde(default)]
    pub outline: Outline,
    #[serde(default)]
    pub vcs: VcsConfig,
    /// `[[export.presets]]` (Issue 2 §7.1); empty = the default presets.
    #[serde(default, skip_serializing_if = "ExportConfig::is_empty")]
    pub export: ExportConfig,
    /// `[writing]` (Issue 13 §4): project-only writing settings; missing keys = same as all projects.
    #[serde(default, skip_serializing_if = "WritingConfig::is_empty")]
    pub writing: WritingConfig,
    /// Legacy `[[collections]]` (Issue 3): read so `vcs::migrate` can move them to
    /// `library/collections.toml`. Never written; [`CollectionsFile`] owns the new file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<CollectionDef>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[writing]` in `thesis.toml` (Issue 13 §4): project-only writing settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WritingConfig {
    /// Spell-check languages only for this project; `None` = Settings › Editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell_languages: Option<Vec<String>>,
    /// Unknown keys, preserved round-trip.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl WritingConfig {
    pub fn is_empty(&self) -> bool {
        self.spell_languages.is_none() && self.extra.is_empty()
    }
}

/// One `[[collections]]` entry. Papers list their collection ids in `library/papers/<key>.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollectionDef {
    /// Stable slug (`retrieval`, `to-read`).
    pub id: String,
    pub name: String,
    /// `#RRGGBB` dot color; `None` for special collections (ring dot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<CollectionSpecial>,
}

/// `library/collections.toml`: the project's `[[collections]]` (Issue 4 §1.2 moved
/// them out of `thesis.toml`, so adding a collection is a Papers change).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CollectionsFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<CollectionDef>,
}

impl CollectionsFile {
    pub fn parse(s: &str) -> crate::AppResult<Self> {
        Ok(toml::from_str(s)?)
    }
    pub fn to_toml(&self) -> crate::AppResult<String> {
        Ok(toml::to_string_pretty(self)?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CollectionSpecial {
    /// "To Read": rendered with the ring dot; its papers are Reading › Up next.
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectKind {
    MastersThesis,
    BachelorsThesis,
    PhdDissertation,
    Paper,
    SeminarReport,
    Expose,
}

impl ProjectKind {
    pub const ALL: [ProjectKind; 6] = [
        Self::MastersThesis,
        Self::BachelorsThesis,
        Self::PhdDissertation,
        Self::Paper,
        Self::SeminarReport,
        Self::Expose,
    ];
    /// "Theses" filter in the home sidebar (an exposé is a thesis proposal).
    pub fn is_thesis(self) -> bool {
        matches!(self, Self::MastersThesis | Self::BachelorsThesis | Self::PhdDissertation | Self::Expose)
    }
    /// Folder/repo name fallback: `masters-thesis`, `paper`, …
    pub fn slug(self) -> &'static str {
        match self {
            Self::MastersThesis => "masters-thesis",
            Self::BachelorsThesis => "bachelors-thesis",
            Self::PhdDissertation => "phd-dissertation",
            Self::Paper => "paper",
            Self::SeminarReport => "seminar-report",
            Self::Expose => "expose",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MastersThesis => "Master’s Thesis",
            Self::BachelorsThesis => "Bachelor’s Thesis",
            Self::PhdDissertation => "PhD Dissertation",
            Self::Paper => "Paper",
            Self::SeminarReport => "Seminar Paper / Report",
            Self::Expose => "Exposé",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectStatus {
    #[default]
    Writing,
    Submitted,
    Archived,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    En,
    #[serde(rename = "de")]
    De,
    #[serde(rename = "en+de")]
    EnDe,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    #[default]
    Typst,
    /// LaTeX (Issue 6). Editable only with an `[engine.latex]` table (app-made projects);
    /// foreign LaTeX folders stay read-only until the adopt flow (Issue 6b).
    Latex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineSpec {
    pub kind: EngineKind,
    pub version: String,
    #[serde(default = "default_main")]
    pub main: String,
    /// `[engine.latex]` (Issue 6 §3.3). Only for `kind = "latex"`; written by the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latex: Option<LatexSpec>,
}

/// `version` of a LaTeX project that uses the user's own TeX installation.
pub const TEX_SYSTEM_VERSION: &str = "system";

/// `[engine.latex]` in `thesis.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LatexSpec {
    pub compiler: LatexCompiler,
    #[serde(default)]
    pub bibliography: BibTool,
    /// `\write18` (D7): off unless the user opts in per project.
    #[serde(default)]
    pub shell_escape: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum LatexCompiler {
    /// Default for imported projects (D2).
    #[default]
    Pdflatex,
    Xelatex,
    /// Default for our own templates (D2).
    Lualatex,
}

impl LatexCompiler {
    /// Executable name and UI label ("pdfLaTeX").
    pub fn program(self) -> &'static str {
        match self {
            Self::Pdflatex => "pdflatex",
            Self::Xelatex => "xelatex",
            Self::Lualatex => "lualatex",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdflatex => "pdfLaTeX",
            Self::Xelatex => "XeLaTeX",
            Self::Lualatex => "LuaLaTeX",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum BibTool {
    #[default]
    Biber,
    Bibtex,
    None,
}

fn default_main() -> String {
    "main.typ".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateRef {
    pub id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    #[serde(default)]
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub file: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_words: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VcsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// "Back up to GitHub" (Issue 4 §1.5). On by default when connected.
    #[serde(default = "yes")]
    pub backup: bool,
    /// PR #9 key, read by `vcs::migrate`; never written again.
    #[serde(default, skip_serializing)]
    pub auto_backup: AutoBackup,
}

impl Default for VcsConfig {
    fn default() -> Self {
        Self { remote: None, backup: true, auto_backup: AutoBackup::Hourly }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum AutoBackup {
    Off,
    #[default]
    Hourly,
    OnVersion,
}

/// `[export]` in `thesis.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExportConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<ExportPreset>,
    /// Unknown keys, preserved round-trip.
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl ExportConfig {
    pub fn is_empty(&self) -> bool {
        self.presets.is_empty() && self.extra.is_empty()
    }

    /// The project's own default preset mark (`default = true` in `[[export.presets]]`).
    /// `None` = the project has no default of its own (use the general setting).
    pub fn project_default(&self) -> Option<String> {
        self.presets.iter().find(|p| p.default).map(|p| p.id.clone())
    }

    /// The configured presets, or [`ExportPreset::defaults`] when there are none.
    /// Exactly one preset is the default (the first marked one, else the first).
    pub fn effective_presets(&self) -> Vec<ExportPreset> {
        let mut presets = if self.presets.is_empty() { ExportPreset::defaults() } else { self.presets.clone() };
        let default = presets.iter().position(|p| p.default).unwrap_or(0);
        for (i, p) in presets.iter_mut().enumerate() {
            p.default = i == default;
        }
        presets
    }
}

/// One `[[export.presets]]` entry (Issue 2 §7.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPreset {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
    #[serde(default)]
    pub format: PresetFormat,
    /// `"pdf/a-2b"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<String>,
    /// `sys.inputs` (`tw-mode`, `tw-link-color`, …).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub inputs: std::collections::BTreeMap<String, String>,
    /// `"last-milestone"` (Issue 4 marks changes; until then exported without marks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_against: Option<String>,
    /// May contain `{base}` (the diff base, e.g. "v22").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetFormat {
    #[default]
    Pdf,
    Zip,
}

impl ExportPreset {
    /// Submission / review / source (written to `thesis.toml` on first change).
    pub fn defaults() -> Vec<ExportPreset> {
        let inputs = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        vec![
            ExportPreset {
                id: "submission".into(),
                name: "University submission".into(),
                default: true,
                format: PresetFormat::Pdf,
                standard: Some("pdf/a-2b".into()),
                inputs: inputs(&[("tw-mode", "final"), ("tw-link-color", "black")]),
                diff_against: None,
                description: Some("Archival PDF/A with black links and the signed declaration.".into()),
                extra: toml::Table::new(),
            },
            ExportPreset {
                id: "review".into(),
                name: "Supervisor review".into(),
                default: false,
                format: PresetFormat::Pdf,
                standard: None,
                inputs: inputs(&[("tw-mode", "review")]),
                diff_against: Some("last-milestone".into()),
                description: Some("Line numbers, wide margins and changes since {base} marked.".into()),
                extra: toml::Table::new(),
            },
            ExportPreset {
                id: "source".into(),
                name: "Source bundle".into(),
                default: false,
                format: PresetFormat::Zip,
                standard: None,
                inputs: Default::default(),
                diff_against: None,
                description: Some("All source files, the bibliography and figures as a .zip.".into()),
                extra: toml::Table::new(),
            },
        ]
    }
}

impl Manifest {
    pub fn parse(s: &str) -> crate::AppResult<Self> {
        Ok(toml::from_str(s)?)
    }
    pub fn to_toml(&self) -> crate::AppResult<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Restore the Writing keys of a manifest (Issue 4 §1.2, §7) without touching
    /// project identity: `current` and `old` are `thesis.toml` texts (working tree and
    /// target commit). Restores `[outline]`, `[engine]`, `[template]`, `title`,
    /// `short_title`, `language`, `page_limit`, `due`, `field` and `[[export.presets]]`;
    /// keeps `id`, `kind`, `status`, `created` and `[vcs]`. `toml_edit` preserves the
    /// current file's comments and layout.
    pub fn restore_writing_from(current: &str, old: &str) -> crate::AppResult<String> {
        let mut cur: toml_edit::DocumentMut = current
            .parse()
            .map_err(|e| crate::AppError::internal("Could not read thesis.toml").with_detail(format!("{e}")))?;
        let prev: toml_edit::DocumentMut = old
            .parse()
            .map_err(|e| crate::AppError::internal("Could not read the old thesis.toml").with_detail(format!("{e}")))?;
        for key in [
            "title",
            "short_title",
            "language",
            "field",
            "due",
            "page_limit",
            "engine",
            "template",
            "outline",
            "writing",
        ] {
            replace(&mut cur, &prev, key);
        }
        // Only the presets are Writing data; other [export] keys stay as they are.
        let presets = prev.get("export").and_then(toml_edit::Item::as_table).and_then(|t| t.get("presets")).cloned();
        match presets {
            Some(p) => {
                if cur.get("export").is_none() {
                    cur.insert("export", toml_edit::Item::Table(toml_edit::Table::new()));
                }
                if let Some(t) = cur.get_mut("export").and_then(toml_edit::Item::as_table_mut) {
                    t.insert("presets", p);
                }
            }
            None => {
                if let Some(t) = cur.get_mut("export").and_then(toml_edit::Item::as_table_mut) {
                    t.remove("presets");
                }
            }
        }
        let out = cur.to_string();
        Self::parse(&out)?;
        Ok(out)
    }
}

/// Replace `key` in `cur` with the item from `prev` at the same position (keeps the
/// file's order); remove it when the old manifest had no such key.
fn replace(cur: &mut toml_edit::DocumentMut, prev: &toml_edit::DocumentMut, key: &str) {
    match (cur.get_mut(key), prev.get(key)) {
        (Some(slot), Some(old)) => *slot = old.clone(),
        (Some(_), None) => {
            cur.remove(key);
        }
        (None, Some(old)) => {
            cur.insert(key, old.clone());
        }
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4"
title = "When to Retrieve: Adaptive Retrieval for Grounded Language Generation"
short_title = "Retrieval-Augmented LMs"
kind = "masters-thesis"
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
version = "0.1.0+tw.1"
variant = "master"

[outline]
chapters = [
  { file = "chapters/01-introduction.typ", title = "Introduction", target_words = 2500, done = true },
  { file = "chapters/03-retrieval.typ",    title = "Retrieval Strategies", target_words = 6000 },
]

[vcs]
remote = "https://github.com/lenahoffmann/masters-thesis.git"
auto_backup = "hourly"
version_on_export = true

[writing]
spell_languages = ["de_DE"]
"#;

    #[test]
    fn manifest_round_trip() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(m.kind, ProjectKind::MastersThesis);
        assert_eq!(m.due, NaiveDate::from_ymd_opt(2027, 2, 14));
        assert_eq!(m.outline.chapters.len(), 2);
        assert_eq!(m.extra.get("future_key").and_then(|v| v.as_str()), Some("kept"));
        let out = m.to_toml().unwrap();
        assert!(out.contains("due = 2027-02-14"), "native TOML date expected:\n{out}");
        assert!(out.contains("created = 2026-10-01T09:12:00Z"));
        let again = Manifest::parse(&out).unwrap();
        assert_eq!(m, again);
        assert!(m.export.is_empty() && !out.contains("[export"), "no presets written until customized");
        let presets = m.export.effective_presets();
        let ids: Vec<_> = presets.iter().map(|p| (p.id.as_str(), p.default, p.format)).collect();
        assert_eq!(
            ids,
            [
                ("submission", true, PresetFormat::Pdf),
                ("review", false, PresetFormat::Pdf),
                ("source", false, PresetFormat::Zip)
            ]
        );
    }

    #[test]
    fn restore_writing_keeps_identity_vcs_and_comments() {
        let old = format!(
            "{SAMPLE}\n# Keep this comment near the outline.\n\n[[export.presets]]\nid = \"review\"\nname = \"Old review\"\n"
        );
        let current = r#"# My thesis
schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4"
title = "Current title"
short_title = "Current short"
kind = "masters-thesis"
status = "submitted"
language = "de"
created = 2026-10-01T09:12:00Z
# Backups stay on.
[vcs]
remote = "https://github.com/lenahoffmann/masters-thesis.git"
backup = false
auto_backup = "off"
version_on_export = true

[engine]
kind = "typst"
version = "0.99.0"
main = "other.typ"

[template]
id = "other"
version = "9"

[outline]
chapters = [{ file = "chapters/02-now.typ", title = "Now" }]

[[collections]]
id = "retrieval"
name = "Retrieval"

[[export.presets]]
id = "submission"
name = "Current submission"
"#;
        let out = Manifest::restore_writing_from(current, &old).unwrap();
        let m = Manifest::parse(&out).unwrap();
        assert_eq!(m.title, "When to Retrieve: Adaptive Retrieval for Grounded Language Generation");
        assert_eq!(m.language, Language::En);
        assert_eq!(m.field.as_deref(), Some("Computer Science"));
        assert_eq!(m.due, NaiveDate::from_ymd_opt(2027, 2, 14));
        assert_eq!(m.engine.version, "0.15.1");
        assert_eq!(m.template.id, "uni-ms-thesis");
        assert_eq!(m.outline.chapters.len(), 2);
        assert_eq!(m.export.presets[0].name, "Old review");
        assert_eq!(m.writing.spell_languages, Some(vec!["de_DE".to_string()]));
        // Identity and backup settings are never rolled back.
        assert_eq!(m.id.to_string(), "01JC8ZK6Q3MZ2T5YH0A1B2C3D4");
        assert_eq!(m.status, ProjectStatus::Submitted);
        assert_eq!(m.created, Manifest::parse(SAMPLE).unwrap().created);
        assert!(!m.vcs.backup);
        assert!(m.extra.get("future_key").is_none(), "a key absent from the old file is dropped");
        assert!(out.contains("# My thesis") && out.contains("# Backups stay on."), "{out}");
        // Collections are Papers data, never Writing.
        assert_eq!(m.collections.len(), 1);
        // Idempotent: restoring again changes nothing.
        assert_eq!(Manifest::restore_writing_from(&out, &old).unwrap(), out);
    }

    #[test]
    fn old_vcs_keys_parse_but_are_not_written() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(m.vcs.auto_backup, AutoBackup::Hourly);
        assert!(m.vcs.backup, "PR #9 manifests default to backup on");
        let out = m.to_toml().unwrap();
        assert!(!out.contains("auto_backup") && !out.contains("version_on_export"), "{out}");
        assert!(out.contains("backup = true"), "{out}");
    }

    #[test]
    fn export_presets_round_trip() {
        let src = format!(
            "{SAMPLE}\n{}",
            r#"[[export.presets]]
id = "submission"
name = "University submission"
format = "pdf"
standard = "pdf/a-2b"
inputs = { tw-mode = "final", tw-link-color = "black" }
description = "Archival PDF/A with black links and the signed declaration."
future = 1

[[export.presets]]
id = "review"
name = "Supervisor review"
default = true
format = "pdf"
inputs = { tw-mode = "review" }
diff_against = "last-milestone"
description = "Line numbers, wide margins and changes since {base} marked."

[[export.presets]]
id = "source"
name = "Source bundle"
format = "zip"
"#
        );
        let m = Manifest::parse(&src).unwrap();
        let p = &m.export.presets;
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].standard.as_deref(), Some("pdf/a-2b"));
        assert_eq!(p[0].inputs["tw-link-color"], "black");
        assert_eq!(p[0].extra.get("future").and_then(|v| v.as_integer()), Some(1));
        assert!(!p[0].default && p[1].default);
        assert_eq!(p[2].format, PresetFormat::Zip);
        assert_eq!(p[1].diff_against.as_deref(), Some("last-milestone"));
        let eff = m.export.effective_presets();
        assert_eq!(eff.iter().filter(|p| p.default).count(), 1);
        assert!(eff[1].default);
        let out = m.to_toml().unwrap();
        assert!(out.contains("[[export.presets]]"), "{out}");
        assert_eq!(Manifest::parse(&out).unwrap(), m);
        assert!(m.extra.get("export").is_none(), "typed, not in extra");
    }
    #[test]
    fn restore_writing_removes_a_writing_part_absent_from_the_old_file() {
        let old = SAMPLE.replace("\n[writing]\nspell_languages = [\"de_DE\"]\n", "");
        let current = SAMPLE.replace("\"de_DE\"", "\"en_US\"");
        let out = Manifest::restore_writing_from(&current, &old).unwrap();
        let m = Manifest::parse(&out).unwrap();
        assert_eq!(m.writing.spell_languages, None);
        assert!(!out.contains("[writing]"), "{out}");
    }

    /// Every `Manifest` field is classified: true = a setting people can change
    /// in Settings (Project / Writing / Export); false = identity, format, or
    /// document content handled elsewhere. Adding a field must fail this test
    /// (the destructuring pattern is exhaustive) until somebody decides.
    #[test]
    fn every_manifest_field_is_classified_as_setting_or_not() {
        let m = Manifest::parse(SAMPLE).unwrap();
        let Manifest {
            schema,
            id,
            title,
            short_title,
            kind,
            status,
            language,
            field,
            due,
            page_limit,
            created,
            engine,
            template,
            outline,
            vcs,
            export,
            writing,
            collections,
            extra,
        } = m;
        let decisions: [(&str, bool); 19] = [
            ("schema", false),
            ("id", false),
            ("title", false),
            ("short_title", false),
            ("kind", true),
            ("status", true),
            ("language", false),
            ("field", true),
            ("due", true),
            ("page_limit", true),
            ("created", false),
            ("engine", false),
            ("template", false),
            ("outline", false),
            ("vcs", false),
            ("export", true),
            ("writing", true),
            ("collections", false),
            ("extra", false),
        ];
        assert_eq!(decisions.len(), 19);
        assert!(decisions.iter().filter(|(_, is_setting)| *is_setting).count() > 0);
        let _ = (
            schema,
            id,
            title,
            short_title,
            kind,
            status,
            language,
            field,
            due,
            page_limit,
            created,
            engine,
            template,
            outline,
            vcs,
            export,
            writing,
            collections,
            extra,
        );
    }
}
