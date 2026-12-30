//! `template.toml`: template package metadata + config schema (Issue 1 §6.1).
//!
//! Package layout (`<components>/templates/<id>/<version>/`):
//! `typst.toml` (Typst package manifest, version = plain `x.y.z`),
//! `template.toml`, `lib.typ` (exports `thesis(..config)`), `scaffold/`,
//! `extras/` (downloaded at install time), optional `previews/<variant>.png`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tw_core::AppResult;
use tw_core::project::{BibTool, EngineKind, LatexCompiler, ProjectKind};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateManifest {
    #[serde(default = "one")]
    pub schema: u32,
    pub id: String,
    /// Component version, e.g. `0.1.0+tw.1` (upstream version + adapter revision).
    pub version: String,
    /// Short name for selects ("Uni Münster").
    pub name: String,
    #[serde(default)]
    pub engine: EngineKind,
    #[serde(default)]
    pub min_typst: Option<String>,
    #[serde(default)]
    pub unofficial: bool,
    /// Shipped inside the app (Plain Report).
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub credit: Option<String>,
    /// Shown with the "Unofficial" pill (overview §1.4).
    #[serde(default)]
    pub disclaimer: Option<String>,
    /// Canonical university name.
    #[serde(default)]
    pub university: Option<String>,
    /// Aliases used by `match_university`.
    #[serde(default)]
    pub universities: Vec<String>,
    /// Onboarding chip copy ("Münster template available").
    #[serde(default)]
    pub match_label: Option<String>,
    /// Kinds for templates without variants.
    #[serde(default)]
    pub kinds: Vec<ProjectKind>,
    /// Typst templates: level of the top heading (`1` = chapter, default;
    /// `2` = section, e.g. one-page documents).
    #[serde(default)]
    pub top_heading_level: Option<u8>,
    #[serde(default)]
    pub badge: Option<String>,
    /// Render the badge in mono (LaTeX class names: `acl.sty`, `IEEEtran`).
    #[serde(default)]
    pub badge_mono: bool,
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub front_matter: Vec<FrontMatterItem>,
    #[serde(default)]
    pub typography: Option<Typography>,
    #[serde(default)]
    pub rules: Option<toml::Table>,
    /// `[latex]` for `engine = "latex"` templates (main/settings file, class defaults).
    #[serde(default)]
    pub latex: Option<LatexTemplate>,
    #[serde(default)]
    pub scaffold: ScaffoldSpec,
}

/// `[latex]` of a LaTeX template (Issue 6 §4/§5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatexTemplate {
    /// Project main file (`main.tex`).
    #[serde(default = "default_main_tex")]
    pub main: String,
    /// Form file with `\twset{key}{value}` macros (`settings.tex`).
    #[serde(default = "default_settings_tex")]
    pub settings: String,
    /// Compiler new projects pin (`lualatex` for our own templates).
    #[serde(default)]
    pub compiler: Option<LatexCompiler>,
    /// Bibliography tool new projects pin.
    #[serde(default)]
    pub bibliography: Option<BibTool>,
    /// Chapter include command: `include` (`\include`, page breaks) or `input`.
    #[serde(default = "default_include")]
    pub include: String,
    /// Heading command of generated chapter files: `chapter` (scrreprt) or `section` (article).
    #[serde(default = "default_chapter_command")]
    pub chapter_command: String,
}

fn default_main_tex() -> String {
    "main.tex".into()
}
fn default_settings_tex() -> String {
    "settings.tex".into()
}
fn default_include() -> String {
    "include".into()
}
fn default_chapter_command() -> String {
    "chapter".into()
}

impl Default for LatexTemplate {
    fn default() -> Self {
        Self {
            main: default_main_tex(),
            settings: default_settings_tex(),
            compiler: None,
            bibliography: None,
            include: default_include(),
            chapter_command: default_chapter_command(),
        }
    }
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variant {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kinds: Vec<ProjectKind>,
    #[serde(default)]
    pub badge: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    pub label: String,
    /// text | email | select | fixed | date | image
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub multiline: bool,
    #[serde(default)]
    pub icon: Option<String>,
    /// Profile field to prefill from (`name`, `email`, `university`).
    #[serde(default)]
    pub from_profile: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub optional: bool,
    /// Value of `fixed` fields.
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// LaTeX only: where the value is written. `key` = `\twset{key}{value}`
    /// (our `settings.tex`), `command` = a standard macro in the main file
    /// (`\title`, `\author`, `\date`). Absent = a Typst config key named like `key`.
    #[serde(default)]
    pub target: Option<FieldTarget>,
}

/// Where a LaTeX form value lives (Issue 6 §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldTarget {
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
}

