//! Registry of installed + built-in templates and the gallery list (00D).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tw_core::project::ProjectKind;

use crate::model::TemplateInfo;
use crate::package::TemplateManifest;
use crate::{
    LATEX_BLANK_ID, LATEX_TEMPLATE_IDS, LATEX_THESIS_ID, MUENSTER_ID, PLAIN_REPORT_ID, TYPST_BLANK_ID, embedded,
};

/// `<components>/templates/<id>/<version>/`
pub fn template_dir(components_dir: &Path, id: &str, version: &str) -> PathBuf {
    components_dir.join("templates").join(id).join(version)
}

/// Installed versions of a template (directories with a `template.toml`),
/// newest last (ordered by version, then `+tw.N` revision).
pub fn installed_versions(components_dir: &Path, id: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(components_dir.join("templates").join(id))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path().join("template.toml").is_file()
                && (e.path().join("lib.typ").is_file() || e.path().join("scaffold/main.tex").is_file())
        })
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort_by_key(|s| version_key(s));
    v
}

pub fn latest_installed(components_dir: &Path, id: &str) -> Option<String> {
    installed_versions(components_dir, id).pop()
}

/// Sort key for `x.y.z[+tag.N]`.
pub fn version_key(s: &str) -> (Vec<u64>, u64) {
    let (base, build) = s.split_once('+').unwrap_or((s, ""));
    let nums = base.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let rev = build.rsplit('.').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    (nums, rev)
}

/// Manifest of the newest installed version, else the embedded copy.
pub fn manifest(components_dir: &Path, id: &str) -> Option<(TemplateManifest, Option<PathBuf>)> {
    if let Some(ver) = latest_installed(components_dir, id) {
        let dir = template_dir(components_dir, id, &ver);
        match std::fs::read_to_string(dir.join("template.toml"))
            .map_err(Into::into)
            .and_then(|s| TemplateManifest::parse(&s))
        {
            Ok(m) => return Some((m, Some(dir))),
            Err(e) => tracing::warn!(%id, error = %e, "invalid installed template.toml"),
        }
    }
    embedded::manifest(id).ok().map(|m| (m, None))
}

/// Ids of every template we know (first-party Typst + LaTeX + installed packages).
pub fn known_template_ids(components_dir: &Path) -> Vec<String> {
    let mut ids = vec![MUENSTER_ID.to_string(), PLAIN_REPORT_ID.to_string(), TYPST_BLANK_ID.to_string()];
    ids.extend(LATEX_TEMPLATE_IDS.iter().map(|id| id.to_string()));
    for e in std::fs::read_dir(components_dir.join("templates")).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if !ids.contains(&id) && !id.starts_with('.') && latest_installed(components_dir, &id).is_some() {
            ids.push(id);
        }
    }
    ids
}

/// Preview thumbnail for a gallery card: `previews/<variant>.png` or `preview.png`.
fn preview_path(components_dir: &Path, id: &str, variant: Option<&str>) -> Option<PathBuf> {
    let dir = template_dir(components_dir, id, &latest_installed(components_dir, id)?);
    let candidates = [
        Some(dir.join("previews").join(format!("{}.png", variant.unwrap_or("default")))),
        variant.map(|v| dir.join("previews").join(format!("{v}.png"))),
        Some(dir.join("preview.png")),
    ];
    candidates.into_iter().flatten().find(|p| p.is_file())
}

