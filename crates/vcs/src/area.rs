//! The three history areas of a project (Issue 4 revised §1.2). Every project file belongs to
//! exactly one area or is never committed; everything else in the app asks [`Area::of`].
//!
//! | Area | Paths |
//! |---|---|
//! | Writing | every project file not listed below (`thesis.toml`, `*.typ`, `chapters/**`, `figures/**`, …) |
//! | Notes | `notes/**` (notes and paper notes under `notes/papers/`) |
//! | Papers | `library/papers/*.toml`, `library/collections.toml`, `refs.bib` |
//! | never committed | `library/pdf/**`, any other `library/**`, `exports/**`, `.thesis/**`, `.git/**`, `.DS_Store` |

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Area {
    Writing,
    Notes,
    Papers,
}

impl Area {
    pub const ALL: [Area; 3] = [Area::Writing, Area::Notes, Area::Papers];

    /// A damaged-file backup (`thesis.toml.bak`, `*.toml.corrupt`): recovery
    /// artifacts that never reach git.
    pub fn is_toml_backup(path: &str) -> bool {
        path.ends_with(".toml.bak") || path.ends_with(".toml.corrupt")
    }

    /// The area of a project-relative path (`/` separators; a leading `./` is ignored).
    /// `None` = never committed.
    pub fn of(path: &str) -> Option<Area> {
        let p = path.trim_start_matches("./");
        let file = p.rsplit('/').next().unwrap_or(p);
        if p.is_empty() || file == ".DS_Store" || Self::is_toml_backup(file) {
            return None;
        }
        let first = p.split('/').next().unwrap_or(p);
        match first {
            "exports" | ".thesis" | ".git" => None,
            "notes" => Some(Area::Notes),
            "refs.bib" => Some(Area::Papers),
            "library" => {
                let rest = p["library".len()..].trim_start_matches('/');
                if rest == "collections.toml" {
                    Some(Area::Papers)
                } else if let Some(name) = rest.strip_prefix("papers/") {
                    (!name.contains('/') && name.ends_with(".toml")).then_some(Area::Papers)
                } else {
                    None
                }
            }
            _ => Some(Area::Writing),
        }
    }

    /// Git pathspecs for `git log -- <paths>` / staging. Writing is "everything else", so its
    /// pathspec excludes the other areas and the never-committed paths.
    pub fn pathspecs(self) -> &'static [&'static str] {
        match self {
            Area::Notes => &["notes/"],
            Area::Papers => &["library/papers/*.toml", "library/collections.toml", "refs.bib"],
            Area::Writing => &[
                ".",
                ":(exclude)notes/",
                ":(exclude)library/",
                ":(exclude)refs.bib",
                ":(exclude)exports/",
                ":(exclude).thesis/",
            ],
        }
    }

    /// Commit subject prefix and tab label ("Writing").
    pub fn label(self) -> &'static str {
        match self {
            Area::Writing => "Writing",
            Area::Notes => "Notes",
            Area::Papers => "Papers",
        }
    }

    /// `Thesis-Area` trailer value (`writing` / `notes` / `papers`).
    pub fn key(self) -> &'static str {
        match self {
            Area::Writing => "writing",
            Area::Notes => "notes",
            Area::Papers => "papers",
        }
    }

    pub fn from_key(key: &str) -> Option<Area> {
        Area::ALL.into_iter().find(|a| a.key() == key)
    }

    /// Index into per-area arrays (`Writing` 0, `Notes` 1, `Papers` 2).
    pub fn index(self) -> usize {
        match self {
            Area::Writing => 0,
            Area::Notes => 1,
            Area::Papers => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Area::{self, *};

    #[test]
    fn maps_every_kind_of_path() {
        let cases: &[(&str, Option<Area>)] = &[
            ("thesis.toml", Some(Writing)),
            ("main.typ", Some(Writing)),
            ("template.typ", Some(Writing)),
            ("chapters/03-retrieval.typ", Some(Writing)),
            ("main.tex", Some(Writing)),
            ("chapters/01-introduction.tex", Some(Writing)),
            ("settings.tex", Some(Writing)),
            ("acl.sty", Some(Writing)),
            ("custom.cls", Some(Writing)),
            ("plain.bst", Some(Writing)),
            ("figures/pipeline.svg", Some(Writing)),
            ("data/results.csv", Some(Writing)),
            (".gitignore", Some(Writing)),
            ("notes/01JC.md", Some(Notes)),
            ("notes/sub/x.md", Some(Notes)),
            ("refs.bib", Some(Papers)),
            ("library/papers/abernathy2020selecting.toml", Some(Papers)),
            ("library/collections.toml", Some(Papers)),
            ("./library/collections.toml", Some(Papers)),
            ("library/pdf/ab12.pdf", None),
            ("library/papers/sub/x.toml", None),
            ("library/papers/x.json", None),
            ("library/cache.db", None),
            ("exports/Thesis_v22.pdf", None),
            (".thesis/state.json", None),
            (".git/HEAD", None),
            (".DS_Store", None),
            ("chapters/.DS_Store", None),
            ("thesis.toml.bak", None),
            ("thesis.toml.corrupt", None),
            ("library/papers/abernathy2020selecting.toml.bak", None),
            ("library/papers/abernathy2020selecting.toml.corrupt", None),
            ("", None),
        ];
        for (path, want) in cases {
            assert_eq!(Area::of(path), *want, "{path}");
        }
    }

    #[test]
    fn keys_round_trip() {
        for a in Area::ALL {
            assert_eq!(Area::from_key(a.key()), Some(a));
        }
        assert_eq!(Area::from_key("everything"), None);
    }
}
