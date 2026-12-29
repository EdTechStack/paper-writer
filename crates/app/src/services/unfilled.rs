//! Empty block fields (Issue 12 §3): every `⟦Name⟧` marker left in the
//! project's text files is a warning, and a PDF export asks before it writes
//! one. One scan (`doc_tools::placeholders`) serves the warning list and the
//! export question.

use std::collections::HashSet;
use std::sync::Once;

use doc_tools::Lang;

use crate::commands::export::EmptyField;
use crate::services::diagnostics::{
    ProjectWarning, ProjectWarningContext, ProjectWarningProvider, register_project_warning_provider,
};
use crate::services::write::store::{str_byte_to_utf16, str_line_col};

/// Project-warning provider for unfilled fields.
pub struct UnfilledFields;

impl ProjectWarningProvider for UnfilledFields {
    fn warnings(&self, ctx: &ProjectWarningContext) -> Vec<ProjectWarning> {
        warnings_in(ctx)
    }
}

static REGISTER: Once = Once::new();

/// Register the provider once (called at app startup).
pub fn register() {
    REGISTER.call_once(|| register_project_warning_provider(Box::new(UnfilledFields)));
}

/// Friendly title of a field warning (`Fill in: Service period`).
pub fn title(name: &str) -> String {
    format!("Fill in: {name}")
}

/// Whether a diagnostic is an empty-field warning (no inline card, no underline).
pub fn is_field_warning(title: &str) -> bool {
    title.starts_with("Fill in: ")
}

/// Every field marker in the document's text files (main + includes), in
/// document order. Two markers with the same name are two warnings.
pub fn warnings_in(ctx: &ProjectWarningContext) -> Vec<ProjectWarning> {
    let mut out = Vec::new();
    for path in &ctx.document_files {
        let Some(text) = ctx.texts.get(path) else { continue };
        let Some(lang) = prose_lang(path) else { continue };
        for p in doc_tools::placeholders(lang, text) {
            out.push(ProjectWarning::new(title(&p.name), path.clone(), p.range));
        }
    }
    out
}

/// Empty fields for the export question, in document order: one entry per field
/// name (first place in the document), with the UTF-16 range to select it.
pub fn empty_fields(ctx: &ProjectWarningContext) -> Vec<EmptyField> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for path in &ctx.document_files {
        let Some(text) = ctx.texts.get(path) else { continue };
        let Some(lang) = prose_lang(path) else { continue };
        for p in doc_tools::placeholders(lang, text) {
            if !seen.insert(p.name.clone()) {
                continue;
            }
            let (line, _) = str_line_col(text, p.range.start);
            out.push(EmptyField {
                name: p.name,
                path: path.clone(),
                from: str_byte_to_utf16(text, p.range.start),
                to: str_byte_to_utf16(text, p.range.end),
                line,
            });
        }
    }
    out
}

