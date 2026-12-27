//! Demo blocks (Issue 12 §5): four saved blocks for the 19A/19B boards. They
//! live in `<data>/blocks/` like every block, never in a project.

use std::path::Path;

use chrono::{DateTime, Utc};
use store::Store;
use templates::blocks::{Block, BlockField, BlockSyntax, to_toml};
use tw_core::project::{
    Chapter, EngineKind, EngineSpec, MANIFEST_FILE, Manifest, Outline, Project, ProjectKind, ProjectStatus, TemplateRef,
};
use tw_core::{AppResult, Paths};

/// Id of the seeded one-page "Experience Certificate" project (19C, 19A-none).
/// It is written only for those deep links, so the Home screen stays at 10 cards.
pub const CERTIFICATE_PROJECT_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3E1";
/// Folder of the certificate project under `projects/`.
pub const CERTIFICATE_PROJECT_FOLDER: &str = "experience-certificate";
/// File opened in 19C (the one-page Typst body; inserted block lands on line 9).
pub const CERTIFICATE_BODY_FILE: &str = "start.typ";
/// Id of the seeded "Experience certificate" block.
pub const CERTIFICATE_BLOCK_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3D6";

/// Before the insert: lines 1–10 with an empty line 7 where the block goes.
/// The title comes from the Blank Typst template (config.title), not a heading.
const CERTIFICATE_START_TYP: &str = "#import \"template.typ\": *\n\nDate: 26 December 2026\n\nTo whom it may concern,\n\n\n\nSincerely,\nLena Hoffmann\n";

const CERTIFICATE_TEMPLATE_TYP: &str = "// Template settings for this project: one `config` dictionary.\n// Edited by Document Settings (or by hand); `main.typ` applies it.\n// Template: Blank Typst 1.0.0\n#import \"@tw/typst-blank:1.0.0\": thesis\n\n#let config = (\n  kind: \"Paper\",\n  lang: \"en\",\n  title: \"Experience Certificate\",\n  subtitle: none,\n  author: \"Lena Hoffmann\",\n  email: \"l.hoffmann@uni-muenster.de\",\n  university: \"University of Münster\",\n  submission: datetime(year: 2026, month: 12, day: 26),\n  abstract: none,\n  front-matter: (:),\n  body-font: auto,\n  body-size: 11,\n  citation-style: \"ieee\",\n)\n";

const CERTIFICATE_MAIN_TYP: &str =
    "#import \"template.typ\": config, thesis\n#show: thesis.with(..config)\n\n#include \"start.typ\"\n";

const CERTIFICATE_REFS_BIB: &str = "% Add references here.\n";

fn ts(text: &str) -> DateTime<Utc> {
    text.parse().expect("valid seed timestamp")
}

fn block(
    id: &str,
    name: &str,
    syntax: BlockSyntax,
    text: &str,
    fields: Vec<BlockField>,
    created: &str,
    updated: &str,
) -> Block {
    Block {
        id: id.to_string(),
        name: name.to_string(),
        syntax,
        language: "en".to_string(),
        text: text.to_string(),
        fields,
        created: ts(created),
        updated: ts(updated),
    }
}

/// The four demo blocks: Author bio, Methods: participants (Typst),
/// Declaration of originality and Experience certificate with fields.
pub fn demo_blocks() -> Vec<(&'static str, Block)> {
    vec![
        (
            "author-bio.toml",
            block(
                "01JC8ZK6Q3MZ2T5YH0A1B2C3D3",
                "Author bio",
                BlockSyntax::Plain,
                "Lena Hoffmann is a master’s student in computer science at the University of Münster. Her research interests include retrieval-augmented language models, dense retrieval and the evaluation of generated answers.",
                vec![],
                "2026-10-28T09:15:00Z",
                "2026-10-28T09:15:00Z",
            ),
        ),
        (
            "methods-participants.toml",
            block(
                "01JC8ZK6Q3MZ2T5YH0A1B2C3D4",
                "Methods: participants",
                BlockSyntax::Typst,
                "Twenty-four participants (13 women, 11 men) were recruited from the university’s participant pool. Their mean age was $29.4$ years ($sigma = 6.1$), and all gave written informed consent before taking part.",
                vec![],
                "2026-11-02T14:40:00Z",
                "2026-11-02T14:40:00Z",
            ),
        ),
        (
            "declaration-of-originality.toml",
            block(
                "01JC8ZK6Q3MZ2T5YH0A1B2C3D5",
                "Declaration of originality",
                BlockSyntax::Plain,
                "I hereby declare that this thesis is my own work and that I have not used any sources or aids other than those stated. All passages taken from published or unpublished works are marked as such.",
                vec![],
                "2026-10-30T11:05:00Z",
                "2026-10-30T11:05:00Z",
            ),
        ),
        (
            "experience-certificate.toml",
            block(
                "01JC8ZK6Q3MZ2T5YH0A1B2C3D6",
                "Experience certificate",
                BlockSyntax::Plain,
                "This is to certify that ⟦Name⟧ served as ⟦Designation⟧ at our school from ⟦Service period⟧. During this time, all duties were carried out reliably and with great care.",
                vec![
                    BlockField { name: "Name".into(), default: None },
                    BlockField { name: "Designation".into(), default: Some("Assistant Teacher".into()) },
                    BlockField { name: "Service period".into(), default: None },
                ],
                "2026-11-04T16:20:00Z",
                "2026-11-05T13:36:00Z",
            ),
        ),
    ]
}

