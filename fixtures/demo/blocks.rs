//! Demo blocks (Issue 12 §5): four saved blocks for the 19A/19B boards. They
//! live in `<data>/blocks/` like every block, never in a project.

use chrono::{DateTime, Utc};
use templates::blocks::{Block, BlockField, BlockSyntax, to_toml};
use tw_core::{AppResult, Paths};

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
        assert_eq!(
            fields,
            vec![("Name", None), ("Designation", Some("Assistant Teacher")), ("Service period", None)]
        );
    }
}