/// A document part (`[[front_matter]]`, 04A "Document Parts"). Rows are listed
/// in default reading order; the project keeps its order in
/// `config.parts-before` / `config.parts-after` (overview §5.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrontMatterItem {
    pub key: String,
    pub label: String,
    /// On/off by default (`config.front-matter.<key>`).
    #[serde(default)]
    pub default: bool,
    /// `false` → fixed slot, no drag handle.
    #[serde(default)]
    pub movable: bool,
    /// Where the part may go (Issue 2b §B9). `None` = an Issue 2 template that
    /// orders its movable pages by the key order of `config.front-matter`.
    #[serde(default)]
    pub placement: Option<Placement>,
    /// Default side of an `either` part (`before` when absent).
    #[serde(default)]
    pub side: Option<Side>,
    #[serde(default)]
    pub options: Option<toml::Table>,
    /// LaTeX only: the `\twset` key holding the on/off flag (default `part-<key>`).
    #[serde(default)]
    pub target: Option<FieldTarget>,
}

/// Before or after the main text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Before,
    After,
}

/// Which side(s) a document part may be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Before,
    After,
    Either,
}

impl FrontMatterItem {
    /// The placement, `before` for Issue 2 templates.
    pub fn placement(&self) -> Placement {
        self.placement.unwrap_or(Placement::Before)
    }

    /// Side of the part when the project doesn't say.
    pub fn default_side(&self) -> Side {
        match self.placement() {
            Placement::Before => Side::Before,
            Placement::After => Side::After,
            Placement::Either => self.side.unwrap_or(Side::Before),
        }
    }

