//! Citation context for an insertion (Issue 11 §1): reads the live text of the
//! open project (open buffers first, else disk) and answers what the UI needs to
//! build a citation or quote for the target file.

use templates::config::{self, ConfigValue};
use templates::package::TemplateManifest;
use tw_core::citation::{self, BibPackage, CiteContext, CiteSyntax, PageWording};
use tw_core::project::{Language, Manifest};
use tw_core::{AppResult, ProjectId};

use crate::services::frontmatter::{read_manifest, template_manifest};
use crate::state::AppState;

/// Context for inserting into `path` (target file decides Typst or LaTeX).
/// An empty `path` reads the project's main file (e.g. copying cite keys before
/// the first chapter exists).
pub async fn context(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<CiteContext> {
    let session = state.write.get(state, project_id)?;
    let project = read_manifest(session.root())?;
    let template =
        template_manifest(state.components.components_dir(), &project.template.id, &project.template.version)
            .ok()
            .map(|(m, _)| m);
    let target = if path.trim().is_empty() {
        let main = project.engine.main.trim();
        if main.is_empty() { "main.typ".to_string() } else { main.to_string() }
    } else {
        path.to_string()
    };
    if target.ends_with(".tex") {
        latex_context(&session, &project, template.as_ref()).await
    } else {
        typst_context(&session, &project, template.as_ref()).await
    }
}

fn project_language(project: &Manifest) -> String {
    match project.language {
        Language::De => "de".into(),
        _ => "en".into(),
    }
}

async fn typst_context(
    session: &crate::services::write::WriteSession,
    project: &Manifest,
    template: Option<&TemplateManifest>,
) -> AppResult<CiteContext> {
    let text = session.text_opt("template.typ").await.unwrap_or_default();
    let doc = config::parse_config(&text).ok();
    let style = doc
        .as_ref()
        .and_then(|d| d.get("citation-style"))
        .and_then(|e| match &e.value {
            ConfigValue::Str(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            ConfigValue::Path(p) if !p.trim().is_empty() => Some(citation::style_id_from_path(p.trim())),
            _ => None,
        })
        .or_else(|| template.and_then(|t| t.typography.as_ref()).and_then(|ty| ty.citation_styles.first().cloned()))
        .unwrap_or_else(|| "ieee".into());
    let language = doc
        .as_ref()
        .and_then(|d| d.get("lang"))
        .and_then(|e| match &e.value {
            ConfigValue::Str(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_else(|| project_language(project));
    Ok(CiteContext {
        syntax: CiteSyntax::Typst,
        bib_package: None,
        csquotes: false,
        page_wording: citation::page_wording(&style),
        style,
        language,
    })
}

async fn latex_context(
    session: &crate::services::write::WriteSession,
    project: &Manifest,
    template: Option<&TemplateManifest>,
) -> AppResult<CiteContext> {
    let main_path = if project.engine.main.ends_with(".tex") { project.engine.main.clone() } else { "main.tex".into() };
    let main = session.text_opt(&main_path).await.unwrap_or_default();
    let settings_path =
        template.and_then(|t| t.latex.as_ref()).map(|l| l.settings.clone()).unwrap_or_else(|| "settings.tex".into());
    let settings_text = session.text_opt(&settings_path).await.unwrap_or_default();
    let settings = templates::latex_config::parse(&settings_text);

    // A local package (`twthesis.sty`, `twacl.sty`) brings its own packages and
    // classes into the preamble analysis.
    let mut preamble_text = main.clone();
    for package in latex_tools::preamble::packages(&main) {
        if package.is_empty() || !package.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        if let Some(sty) = session.text_opt(&format!("{package}.sty")).await {
            preamble_text.push('\n');
            preamble_text.push_str(&sty);
        }
    }

    let package = if latex_tools::preamble::uses_biblatex(&preamble_text) {
        BibPackage::Biblatex
    } else if latex_tools::preamble::uses_natbib(&preamble_text) {
        BibPackage::Natbib
    } else {
        BibPackage::None
    };
    let csquotes = latex_tools::preamble::uses_csquotes(&preamble_text);
    let style = template
        .and_then(|t| t.fixed_citation_style())
        .map(str::to_string)
        .or_else(|| settings.text("citation-style").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
        .or_else(|| latex_tools::preamble::citation_style(&main))
        .unwrap_or_else(|| "plain".into());
    let language = settings
        .text("document-language")
        .map(str::to_string)
        .or_else(|| settings.text("lang").and_then(latex_language))
        .unwrap_or_else(|| project_language(project));
    let page_wording = if package == BibPackage::Biblatex { PageWording::Bare } else { citation::page_wording(&style) };
    Ok(CiteContext { syntax: CiteSyntax::Latex, bib_package: Some(package), csquotes, page_wording, style, language })
}

fn latex_language(value: &str) -> Option<String> {
    let lower = value.trim().to_ascii_lowercase();
    if lower.contains("german") {
        Some("de".into())
    } else if lower.contains("english") {
        Some("en".into())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::frontmatter::tests::demo;
    use crate::services::write::EditOrigin;
    use tw_core::citation::{BibPackage, PageWording};

    fn edit(text: &str, needle: &str, replacement: &str) -> doc_tools::Edit {
        let at = text.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        doc_tools::Edit { range: at..at + needle.len(), text: replacement.into() }
    }

    #[tokio::test]
    async fn reads_the_typst_demo_and_follows_a_live_edit() {
        let d = demo();
        let c = context(&d.state, d.thesis, "chapters/03-retrieval.typ").await.unwrap();
        assert_eq!(c.syntax, CiteSyntax::Typst);
        assert_eq!(c.bib_package, None);
        assert!(!c.csquotes);
        assert_eq!(c.style, "ieee");
        assert_eq!(c.page_wording, PageWording::Labelled);
        assert_eq!(c.language, "en");

        let session = d.state.write.get(&d.state, d.thesis).unwrap();
        let (text, _) = session.text("template.typ").await.unwrap();
        let next = doc_tools::apply_edits(
            &text,
            &[
                edit(&text, "citation-style: \"ieee\"", "citation-style: \"chicago-author-date\""),
                edit(&text, "lang: \"en\"", "lang: \"de\""),
            ],
        );
        let (_, rev) = session.text("template.typ").await.unwrap();
        session
            .apply_edits(
                "template.typ",
                vec![doc_tools::Edit { range: 0..text.len(), text: next }],
                EditOrigin::FrontMatter,
            )
            .await
            .unwrap();
        assert!(session.text("template.typ").await.unwrap().1 > rev);
        let c = context(&d.state, d.thesis, "chapters/03-retrieval.typ").await.unwrap();
        assert_eq!(c.style, "chicago-author-date");
        assert_eq!(c.page_wording, PageWording::Bare);
        assert_eq!(c.language, "de");
    }

    #[tokio::test]
    async fn new_project_uses_the_settings_default_style() {
        use tw_core::project::{CreateProjectParams, EngineKind, Language, ProjectKind};
        let d = demo();
        let out = d._tmp.path().join("new-projects");
        std::fs::create_dir_all(&out).unwrap();
        let params = |title: &str| CreateProjectParams {
            title: title.into(),
            kind: ProjectKind::Paper,
            engine: EngineKind::Typst,
            template_id: "plain-report".into(),
            template_variant: None,
            field: None,
            due: None,
            language: Language::En,
            location: Some(out.clone()),
            github: None,
            citation_style: None,
            body_font: None,
            body_size: None,
            parts: None,
            page_limit: None,
            abstract_languages: None,
        };
        let s = crate::services::projects::create(&d.state, params("Default style")).await.unwrap();
        let t = std::fs::read_to_string(std::path::Path::new(&s.path).join("template.typ")).unwrap();
        assert!(t.contains("  citation-style: \"ieee\",\n"), "template default unchanged");
        d.state.settings.write().unwrap().citations.default_style = Some("apa".into());
        let s = crate::services::projects::create(&d.state, params("Apa style")).await.unwrap();
        let t = std::fs::read_to_string(std::path::Path::new(&s.path).join("template.typ")).unwrap();
        assert!(t.contains("  citation-style: \"apa\",\n"), "{t}");
    }

    #[tokio::test]
    async fn empty_target_reads_the_main_file() {
        let d = demo();
        let typst = context(&d.state, d.thesis, "").await.unwrap();
        assert_eq!(typst.syntax, CiteSyntax::Typst);
        assert_eq!(typst.style, "ieee");
        let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
        let latex = context(&d.state, id, "").await.unwrap();
        assert_eq!(latex.syntax, CiteSyntax::Latex);
        assert_eq!(latex.bib_package, Some(BibPackage::Biblatex));
        assert_eq!(latex.style, "numeric");
    }

    #[tokio::test]
    async fn follows_a_latex_preamble_edit() {
        let d = demo();
        let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
        let path = "chapters/02-sparse-retrieval.tex";
        let c = context(&d.state, id, path).await.unwrap();
        assert_eq!(c.syntax, CiteSyntax::Latex);
        assert_eq!(c.bib_package, Some(BibPackage::Biblatex));
        assert!(c.csquotes);
        assert_eq!(c.style, "numeric");
        assert_eq!(c.page_wording, PageWording::Bare);
        assert_eq!(c.language, "en");

        // Edit the open buffer (not the file on disk): style and csquotes change.
        let session = d.state.write.get(&d.state, id).unwrap();
        let (text, _) = session.text("main.tex").await.unwrap();
        let csquotes = "\\usepackage{csquotes}\n";
        session
            .apply_edits(
                "main.tex",
                vec![edit(&text, "style=numeric", "style=apa"), edit(&text, csquotes, "")],
                EditOrigin::FrontMatter,
            )
            .await
            .unwrap();
        let c = context(&d.state, id, path).await.unwrap();
        assert_eq!(c.style, "apa");
        assert_eq!(c.page_wording, PageWording::Bare, "biblatex is always bare");
        assert!(!c.csquotes);

        // Switching to natbib: the page text comes from the style table.
        let (text, _) = session.text("main.tex").await.unwrap();
        let biblatex = "\\usepackage[backend=biber,style=apa,sorting=none]{biblatex}";
        let next = doc_tools::apply_edits(
            &text,
            &[
                edit(&text, biblatex, "\\usepackage[round]{natbib}"),
                edit(&text, "\\addbibresource{refs.bib}", "\\bibliographystyle{plainnat}"),
            ],
        );
        session
            .apply_edits(
                "main.tex",
                vec![doc_tools::Edit { range: 0..text.len(), text: next }],
                EditOrigin::FrontMatter,
            )
            .await
            .unwrap();
        let c = context(&d.state, id, path).await.unwrap();
        assert_eq!(c.bib_package, Some(BibPackage::Natbib));
        assert_eq!(c.style, "plainnat");
        assert_eq!(c.page_wording, PageWording::Labelled);
        assert!(!c.csquotes);
    }
}
