//! Issue 12 unfilled fields: a one-page Blank Typst certificate with two empty
//! fields (⟦Name⟧ on line 9, ⟦Service period⟧ on line 10). Seeded only for the
//! 19D / 19E deep links and the `unfilled-fields` scenario, so the other demo
//! boards keep their project list.

use std::path::Path;

use store::Store;
use tw_core::project::{EngineKind, EngineSpec, Language, Outline, ProjectKind, ProjectStatus, TemplateRef, VcsConfig};
use tw_core::{AppResult, Paths, ProjectId};

pub const CERTIFICATE_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3E1";
pub const CERTIFICATE_FOLDER: &str = "experience-certificate";
pub const CERTIFICATE_TITLE: &str = "Experience Certificate";

/// `main.typ` with fields on lines 9 and 10 (the boards show these line numbers).
pub const CERTIFICATE_MAIN: &str = "\
#import \"template.typ\": config, thesis
#show: thesis.with(..config)
#show heading.where(level: 1): it => []
= Experience Certificate


To whom it may concern,

This is to certify that ⟦Name⟧ served as
Assistant Teacher at our school from ⟦Service period⟧. During this time, all duties were carried out
reliably and with great care.

Sincerely,

Lena Hoffmann
";

/// Seed the certificate for the 19D / 19E screens or the `unfilled-fields` scenario.
pub fn apply(paths: &Paths, store: &Store, screen: Option<&str>, scenario: Option<&str>) -> AppResult<()> {
    let wanted = matches!(screen, Some("19D") | Some("19E")) || scenario == Some(crate::SCENARIO_UNFILLED_FIELDS);
    if !wanted {
        return Ok(());
    }
    ensure(paths, store)
}

fn ensure(paths: &Paths, store: &Store) -> AppResult<()> {
    let root = paths.projects_default.join(CERTIFICATE_FOLDER);
    if root.join("thesis.toml").is_file() {
        let _ = store.reindex_and_upsert(&root)?;
        return Ok(());
    }
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    std::fs::create_dir_all(&root)?;

    let scaffold = templates::scaffold_project(&templates::ScaffoldRequest {
        params: tw_core::project::CreateProjectParams {
            title: CERTIFICATE_TITLE.into(),
            kind: ProjectKind::SeminarReport,
            engine: EngineKind::Typst,
            template_id: templates::TYPST_BLANK_ID.into(),
            template_variant: None,
            field: Some("Informatics".into()),
            due: chrono::NaiveDate::from_ymd_opt(2026, 12, 26),
            language: Language::En,
            location: None,
            github: None,
        },
        profile: crate::profile(),
        components_dir: paths.components.clone(),
    })?;
    for file in &scaffold.files {
        let rel = file.path.to_string_lossy().replace('\\', "/");
        if rel == "main.typ" || rel == "start.typ" {
            continue;
        }
        write(&root, &rel, &file.contents)?;
    }
    write(&root, "main.typ", CERTIFICATE_MAIN.as_bytes())?;

    let manifest = tw_core::project::Manifest {
        schema: 1,
        id: CERTIFICATE_ID.parse::<ProjectId>()?,
        title: CERTIFICATE_TITLE.into(),
        short_title: Some("One-page document".into()),
        kind: ProjectKind::SeminarReport,
        status: ProjectStatus::Writing,
        language: Language::En,
        field: Some("Informatics".into()),
        due: chrono::NaiveDate::from_ymd_opt(2026, 12, 26),
        page_limit: None,
        created: "2026-12-26T09:00:00Z".parse().expect("valid timestamp"),
        engine: EngineSpec { kind: EngineKind::Typst, version: "0.15.1".into(), main: "main.typ".into(), latex: None },
        template: TemplateRef {
            id: templates::TYPST_BLANK_ID.into(),
            version: scaffold.template_version.clone(),
            variant: None,
        },
        outline: Outline { chapters: vec![] },
        vcs: VcsConfig::default(),
        export: Default::default(),
        collections: vec![],
        extra: Default::default(),
    };
    write(&root, tw_core::project::MANIFEST_FILE, manifest.to_toml()?.as_bytes())?;
    tw_core::project::fs::write_gitignore(&root)?;
    let author = vcs::Author {
        name: Some("Lena Hoffmann".into()),
        email: Some(crate::EMAIL.into()),
        time: Some("2026-12-26T09:00:00Z".parse().expect("valid timestamp")),
    };
    vcs::init(&root, &author)?;

    let summary = store.reindex_and_upsert(&root)?;
    store.touch_project(summary.id, "2026-12-26T09:00:00Z".parse().expect("valid timestamp"))?;
    store.set_page_count(summary.id, Some(1))?;
    Ok(())
}

fn write(root: &Path, rel: &str, bytes: &[u8]) -> AppResult<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certificate_fields_sit_on_lines_9_and_10() {
        let lines: Vec<&str> = CERTIFICATE_MAIN.lines().collect();
        assert!(lines[8].contains("⟦Name⟧"), "{:?}", lines[8]);
        assert!(lines[9].contains("⟦Service period⟧"), "{:?}", lines[9]);
        let all: Vec<_> = typst_tools::placeholders(CERTIFICATE_MAIN).into_iter().map(|p| p.name).collect();
        assert_eq!(all, ["Name", "Service period"]);
    }

    #[test]
    fn seeds_only_for_19d_19e_or_the_scenario() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = Store::open(&paths.db()).unwrap();
        apply(&paths, &store, Some("19A"), None).unwrap();
        assert!(!paths.projects_default.join(CERTIFICATE_FOLDER).exists());
        apply(&paths, &store, Some("19D"), None).unwrap();
        let root = paths.projects_default.join(CERTIFICATE_FOLDER);
        assert!(root.join("thesis.toml").is_file());
        assert!(std::fs::read_to_string(root.join("main.typ")).unwrap().contains("⟦Service period⟧"));
        assert!(store.get_project(CERTIFICATE_ID.parse().unwrap()).unwrap().is_some());
    }
}