    /// Whether the part may be on `side`.
    pub fn allows(&self, side: Side) -> bool {
        match self.placement() {
            Placement::Either => true,
            Placement::Before => side == Side::Before,
            Placement::After => side == Side::After,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Typography {
    #[serde(default)]
    pub body_font: Vec<String>,
    #[serde(default)]
    pub body_size: Vec<u32>,
    #[serde(default)]
    pub citation_styles: Vec<String>,
    /// Publisher template (ACL, IEEE): the template sets this style and it
    /// cannot be changed in Document Settings, Citations or New Project.
    #[serde(default)]
    pub fixed_citation_style: Option<String>,
    /// Plain display name for a template-set style (`ACL`).
    #[serde(default)]
    pub fixed_citation_style_name: Option<String>,
    #[serde(default)]
    pub fonts_required: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScaffoldSpec {
    /// Static files copied as-is (besides the chapters).
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub chapters: Vec<ChapterSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterSpec {
    pub file: String,
    /// Title per language code (`en`, `de`).
    pub title: BTreeMap<String, String>,
    #[serde(default)]
    pub target_words: Option<u32>,
    /// Restrict to these variants (empty = all).
    #[serde(default)]
    pub variants: Vec<String>,
}

impl ChapterSpec {
    pub fn title_for(&self, lang: &str) -> String {
        self.title
            .get(lang)
            .or_else(|| self.title.get("en"))
            .or_else(|| self.title.values().next())
            .cloned()
            .unwrap_or_default()
    }
    pub fn applies_to(&self, variant: Option<&str>) -> bool {
        self.variants.is_empty() || variant.is_some_and(|v| self.variants.iter().any(|x| x == v))
    }
}

impl TemplateManifest {
    pub fn parse(s: &str) -> AppResult<Self> {
        Ok(toml::from_str(s)?)
    }

    /// Variant for a project kind (exact kind match, else the first variant).
    pub fn variant_for(&self, kind: ProjectKind) -> Option<&Variant> {
        self.variants.iter().find(|v| v.kinds.contains(&kind)).or_else(|| self.variants.first())
    }

    /// Whether the template orders its parts with `config.parts-before` /
    /// `parts-after` (Issue 2b) instead of the `front-matter` key order.
    pub fn has_part_sides(&self) -> bool {
        self.front_matter.iter().any(|i| i.placement.is_some())
    }

    /// Canonical key order of the project's `config` dictionary (where
    /// `templates::config::set_value` inserts missing keys); nested keys dotted.
    pub fn config_keys(&self) -> Vec<String> {
        let mut out: Vec<String> = vec!["variant".into(), "kind".into(), "lang".into()];
        out.extend(self.fields.iter().map(|f| f.key.clone()));
        out.extend(["abstract".into(), "acknowledgements".into(), "appendix".into(), "front-matter".into()]);
        for i in &self.front_matter {
            out.push(format!("front-matter.{}", i.key));
            if i.options.as_ref().is_some_and(|o| o.contains_key("languages")) {
                out.push(format!("front-matter.{}-languages", i.key));
            }
            if i.options.as_ref().is_some_and(|o| o.contains_key("depth")) {
                out.push(format!("front-matter.{}-depth", i.key));
            }
        }
        out.extend([crate::parts::BEFORE_KEY.into(), crate::parts::AFTER_KEY.into()]);
        out.extend(["body-font".into(), "body-size".into(), "citation-style".into()]);
        out
    }

    /// Typst package version: the component version without build metadata.
    pub fn typst_version(&self) -> &str {
        self.version.split('+').next().unwrap_or(&self.version)
    }

    pub fn is_latex(&self) -> bool {
        self.engine == EngineKind::Latex
    }

    /// The citation style a publisher template sets (ACL, IEEE). This is the
    /// one source for Citations, Document Settings and New Project.
    pub fn fixed_citation_style(&self) -> Option<&str> {
        self.typography.as_ref().and_then(|t| t.fixed_citation_style.as_deref()).filter(|s| !s.is_empty())
    }

    /// Plain display name of a template-set style (`ACL`), when it differs from the raw style id.
    pub fn fixed_citation_style_name(&self) -> Option<&str> {
        self.typography.as_ref().and_then(|t| t.fixed_citation_style_name.as_deref()).filter(|s| !s.is_empty())
    }

    /// `[latex]` settings (defaults when a LaTeX template omits the table).
    pub fn latex(&self) -> LatexTemplate {
        self.latex.clone().unwrap_or_default()
    }

    /// Main file of the project (`main.tex` for LaTeX, `main.typ` for Typst).
    pub fn main_file(&self) -> String {
        if self.is_latex() { self.latex().main } else { "main.typ".into() }
    }

    /// File with the form macros (`settings.tex`).
    pub fn settings_file(&self) -> String {
        self.latex().settings
    }

    /// The `\twset` key of a field (its target, else its key).
    pub fn field_key(&self, field: &Field) -> String {
        field.target.as_ref().and_then(|t| t.key.clone()).unwrap_or_else(|| field.key.clone())
    }

    /// The standard macro of a field (`\title`, `\author`, `\date`), if any.
    pub fn field_command<'a>(&'a self, field: &'a Field) -> Option<&'a str> {
        field.target.as_ref().and_then(|t| t.command.as_deref())
    }

    /// The `\twset` key of a document part's on/off flag.
    pub fn part_key(&self, item: &FrontMatterItem) -> String {
        item.target.as_ref().and_then(|t| t.key.clone()).unwrap_or_else(|| format!("part-{}", item.key))
    }
}

/// Typst import spec for a template component version: `uni-ms-thesis` +
/// `0.1.0+tw.1` → `@tw/uni-ms-thesis:0.1.0`. Typst package versions must be
/// plain `major.minor.patch`, so the `+tw.N` adapter revision is pinned in
/// `thesis.toml` and resolved by the engine host instead.
pub fn tw_package_spec(template_id: &str, template_version: &str) -> String {
    let base = template_version.split('+').next().unwrap_or(template_version);
    format!("@tw/{template_id}:{base}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifests_parse() {
        let ms = crate::embedded::manifest("uni-ms-thesis").unwrap();
        assert_eq!(ms.version, "0.1.0+tw.2");
        assert_eq!(ms.typst_version(), "0.1.0");
        assert!(ms.has_part_sides());
        let parts: Vec<_> = ms.front_matter.iter().map(|i| (i.key.as_str(), i.placement(), i.default_side())).collect();
        use {Placement as P, Side as S};
        assert_eq!(
            parts,
            [
                ("abstract", P::Before, S::Before),
                ("toc", P::Before, S::Before),
                ("list-of-figures", P::Either, S::Before),
                ("list-of-tables", P::Either, S::Before),
                ("acknowledgements", P::Either, S::Before),
                ("bibliography", P::After, S::After),
                ("appendix", P::After, S::After),
                ("declaration", P::Either, S::After),
            ]
        );
        let bib = ms.front_matter.iter().find(|i| i.key == "bibliography").unwrap();
        assert!(!bib.movable && bib.allows(S::After) && !bib.allows(S::Before));
        assert!(ms.unofficial);
        assert_eq!(ms.variants.len(), 3);
        assert_eq!(ms.variant_for(ProjectKind::Expose).unwrap().id, "expose");
        assert_eq!(ms.variant_for(ProjectKind::BachelorsThesis).unwrap().id, "bachelor");
        assert_eq!(ms.fields.iter().find(|f| f.key == "degree").unwrap().options.len(), 5);
        assert_eq!(ms.scaffold.chapters.iter().filter(|c| c.applies_to(Some("master"))).count(), 6);
        let plain = crate::embedded::manifest("plain-report").unwrap();
        assert!(plain.builtin && !plain.unofficial && plain.has_part_sides());
        let keys: Vec<_> = plain.front_matter.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["abstract", "toc", "list-of-figures", "list-of-tables", "bibliography", "appendix"]);
        // Issue 2 manifests (no `placement`) keep the key-order behavior.
        let legacy = TemplateManifest::parse(
            "id = \"x\"\nversion = \"1\"\nname = \"X\"\n[[front_matter]]\nkey = \"toc\"\nlabel = \"T\"\n",
        )
        .unwrap();
        assert!(!legacy.has_part_sides());
        assert_eq!(legacy.front_matter[0].default_side(), Side::Before);
    }

    #[test]
    fn package_spec_strips_build_metadata() {
        assert_eq!(tw_package_spec("uni-ms-thesis", "0.1.0+tw.1"), "@tw/uni-ms-thesis:0.1.0");
        assert_eq!(tw_package_spec("plain-report", "1.0.0"), "@tw/plain-report:1.0.0");
    }
}
