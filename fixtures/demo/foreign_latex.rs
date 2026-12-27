//! Demo folder for Issue 6b: a registered foreign LaTeX project exported from Overleaf.
//! It has no `[engine.latex]`, so it opens as "needs setup" and the Set up sheet runs.
//! Two `.tex` files are main-file candidates (`main.tex` is the default).

use std::path::Path;

use chrono::{DateTime, Utc};
use tw_core::project::{
    EngineKind, EngineSpec, Language, MANIFEST_FILE, Manifest, Outline, ProjectKind, ProjectStatus, TemplateRef,
    VcsConfig,
};
use tw_core::{AppResult, ProjectId, fsutil};

pub const FOREIGN_LATEX_ID: &str = "01JC8ZK6Q3MZ2T5YH0A1B2C3DA";
pub const FOREIGN_LATEX_FOLDER: &str = "seminar-thesis-overleaf";
pub const FOREIGN_LATEX_TITLE: &str = "Seminar Thesis (Overleaf export)";

pub const FILES: &[(&str, &str)] = &[
    ("main.tex", MAIN),
    ("thesis.tex", DRAFT),
    ("chapters/01-introduction.tex", INTRODUCTION),
    ("chapters/02-method.tex", METHOD),
    ("references.bib", REFERENCES),
];

const MAIN: &str = r#"% !TEX program = pdflatex
\documentclass[11pt]{scrreprt}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage[english]{babel}
\usepackage{csquotes}
\usepackage[backend=biber,style=authoryear]{biblatex}
\addbibresource{references.bib}

\title{Seminar Thesis (Overleaf export)}
\author{Lena Hoffmann}
\date{December 2026}

\begin{document}
\maketitle
\tableofcontents

\include{chapters/01-introduction}
\include{chapters/02-method}

\printbibliography
\end{document}
"#;

const DRAFT: &str = r#"\documentclass[11pt]{report}
\usepackage[utf8]{inputenc}
\title{Seminar Thesis (older draft)}
\author{Lena Hoffmann}
\begin{document}
\maketitle
This older draft was left in the Overleaf project.
\end{document}
"#;

const INTRODUCTION: &str = r#"\chapter{Introduction}
\label{ch:introduction}
Retrieval models rank passages for a question. Sparse models match terms; dense models
compare learned vectors \parencite{ballard2020twotower}. This seminar thesis compares both
families on a small legal corpus.

The question is narrow: which model finds the right passage with less setup?
"#;

const METHOD: &str = r#"\chapter{Method}
\label{ch:method}
We index the same passages twice. The sparse index uses BM25, the dense index uses a
dual encoder \parencite{abernathy2020selecting}. Both return ten candidates per question.

We report recall at ten and the time to build each index.
"#;

const REFERENCES: &str = r#"@inproceedings{ballard2020twotower,
  author    = {Rosa Ballard and Caspar Rothwell and Nina Underhill and Ada Whitlock and Leo Avelar and Wim Engel and Hana Keller and Tariq Nyberg},
  title     = {Two-Tower Models for Open-Domain Passage Search},
  booktitle = {Proceedings of EMNLP},
  year      = {2020},
  pages     = {6372--6384}
}

@inproceedings{abernathy2020selecting,
  author    = {Dario Abernathy and Sven Ferraro and Dilip Hargrove and Omar Jessup and Bruno Marlow and Mira Oakhurst and Xenia Ravenscroft and Ivo Thornbury and Ulla Wexford and Greta Zorander and Rosa Duarte and Caspar Jung},
  title     = {Selecting Evidence before Writing Grounded Answers},
  booktitle = {Advances in Neural Information Processing Systems},
  year      = {2020},
  pages     = {4452--4467}
}
"#;

/// Write the foreign folder + a `thesis.toml` with `kind = "latex"` and no `[engine.latex]`.
pub fn write(root: &Path, created: DateTime<Utc>) -> AppResult<()> {
    for (rel, contents) in FILES {
        let path = root.join(rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, contents)?;
    }
    let manifest = Manifest {
        schema: 1,
        id: FOREIGN_LATEX_ID.parse::<ProjectId>()?,
        title: FOREIGN_LATEX_TITLE.into(),
        short_title: Some("Seminar paper".into()),
        kind: ProjectKind::SeminarReport,
        status: ProjectStatus::Writing,
        language: Language::En,
        field: Some("Informatics".into()),
        due: None,
        page_limit: None,
        created,
        engine: EngineSpec {
            kind: EngineKind::Latex,
            version: "tex-2026".into(),
            main: "main.tex".into(),
            latex: None,
        },
        template: TemplateRef { id: "custom".into(), version: "0".into(), variant: None },
        outline: Outline { chapters: Vec::new() },
        vcs: VcsConfig::default(),
        export: Default::default(),
        writing: Default::default(),
        collections: Vec::new(),
        extra: Default::default(),
    };
    fsutil::write_toml_atomic(&root.join(MANIFEST_FILE), &manifest)
}