/// Write the demo blocks into `<data>/blocks/`. Called once by the demo seed.
pub fn seed(paths: &Paths) -> AppResult<()> {
    let dir = paths.blocks();
    for (file, block) in demo_blocks() {
        tw_core::fsutil::write_atomic(&dir.join(file), to_toml(&block).as_bytes())?;
    }
    Ok(())
}

fn write(root: &Path, rel: &str, contents: &str) -> AppResult<()> {
    let path = root.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, contents)?;
    Ok(())
}

fn clear_blocks(dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dir)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let path = e.path();
        if path.is_file() {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn write_block(dir: &Path, file: &str, block: &Block) -> AppResult<()> {
    tw_core::fsutil::write_atomic(&dir.join(file), to_toml(block).as_bytes())?;
    Ok(())
}

fn latex_block(id: &str, name: &str, text: &str) -> Block {
    block(id, name, BlockSyntax::Latex, text, vec![], "2026-11-04T10:00:00Z", "2026-11-04T10:00:00Z")
}

/// Deep-link states of the block menu (19A-empty, 19A-damaged, 19A-latex).
/// Standard demo blocks for every other screen; nothing changes without a screen
/// (a normal `--demo` run keeps blocks the writer saved).
pub fn apply_screen(paths: &Paths, screen: Option<&str>) -> AppResult<()> {
    let Some(screen) = screen else { return Ok(()) };
    let dir = paths.blocks();
    clear_blocks(&dir)?;
    if screen != "19A-empty" {
        for (file, block) in demo_blocks() {
            write_block(&dir, file, &block)?;
        }
    }
    match screen {
        "19A-damaged" => {
            write(&dir, "cover-letter-opening.toml", "schema = 1\nname = \"Cover letter\"\nthis is damaged [[[\n")?;
            write(
                &dir,
                "reply-to-reviewers.toml",
                "schema = 2\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3E1\"\nname = \"Reply to reviewers\"\n",
            )?;
        }
        "19A-latex" => {
            for (i, (name, text)) in [
                ("LaTeX table", "\\begin{tabular}{ll}\nA & B \\\\\n\\end{tabular}"),
                ("LaTeX equation", "\\begin{equation}\nE = mc^2\n\\end{equation}"),
                ("LaTeX figure", "\\begin{figure}\n\\centering\n\\caption{Example}\n\\end{figure}"),
            ]
            .iter()
            .enumerate()
            {
                let b = latex_block(&format!("01JC8ZK6Q3MZ2T5YH0A1B2C4A{i}"), name, text);
                write_block(&dir, &format!("latex-block-{i}.toml"), &b)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// State of the one-page certificate project (only 19C and 19A-none use it).
pub fn apply_certificate_state(paths: &Paths, store: &Store, screen: Option<&str>) -> AppResult<()> {
    let root = paths.projects_default.join(CERTIFICATE_PROJECT_FOLDER);
    let id: tw_core::ProjectId = CERTIFICATE_PROJECT_ID.parse()?;
    let needed = matches!(screen, Some("19C") | Some("19A-none"));
    if !needed {
        store.remove_project(id)?;
        if root.exists() {
            std::fs::remove_dir_all(&root)?;
        }
        return Ok(());
    }
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    std::fs::create_dir_all(&root)?;
    write(&root, "template.typ", CERTIFICATE_TEMPLATE_TYP)?;
    write(&root, "main.typ", CERTIFICATE_MAIN_TYP)?;
    write(&root, CERTIFICATE_BODY_FILE, CERTIFICATE_START_TYP)?;
    write(&root, "refs.bib", CERTIFICATE_REFS_BIB)?;
    let now: DateTime<Utc> = "2026-11-05T09:30:00Z".parse().expect("valid time");
    let manifest = Manifest {
        schema: 1,
        id,
        title: "Experience Certificate".into(),
        short_title: Some("One-page document".into()),
        kind: ProjectKind::Paper,
        status: ProjectStatus::Writing,
        language: tw_core::project::Language::En,
        field: Some("Informatics".into()),
        due: None,
        page_limit: None,
        created: now,
        engine: EngineSpec { kind: EngineKind::Typst, version: "0.15.1".into(), main: "main.typ".into(), latex: None },
        template: TemplateRef { id: "typst-blank".into(), version: "1.0.0".into(), variant: None },
        outline: Outline {
            chapters: vec![Chapter {
                file: CERTIFICATE_BODY_FILE.into(),
                title: "Experience Certificate".into(),
                target_words: None,
                done: false,
            }],
        },
        vcs: Default::default(),
        export: Default::default(),
        collections: vec![],
        extra: Default::default(),
    };
    write(&root, MANIFEST_FILE, &manifest.to_toml()?)?;
    // Let the open path helper validate the folder before it enters the registry.
    let _ = Project::open(&root)?;
    let summary = store.reindex_and_upsert(&root)?;
    store.touch_project(summary.id, now)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use templates::blocks::{BlockEntry, list};

    #[test]
    fn seeds_four_valid_demo_blocks() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        seed(&paths).unwrap();
        let entries = list(&paths.blocks());
        let blocks: Vec<_> = entries
            .iter()
            .filter_map(|e| match e {
                BlockEntry::Block { block, .. } => Some(block),
                _ => None,
            })
            .collect();
        assert_eq!(blocks.len(), 4, "{entries:?}");
        let names: Vec<_> = blocks.iter().map(|b| b.name.as_str()).collect();
        for name in ["Author bio", "Methods: participants", "Declaration of originality", "Experience certificate"] {
            assert!(names.contains(&name), "{names:?}");
        }
        let methods = blocks.iter().find(|b| b.name == "Methods: participants").unwrap();
        assert_eq!(methods.syntax, BlockSyntax::Typst);
        let cert = blocks.iter().find(|b| b.name == "Experience certificate").unwrap();
        assert_eq!(cert.syntax, BlockSyntax::Plain);
        let fields: Vec<_> = cert.fields.iter().map(|f| (f.name.as_str(), f.default.as_deref())).collect();
        assert_eq!(fields, vec![("Name", None), ("Designation", Some("Assistant Teacher")), ("Service period", None)]);
    }

    #[test]
    fn screen_states_cover_empty_damaged_latex_and_standard() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        seed(&paths).unwrap();
        apply_screen(&paths, Some("19A-empty")).unwrap();
        assert!(list(&paths.blocks()).is_empty());
        apply_screen(&paths, Some("19A-damaged")).unwrap();
        let entries = list(&paths.blocks());
        assert_eq!(entries.iter().filter(|e| matches!(e, BlockEntry::Block { .. })).count(), 4);
        assert_eq!(entries.iter().filter(|e| matches!(e, BlockEntry::Damaged { .. })).count(), 1);
        assert_eq!(
            entries
                .iter()
                .filter(|e| matches!(e, BlockEntry::Newer { name: Some(n), .. } if n == "Reply to reviewers"))
                .count(),
            1
        );
        apply_screen(&paths, Some("19A-latex")).unwrap();
        let entries = list(&paths.blocks());
        assert_eq!(
            entries
                .iter()
                .filter(|e| matches!(e, BlockEntry::Block { block, .. } if block.syntax == BlockSyntax::Latex))
                .count(),
            3
        );
        apply_screen(&paths, Some("19A")).unwrap();
        assert_eq!(list(&paths.blocks()).len(), 4);
        // Without a screen the writer's blocks stay untouched.
        write_block(&paths.blocks(), "mine.toml", &latex_block("01JC8ZK6Q3MZ2T5YH0A1B2C4M0", "Mine", "x")).unwrap();
        apply_screen(&paths, None).unwrap();
        assert_eq!(list(&paths.blocks()).len(), 5);
    }

    #[test]
    fn certificate_project_exists_only_for_19c_and_19a_none() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = Store::open(&paths.db()).unwrap();
        apply_certificate_state(&paths, &store, Some("19C")).unwrap();
        let root = paths.projects_default.join(CERTIFICATE_PROJECT_FOLDER);
        assert!(root.join(MANIFEST_FILE).is_file());
        let manifest = Project::open(&root).unwrap().manifest;
        assert_eq!(manifest.title, "Experience Certificate");
        assert_eq!(manifest.template.id, "typst-blank");
        assert_eq!(manifest.short_title.as_deref(), Some("One-page document"));
        assert!(store.require_project(CERTIFICATE_PROJECT_ID.parse().unwrap()).is_ok());
        assert!(root.join(CERTIFICATE_BODY_FILE).is_file());
        apply_certificate_state(&paths, &store, Some("19A")).unwrap();
        assert!(!root.exists());
        assert!(store.require_project(CERTIFICATE_PROJECT_ID.parse().unwrap()).is_err());
    }
}