/// Ready-made preview picture bytes: the copy embedded in the app (works before the
/// template is installed and is never older than the app), else the installed file.
pub fn preview_bytes(components_dir: &Path, id: &str, variant: Option<&str>) -> Option<Vec<u8>> {
    let candidates = [
        variant.map(|v| format!("{id}/previews/{v}.png")),
        Some(format!("{id}/previews/default.png")),
        Some(format!("{id}/preview.png")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find_map(|key| embedded::get(&key).map(<[u8]>::to_vec))
        .or_else(|| std::fs::read(preview_path(components_dir, id, variant)?).ok())
}

/// Part key (`title`, `chapter`, `abstract`, …) and its 0-based page.
pub type PartPages = Vec<(String, u32)>;

/// Ready-made sample document of a shipped template (PDF) and the page of each part in it.
pub fn preview_document(id: &str, variant: Option<&str>) -> Option<(&'static [u8], PartPages)> {
    let name = format!("{id}/previews/{}", variant.unwrap_or("default"));
    let pdf = embedded::get(&format!("{name}.pdf"))?;
    let marks = embedded::get(&format!("{name}.json")).and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default();
    Some((pdf, marks))
}

/// The gallery (00D) in design order: Münster variants, Plain Report, the
/// built-in LaTeX templates, then other installed templates.
/// `download_sizes`: component id (`template:<id>`) → bytes, from the manifest.
pub fn list(components_dir: &Path, download_sizes: &HashMap<String, u64>) -> Vec<TemplateInfo> {
    let mut out = Vec::new();
    for id in known_template_ids(components_dir) {
        let Some((m, installed_dir)) = manifest(components_dir, &id) else { continue };
        let installed = m.builtin || installed_dir.is_some();
        let download_size =
            if installed { 0 } else { download_sizes.get(&format!("template:{id}")).copied().unwrap_or(0) };
        let base = |variant: Option<&str>, name: &str, kinds: Vec<ProjectKind>, badge: Option<String>| TemplateInfo {
            id: m.id.clone(),
            version: m.version.clone(),
            variant: variant.map(Into::into),
            name: name.into(),
            short_name: m.name.clone(),
            engine: m.engine,
            kinds,
            badge,
            badge_mono: m.badge_mono,
            unofficial: m.unofficial,
            credit: m.credit.clone(),
            universities: m.universities.clone(),
            installed,
            download_size,
            preview_url: preview_bytes(components_dir, &m.id, variant)
                .is_some()
                .then(|| format!("twthumb://template/{}/{}", m.id, variant.unwrap_or("default"))),
            coming_soon: false,
        };
        if m.variants.is_empty() {
            out.push(base(None, &m.name, m.kinds.clone(), m.badge.clone()));
        } else {
            for v in &m.variants {
                out.push(base(Some(&v.id), &v.name, v.kinds.clone(), v.badge.clone()));
            }
        }
    }
    out
}

/// Default template for a kind (+ profile university match): Münster when the
/// university matches and the template has a variant for the kind, else Plain Report.
pub fn default_template(kind: ProjectKind, university: Option<&str>) -> (String, Option<String>) {
    if let Some(m) = university.and_then(crate::match_university)
        && let Ok(manifest) = embedded::manifest(&m.template_id)
        && let Some(v) = manifest.variants.iter().find(|v| v.kinds.contains(&kind))
    {
        return (manifest.id, Some(v.id.clone()));
    }
    (PLAIN_REPORT_ID.into(), None)
}

/// Default template for a kind once the user chose LaTeX in onboarding:
/// `latex-thesis` for thesis kinds, `latex-blank` for papers and reports.
pub fn latex_default_template(kind: ProjectKind) -> (String, Option<String>) {
    if kind.is_thesis() {
        let variant = match kind {
            ProjectKind::BachelorsThesis => "bachelor",
            ProjectKind::Expose => "expose",
            _ => "master",
        };
        (LATEX_THESIS_ID.into(), Some(variant.into()))
    } else {
        (LATEX_BLANK_ID.into(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::EngineKind;

    #[test]
    fn gallery_order_and_flags() {
        let t = tempfile::tempdir().unwrap();
        let sizes = HashMap::from([("template:uni-ms-thesis".to_string(), 2048u64)]);
        let list = list(t.path(), &sizes);
        let names: Vec<_> = list.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Uni Münster: Master's Thesis",
                "Uni Münster: Bachelor's Thesis",
                "Uni Münster: Exposé",
                "Plain Report",
                "Blank Typst",
                "LaTeX Thesis: Master's Thesis",
                "LaTeX Thesis: Bachelor's Thesis",
                "LaTeX Thesis: Exposé",
                "ACL Paper",
                "IEEE Conference",
                "Blank LaTeX"
            ]
        );
        assert_eq!(list[0].badge.as_deref(), Some("Default"));
        assert!(list[0].unofficial && !list[1].installed && list[0].download_size == 2048);
        assert!(list[3].installed && list[3].badge.as_deref() == Some("Built-in"));
        assert!(list[4].installed && list[4].badge.as_deref() == Some("Built-in"));
        assert!(list[4].engine == EngineKind::Typst && list[4].kinds.len() == 6);
        assert!(list[5..].iter().all(|t| t.engine == EngineKind::Latex && !t.coming_soon));
        assert!(list.iter().find(|t| t.id == "acl-paper").unwrap().badge_mono);
        assert_eq!(
            list.iter().find(|t| t.id == "acl-paper").unwrap().badge.as_deref(),
            Some("twacl.sty"),
            "the card names our look-alike style, not the official acl.sty"
        );
        assert!(list.iter().find(|t| t.id == "ieee-conference").unwrap().badge_mono);
    }

    #[test]
    fn builtin_latex_templates_get_previews_after_install() {
        let t = tempfile::tempdir().unwrap();
        crate::ensure_builtin(t.path()).unwrap();
        let list = list(t.path(), &HashMap::new());
        for id in LATEX_TEMPLATE_IDS {
            let entries: Vec<_> = list.iter().filter(|x| x.id == id).collect();
            assert!(!entries.is_empty(), "{id} missing");
            assert!(entries.iter().all(|x| x.preview_url.is_some() && x.installed), "{id}: {entries:?}");
        }
        let blank = list.iter().find(|x| x.id == TYPST_BLANK_ID).unwrap();
        assert!(blank.preview_url.is_some() && blank.installed, "{blank:?}");
    }

    #[test]
    fn ready_made_preview_pictures_are_embedded() {
        let empty = tempfile::tempdir().unwrap();
        for (id, variant) in [
            ("plain-report", None),
            ("typst-blank", None),
            ("uni-ms-thesis", Some("master")),
            ("uni-ms-thesis", Some("bachelor")),
            ("uni-ms-thesis", Some("expose")),
            ("latex-thesis", Some("master")),
            ("acl-paper", None),
            ("ieee-conference", None),
            ("latex-blank", None),
        ] {
            let bytes = preview_bytes(empty.path(), id, variant)
                .unwrap_or_else(|| panic!("no embedded picture for {id} {variant:?}"));
            assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{id} {variant:?} is not PNG");
        }
    }

    #[test]
    fn versions_sort_by_revision() {
        let mut v = vec!["0.1.0+tw.10", "0.1.0+tw.2", "0.2.0", "0.1.0"];
        v.sort_by_key(|s| version_key(s));
        assert_eq!(v, ["0.1.0", "0.1.0+tw.2", "0.1.0+tw.10", "0.2.0"]);
    }

    #[test]
    fn default_template_by_university() {
        assert_eq!(
            default_template(ProjectKind::MastersThesis, Some("Uni Münster")),
            ("uni-ms-thesis".into(), Some("master".into()))
        );
        assert_eq!(default_template(ProjectKind::Paper, Some("Uni Münster")), ("plain-report".into(), None));
        assert_eq!(default_template(ProjectKind::MastersThesis, Some("TU Munich")), ("plain-report".into(), None));
    }

    #[test]
    fn latex_defaults_per_kind() {
        assert_eq!(latex_default_template(ProjectKind::MastersThesis), ("latex-thesis".into(), Some("master".into())));
        assert_eq!(
            latex_default_template(ProjectKind::BachelorsThesis),
            ("latex-thesis".into(), Some("bachelor".into()))
        );
        assert_eq!(latex_default_template(ProjectKind::Expose), ("latex-thesis".into(), Some("expose".into())));
        assert_eq!(latex_default_template(ProjectKind::Paper), ("latex-blank".into(), None));
        assert_eq!(latex_default_template(ProjectKind::SeminarReport), ("latex-blank".into(), None));
    }
}