fn prose_lang(path: &str) -> Option<Lang> {
    doc_tools::Lang::is_prose_path(path).then(|| Lang::of_path(path)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn ctx(files: &[(&str, &str)]) -> ProjectWarningContext {
        let texts = files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect::<BTreeMap<_, _>>();
        let document_files = files.iter().map(|(p, _)| p.to_string()).collect();
        ProjectWarningContext {
            root: PathBuf::from("/p"),
            files: files.iter().map(|(p, _)| p.to_string()).collect(),
            document_files,
            texts,
            latex: false,
        }
    }

    fn names(warnings: &[ProjectWarning]) -> Vec<&str> {
        warnings.iter().map(|w| w.title.as_str()).collect()
    }

    #[test]
    fn typst_fields_are_warnings_with_their_marker_range() {
        let text = "#set text(size: 11pt)\n\nThis is to certify that ⟦Name⟧ served from ⟦Service period⟧.\n";
        let warnings = warnings_in(&ctx(&[("main.typ", text)]));
        assert_eq!(names(&warnings), ["Fill in: Name", "Fill in: Service period"]);
        let at = text.find("⟦Service period⟧").unwrap();
        assert_eq!(warnings[1].range, at..at + "⟦Service period⟧".len());
        assert_eq!(warnings[1].path, "main.typ");
    }

    #[test]
    fn latex_fields_are_warnings_too() {
        let text = "\\section{Experience}\nThis is to certify that ⟦Name⟧ served from ⟦Service period⟧.\n";
        let warnings = warnings_in(&ctx(&[("main.tex", text)]));
        assert_eq!(names(&warnings), ["Fill in: Name", "Fill in: Service period"]);
    }

    #[test]
    fn same_name_twice_is_two_warnings_and_one_export_field() {
        let text = "⟦Name⟧ and again ⟦Name⟧ from ⟦Service period⟧.\n";
        let c = ctx(&[("main.typ", text)]);
        let warnings = warnings_in(&c);
        assert_eq!(names(&warnings), ["Fill in: Name", "Fill in: Name", "Fill in: Service period"]);
        let fields = empty_fields(&c);
        assert_eq!(fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Name", "Service period"]);
        assert_eq!(fields[0].line, 1);
        assert_eq!(fields[1].line, 1);
    }

    #[test]
    fn field_in_math_or_code_is_no_field() {
        let typst = "Inline $⟦x⟧$ math and `⟦raw⟧` and ```\n⟦block⟧\n```\n\n⟦Name⟧\n";
        assert_eq!(names(&warnings_in(&ctx(&[("main.typ", typst)]))), ["Fill in: Name"]);
        let latex = "Inline $⟦x⟧$ and \\verb|⟦raw⟧| and \\begin{verbatim}\n⟦block⟧\n\\end{verbatim}\n\n⟦Name⟧\n";
        assert_eq!(names(&warnings_in(&ctx(&[("main.tex", latex)]))), ["Fill in: Name"]);
    }

    #[test]
    fn field_in_an_included_file_is_found() {
        let c = ctx(&[
            ("main.typ", "#include \"chapters/start.typ\"\n"),
            ("chapters/start.typ", "From ⟦Service period⟧.\n"),
        ]);
        let warnings = warnings_in(&c);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].path, "chapters/start.typ");
        let fields = empty_fields(&c);
        assert_eq!(fields[0].path, "chapters/start.typ");
        assert_eq!(fields[0].line, 1);
    }

    #[test]
    fn lines_and_utf16_offsets_follow_unicode_text() {
        let text = "= Certificate\n\nThis is to certify that 王小明 and ⟦Name⟧.\n";
        let fields = empty_fields(&ctx(&[("main.typ", text)]));
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].line, 3);
        let at = text.find("⟦Name⟧").unwrap();
        assert_eq!(fields[0].from as usize, text[..at].encode_utf16().count());
        assert_eq!(fields[0].to as usize, text[..at + "⟦Name⟧".len()].encode_utf16().count());
    }

    #[test]
    fn non_prose_files_and_style_files_are_ignored() {
        let c = ctx(&[("refs.bib", "⟦Name⟧"), ("custom.sty", "⟦Name⟧"), ("main.typ", "⟦Name⟧")]);
        assert_eq!(warnings_in(&c).len(), 1);
        assert_eq!(empty_fields(&c).len(), 1);
    }

    #[test]
    fn only_document_files_count_in_document_order() {
        let mut c = ctx(&[
            ("main.typ", "#include \"chapters/b.typ\"\n#include \"chapters/a.typ\"\n"),
            ("chapters/a.typ", "First in folder, later in document ⟦Later⟧.\n"),
            ("chapters/b.typ", "Earlier in document ⟦Earlier⟧.\n"),
            ("notes.typ", "A loose note is not in the document ⟦Loose⟧.\n"),
        ]);
        c.document_files = vec!["main.typ".into(), "chapters/b.typ".into(), "chapters/a.typ".into()];
        let warnings = warnings_in(&c);
        assert_eq!(names(&warnings), ["Fill in: Earlier", "Fill in: Later"]);
        assert_eq!(warnings[0].path, "chapters/b.typ");
        let fields = empty_fields(&c);
        assert_eq!(
            fields.iter().map(|f| (f.name.as_str(), f.path.as_str())).collect::<Vec<_>>(),
            [("Earlier", "chapters/b.typ"), ("Later", "chapters/a.typ")]
        );
    }
}
