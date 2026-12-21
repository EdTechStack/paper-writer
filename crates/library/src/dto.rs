//! Model → view conversions shared by the index (`store::library`) and `crates/app`.

use crate::model::{Attachment, Author, Highlight, PaperFile, Reading};
use crate::view::{AttachmentDto, AttachmentStatus, HighlightDto, ReadingDto, UsageDto};

/// "Abernathy, Ferraro, Hargrove, et al." (library rows): up to three family names.
pub fn authors_short(authors: &[Author]) -> String {
    let names: Vec<&str> = authors.iter().take(3).map(|a| a.family.trim()).collect();
    let mut s = names.join(", ");
    if authors.len() > 3 {
        s.push_str(", et al.");
    }
    s
}

/// "Corrigan et al." / "Corrigan and Vogel" / "Corrigan" (citations, reader header).
pub fn authors_etal(authors: &[Author]) -> String {
    match authors {
        [] => String::new(),
        [a] => a.family.trim().to_string(),
        [a, b] => format!("{} and {}", a.family.trim(), b.family.trim()),
        [a, ..] => format!("{} et al.", a.family.trim()),
    }
}

/// Every name for search (`Dario Abernathy Sven Ferraro …`).
pub fn authors_search_text(authors: &[Author]) -> String {
    authors
        .iter()
        .map(|a| match &a.given {
            Some(g) => format!("{g} {}", a.family),
            None => a.family.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `@key` mentions in free text (highlight notes), in order, deduplicated.
pub fn cite_mentions(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('@') {
        let before_ok = i == 0 || !rest[..i].chars().last().is_some_and(|c| c.is_alphanumeric());
        let after = &rest[i + 1..];
        let len = after
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.')))
            .map_or(after.len(), |(j, _)| j);
        let key = after[..len].trim_end_matches(['.', ':']);
        if before_ok
            && !key.is_empty()
            && key.starts_with(|c: char| c.is_ascii_alphabetic())
            && !out.iter().any(|k| k == key)
        {
            out.push(key.to_string());
        }
        rest = &after[len..];
    }
    out
}

pub fn reading_dto(r: &Reading) -> ReadingDto {
    ReadingDto {
        state: r.state,
        page: r.page,
        max_page: r.max_page,
        percent: r.percent,
        last_opened: r.last_opened,
        seconds_read: r.seconds_read,
        queue_position: r.queue_position,
    }
}

pub fn attachment_dto(a: &Attachment, status: AttachmentStatus) -> AttachmentDto {
    AttachmentDto {
        sha: a.sha.clone(),
        label: a.label.clone(),
        pages: a.pages,
        primary: a.primary,
        source_url: a.source_url.clone(),
        file_name: a.file_name.clone(),
        status,
    }
}

/// `used_in` is resolved by the caller (manuscript anchors → labels/lines).
pub fn highlight_dto(h: &Highlight, citekey: &str, used_in: Vec<UsageDto>) -> HighlightDto {
    HighlightDto {
        id: h.id.clone(),
        citekey: citekey.to_string(),
        page: h.page,
        color: h.color,
        kind: h.kind,
        text: h.text.clone(),
        rects: h.rects.iter().map(|r| pdf::Rect { x0: r[0], y0: r[1], x1: r[2], y1: r[3] }).collect(),
        section: h.section.clone(),
        note: h.note.clone(),
        note_cites: h.note.as_deref().map(cite_mentions).unwrap_or_default(),
        used_in,
        created: h.created,
        edited: h.edited,
        not_found: h.not_found,
    }
}

/// Highlights in reading order (page, then top of the first rect, then creation).
pub fn sorted_highlights(p: &PaperFile) -> Vec<&Highlight> {
    let mut hs: Vec<&Highlight> = p.highlights.iter().collect();
    hs.sort_by(|a, b| {
        let ya = a.rects.first().map_or(0.0, |r| r[1]);
        let yb = b.rects.first().map_or(0.0, |r| r[1]);
        a.page.cmp(&b.page).then(ya.total_cmp(&yb)).then(a.created.cmp(&b.created))
    });
    hs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn au(names: &[&str]) -> Vec<Author> {
        names.iter().map(|n| Author { family: (*n).into(), given: Some("X".into()) }).collect()
    }

    #[test]
    fn author_lines() {
        assert_eq!(
            authors_short(&au(&["Abernathy", "Ferraro", "Hargrove", "Jessup"])),
            "Abernathy, Ferraro, Hargrove, et al."
        );
        assert_eq!(authors_short(&au(&["Abernathy", "Ferraro"])), "Abernathy, Ferraro");
        assert_eq!(authors_etal(&au(&["Corrigan", "Vogel", "Costa"])), "Corrigan et al.");
        assert_eq!(authors_etal(&au(&["Corrigan", "Vogel"])), "Corrigan and Vogel");
        assert_eq!(authors_etal(&[]), "");
    }

    #[test]
    fn mentions() {
        assert_eq!(
            cite_mentions(
                "Retriever = Dune — cf. Ballard 2020 @ballard2020twotower. Also @bellweather2020hidden, mail@x.org, @ballard2020twotower"
            ),
            ["ballard2020twotower", "bellweather2020hidden"]
        );
    }
}
