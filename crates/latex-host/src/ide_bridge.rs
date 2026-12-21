//! `Autocomplete` / `Tooltip` / `Definition` answered via `latex_tools::ide`.
//!
//! The host passes the project index (files, cite keys, packages, assets); the
//! functions here only translate the editor types into the engine protocol. The
//! LaTeX tooling is best effort: `None` when nothing is under the cursor.

use engine_host::protocol::CompletionKind as ProtocolKind;
use engine_host::protocol::{CompletionItem, Completions, Tooltip};
use engine_host::{Response, SourcePos};
use latex_tools::ide::{self, CompletionKind as IdeKind, ProjectIndex};

pub fn autocomplete(index: &ProjectIndex, path: &str, text: &str, offset: u32, explicit: bool) -> Response {
    let _ = explicit;
    let Some(completions) = ide::complete(index, path, text, offset as usize) else {
        return Response::Completions(None::<Completions>);
    };
    Response::Completions(Some(Completions {
        from: completions.from.min(u32::MAX as usize) as u32,
        items: completions
            .items
            .into_iter()
            .map(|item| CompletionItem {
                kind: kind(item.kind),
                label: item.label.clone(),
                apply: (item.apply != item.label).then_some(item.apply),
                detail: item.detail,
            })
            .collect(),
    }))
}

pub fn tooltip(index: &ProjectIndex, path: &str, text: &str, offset: u32) -> Response {
    Response::Tooltip(ide::tooltip(index, path, text, offset as usize).map(Tooltip::Text))
}

pub fn definition(index: &ProjectIndex, path: &str, text: &str, offset: u32) -> Response {
    Response::Definition(ide::definition(index, path, text, offset as usize).map(|location| SourcePos {
        path: location.path,
        package: None,
        offset: location.range.start.min(u32::MAX as usize) as u32,
    }))
}

fn kind(kind: IdeKind) -> ProtocolKind {
    match kind {
        IdeKind::Command => ProtocolKind::Func,
        IdeKind::Environment => ProtocolKind::Syntax,
        IdeKind::Label | IdeKind::Cite => ProtocolKind::Label,
        IdeKind::File => ProtocolKind::Path,
        IdeKind::Package => ProtocolKind::Package,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_host::protocol::CompletionKind as ProtocolKind;

    fn index() -> ProjectIndex {
        ProjectIndex {
            files: vec![
                ("main.tex".into(), "\\input{chapters/intro}".into()),
                ("chapters/intro.tex".into(), "\\chapter{Intro}\\label{ch:intro}\n".into()),
            ],
            cite_keys: vec![("abernathy2020selecting".into(), "Abernathy 2020 · RAG".into())],
            packages: vec!["siunitx".into()],
            assets: vec!["figures/plot.png".into()],
        }
    }

    #[test]
    fn empty_index_answers_without_panicking() {
        let index = ProjectIndex::default();
        let response = autocomplete(&index, "main.tex", "\\", 1, true);
        assert!(matches!(response, Response::Completions(_)));
        assert!(matches!(tooltip(&index, "main.tex", "x", 0), Response::Tooltip(_)));
        assert!(matches!(definition(&index, "main.tex", "x", 0), Response::Definition(_)));
    }

    #[test]
    fn completion_maps_to_protocol_kinds() {
        let text = "\\autocite{aber";
        let Response::Completions(Some(completions)) =
            autocomplete(&index(), "main.tex", text, text.len() as u32, true)
        else {
            panic!("expected cite completions")
        };
        assert_eq!(completions.from as usize, text.len() - "aber".len());
        let item = completions.items.iter().find(|i| i.label == "abernathy2020selecting").expect("cite item");
        assert_eq!(item.kind, ProtocolKind::Label);
        assert!(!completions.items.is_empty());

        let text = "\\sec";
        let Response::Completions(Some(completions)) =
            autocomplete(&index(), "main.tex", text, text.len() as u32, true)
        else {
            panic!("expected command completions")
        };
        assert!(completions.items.iter().any(|i| i.label == "\\section" && i.kind == ProtocolKind::Func));
    }

    #[test]
    fn tooltip_and_definition_use_the_project_index() {
        let text = "\\chapter{Here}\\ref{ch:intro}";
        let offset = text.find("ch:intro").unwrap() as u32;
        let Response::Tooltip(Some(engine_host::protocol::Tooltip::Text(hover))) =
            tooltip(&index(), "main.tex", text, offset)
        else {
            panic!("expected tooltip")
        };
        assert!(hover.contains("Intro"), "{hover}");

        let Response::Definition(Some(pos)) = definition(&index(), "main.tex", text, offset) else {
            panic!("expected definition")
        };
        assert_eq!(pos.path, "chapters/intro.tex");
        assert_eq!(&"\\chapter{Intro}\\label{ch:intro}\n"[pos.offset as usize..], "\\label{ch:intro}\n");
    }
}
