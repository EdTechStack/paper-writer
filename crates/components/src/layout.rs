//! Install layout under `<components>/` (overview §5.1).

use std::path::PathBuf;

/// Relative install dir for a component version:
/// `typst-engine/<ver>`, `fonts/thesis-<n>`, `styles/csl-<n>`,
/// `templates/<id>/<ver>`, `dicts/<lang>`, `tex/<year>`,
/// otherwise `other/<id>/<ver>`.
pub fn install_rel_path(id: &str, version: &str) -> PathBuf {
    match id {
        "typst-engine" => PathBuf::from("typst-engine").join(version),
        "fonts-thesis" => PathBuf::from("fonts").join(format!("thesis-{version}")),
        "styles-csl" => PathBuf::from("styles").join(format!("csl-{version}")),
        "tex" => PathBuf::from("tex").join(version),
        _ => {
            if let Some(t) = id.strip_prefix("template:") {
                PathBuf::from("templates").join(t).join(version)
            } else if let Some(lang) = id.strip_prefix("dict:") {
                PathBuf::from("dicts").join(lang)
            } else {
                PathBuf::from("other").join(id.replace(':', "-")).join(version)
            }
        }
    }
}

/// Files that must be executable after unpacking.
pub fn executables(id: &str) -> &'static [&'static str] {
    match id {
        "typst-engine" => &[tw_core::product::ENGINE_FILE],
        _ => &[],
    }
}

/// UI label + detail fallbacks when the manifest has none (11D rows).
pub fn default_label(id: &str) -> (String, Option<String>) {
    match id {
        "typst-engine" => ("Typst compiler".into(), None),
        "tex" => ("TeX Live".into(), Some("pdfLaTeX, XeLaTeX, LuaLaTeX · biber".into())),
        "fonts-thesis" => ("Thesis fonts".into(), Some("Libertinus, New Computer Modern".into())),
        "styles-csl" => ("Citation styles".into(), Some("IEEE, APA, Chicago".into())),
        "template:uni-ms-thesis" => ("Münster thesis template".into(), None),
        "dict:en_US" => ("English (US) dictionary".into(), Some("Hunspell · SCOWL".into())),
        "dict:de_DE" => ("German dictionary".into(), Some("Hunspell · igerman98".into())),
        other => match other.strip_prefix("template:") {
            Some(t) => (format!("{t} template"), None),
            None => (other.to_string(), None),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        assert_eq!(install_rel_path("typst-engine", "0.15.1"), PathBuf::from("typst-engine/0.15.1"));
        assert_eq!(install_rel_path("tex", "2026"), PathBuf::from("tex/2026"));
        assert_eq!(install_rel_path("fonts-thesis", "1"), PathBuf::from("fonts/thesis-1"));
        assert_eq!(install_rel_path("styles-csl", "1"), PathBuf::from("styles/csl-1"));
        assert_eq!(
            install_rel_path("template:uni-ms-thesis", "0.1.0+tw.1"),
            PathBuf::from("templates/uni-ms-thesis/0.1.0+tw.1")
        );
        assert_eq!(install_rel_path("dict:de_DE", "1"), PathBuf::from("dicts/de_DE"));
    }
}
