//! Document parts of a foreign LaTeX main file (Issue 6b): the parts written
//! in the source (abstract environment, contents, lists, appendix,
//! bibliography), toggled by commenting lines, inserted when missing, plus the
//! table-of-contents depth.

use std::ops::Range;

use crate::Edit;

/// Parts a foreign main file can hold. Generated parts without editable text
/// (contents, lists, bibliography) are form rows only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Abstract,
    Contents,
    ListOfFigures,
    ListOfTables,
    Appendix,
    Bibliography,
}

impl PartKind {
    /// Form key (matches our template's `[[front_matter]]` keys).
    pub fn key(self) -> &'static str {
        match self {
            Self::Abstract => "abstract",
            Self::Contents => "toc",
            Self::ListOfFigures => "list-of-figures",
            Self::ListOfTables => "list-of-tables",
            Self::Appendix => "appendix",
            Self::Bibliography => "bibliography",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Abstract => "Abstract",
            Self::Contents => "Table of contents",
            Self::ListOfFigures => "List of figures",
            Self::ListOfTables => "List of tables",
            Self::Appendix => "Appendix",
            Self::Bibliography => "Bibliography",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "abstract" => Some(Self::Abstract),
            "toc" => Some(Self::Contents),
            "list-of-figures" => Some(Self::ListOfFigures),
            "list-of-tables" => Some(Self::ListOfTables),
            "appendix" => Some(Self::Appendix),
            "bibliography" => Some(Self::Bibliography),
            _ => None,
        }
    }
}

/// A part found in the main file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedPart {
    pub kind: PartKind,
    /// Whole lines of the part (`\begin` … `\end` for the abstract), including
    /// the trailing newline: what the toggle comments out.
    pub range: Range<usize>,
    /// Byte offset of the part's first command (`\begin{abstract}`).
    pub offset: usize,
    /// `false` for a part commented out with `% `.
    pub enabled: bool,
}

const COMMANDS: &[(PartKind, &str)] = &[
    (PartKind::Contents, "\\tableofcontents"),
    (PartKind::ListOfFigures, "\\listoffigures"),
    (PartKind::ListOfTables, "\\listoftables"),
    (PartKind::Appendix, "\\appendix"),
    (PartKind::Bibliography, "\\printbibliography"),
];

/// Every part written in `text`, in source order.
pub fn detect(text: &str) -> Vec<DetectedPart> {
    let lines = line_ranges(text);
    let mut out: Vec<DetectedPart> = Vec::new();
    let mut abstract_start: Option<(usize, bool, usize)> = None;
    for (index, range) in lines.iter().enumerate() {
        let raw = &text[range.clone()];
        let (commented, content, lead) = strip_comment(raw);
        if abstract_start.is_none() && find_token(content, "\\begin{abstract}").is_some() {
            let at = find_token(content, "\\begin{abstract}").expect("checked");
            abstract_start = Some((index, !commented, range.start + lead + at));
        } else if let Some((start, enabled, offset)) = abstract_start
            && find_token(content, "\\end{abstract}").is_some()
        {
            out.push(DetectedPart { kind: PartKind::Abstract, range: lines[start].start..range.end, offset, enabled });
            abstract_start = None;
        }
        for (kind, command) in COMMANDS {
            if out.iter().any(|p| p.kind == *kind) {
                continue;
            }
            if find_token(content, command).is_some() {
                out.push(DetectedPart {
                    kind: *kind,
                    range: range.clone(),
                    offset: range.start + lead + find_token(content, command).expect("checked"),
                    enabled: !commented,
                });
            }
        }
        if !out.iter().any(|p| p.kind == PartKind::Bibliography) && find_token(content, "\\bibliography").is_some() {
            let at = find_token(content, "\\bibliography").expect("checked");
            out.push(DetectedPart {
                kind: PartKind::Bibliography,
                range: range.clone(),
                offset: range.start + lead + at,
                enabled: !commented,
            });
        }
    }
    if let Some((index, enabled, offset)) = abstract_start {
        out.push(DetectedPart {
            kind: PartKind::Abstract,
            range: lines[index].start..lines[index].end,
            offset,
            enabled,
        });
    }
    // The appendix covers the files included after `\appendix` too: switching it off
    // must not turn the appendix chapters into ordinary numbered ones.
    if let Some(part) = out.iter_mut().find(|p| p.kind == PartKind::Appendix) {
        let mut end = part.range.end;
        for range in lines.iter().filter(|r| r.start >= part.range.end) {
            let (_, content, _) = strip_comment(&text[range.clone()]);
            let content = content.trim();
            if content.is_empty() {
                continue;
            }
            if find_token(content, "\\input").is_some() || find_token(content, "\\include").is_some() {
                end = range.end;
                continue;
            }
            break;
        }
        part.range.end = end;
    }
    out.sort_by_key(|p| p.offset);
    out
}

/// One undoable edit that switches `kind` on or off. A missing part is inserted
/// at its usual spot when switched on.
pub fn set_part_enabled(text: &str, kind: PartKind, enabled: bool) -> Vec<Edit> {
    match detect(text).into_iter().find(|p| p.kind == kind) {
        Some(part) if part.enabled == enabled => Vec::new(),
        Some(part) => vec![Edit { range: part.range.clone(), text: toggle_block(&text[part.range], enabled) }],
        None if enabled => insert_part(text, kind),
        None => Vec::new(),
    }
}

/// Where the main text starts: the first `\input`/`\include` line of the body
/// that no part covers (the appendix's files belong to the appendix).
pub fn main_text_start(text: &str) -> Option<usize> {
    let body = command_line(text, "\\begin{document}").map_or(0, |r| r.end);
    let parts = detect(text);
    crate::includes(text)
        .into_iter()
        .map(|i| i.range.start)
        .find(|&at| at >= body && !parts.iter().any(|p| p.range.contains(&at)))
}

/// Move the parts written in `text` into `before` / `after` the main text, in
/// that order. Parts not written (missing) are skipped; written parts left out of
/// both lists keep their side. Each side's parts end up as one group where the
/// side's first part stood (else at the usual spot), separated by blank lines.
/// `None` when nothing moves or there is no main text to place them around.
pub fn arrange(text: &str, before: &[PartKind], after: &[PartKind]) -> Option<String> {
    let main = main_text_start(text)?;
    let body = command_line(text, "\\begin{document}").map_or(0, |r| r.end);
    let parts: Vec<DetectedPart> = detect(text).into_iter().filter(|p| p.range.start >= body).collect();
    let current = |want_before: bool| -> Vec<PartKind> {
        parts.iter().filter(|p| (p.range.start < main) == want_before).map(|p| p.kind).collect()
    };
    let (now_before, now_after) = (current(true), current(false));
    let present = |k: &PartKind| parts.iter().any(|p| p.kind == *k);
    let mut want_before: Vec<PartKind> = before.iter().copied().filter(present).collect();
    let mut want_after: Vec<PartKind> =
        after.iter().copied().filter(|k| present(k) && !want_before.contains(k)).collect();
    for k in &now_before {
        if !want_before.contains(k) && !want_after.contains(k) {
            want_before.push(*k);
        }
    }
    for k in &now_after {
        if !want_before.contains(k) && !want_after.contains(k) {
            want_after.push(*k);
        }
    }
    if want_before == now_before && want_after == now_after {
        return None;
    }

    let lines = line_ranges(text);
    // A part's lines plus the blank line after them.
    let cut = |p: &DetectedPart| -> Range<usize> {
        let blank = lines.iter().find(|r| r.start == p.range.end).filter(|r| text[(*r).clone()].trim().is_empty());
        p.range.start..blank.map_or(p.range.end, |r| r.end)
    };
    let block = |k: &PartKind| -> &str {
        let p = parts.iter().find(|p| p.kind == *k).expect("present");
        text[p.range.clone()].trim_end_matches(['\n', '\r'])
    };
    let group = |kinds: &[PartKind]| -> String {
        let mut out = kinds.iter().map(block).collect::<Vec<_>>().join("\n\n");
        out.push_str("\n\n");
        out
    };
    // (position, group text): before a removed part's lines, or at the usual spot.
    let mut inserts: Vec<(usize, String)> = Vec::new();
    if !want_before.is_empty() {
        let at = parts.iter().find(|p| p.range.start < main).map(|p| p.range.start);
        let g = group(&want_before);
        inserts.push(match at {
            Some(at) => (at, g),
            None => match command_line(text, "\\maketitle").filter(|r| r.start >= body && r.end <= main) {
                Some(r) => (r.end, format!("\n{g}")),
                None => (main, g),
            },
        });
    }
    if !want_after.is_empty() {
        let at = parts
            .iter()
            .find(|p| p.range.start >= main)
            .map(|p| p.range.start)
            .or_else(|| end_document_line(text).map(|r| r.start))
            .unwrap_or(text.len());
        inserts.push((at, group(&want_after)));
    }
    let mut cuts: Vec<Range<usize>> = parts.iter().map(cut).collect();
    cuts.sort_by_key(|r| r.start);

    let mut out = String::with_capacity(text.len() + 16);
    let mut pos = 0;
    let mut events: Vec<usize> = cuts.iter().map(|r| r.start).chain(inserts.iter().map(|i| i.0)).collect();
    events.sort_unstable();
    events.dedup();
    for at in events {
        if at < pos {
            continue;
        }
        out.push_str(&text[pos..at]);
        pos = at;
        for (_, g) in inserts.iter().filter(|i| i.0 == at) {
            out.push_str(g);
        }
        if let Some(c) = cuts.iter().find(|c| c.start == at) {
            pos = c.end;
        }
    }
    out.push_str(&text[pos..]);
    (out != text).then_some(out)
}

/// `\setcounter{tocdepth}{n}` in the preamble, if any.
pub fn toc_depth(text: &str) -> Option<u32> {
    let preamble = &text[..text.find("\\begin{document}").unwrap_or(text.len())];
    let at = preamble.find("\\setcounter{tocdepth}")?;
    let rest = preamble[at + "\\setcounter{tocdepth}".len()..].trim_start();
    rest.strip_prefix('{')?.split('}').next()?.trim().parse().ok()
}

/// Replace the depth value in an existing `\setcounter{tocdepth}{n}`.
pub fn set_toc_depth(text: &str, depth: u32) -> Vec<Edit> {
    let limit = text.find("\\begin{document}").unwrap_or(text.len());
    let Some(at) = text[..limit].find("\\setcounter{tocdepth}") else { return Vec::new() };
    let open = at + "\\setcounter{tocdepth}".len();
    let Some(brace) = text[open..limit].find('{').map(|i| open + i) else { return Vec::new() };
    let Some(close) = text[brace + 1..limit].find('}').map(|i| brace + 1 + i) else { return Vec::new() };
    vec![Edit { range: brace + 1..close, text: depth.to_string() }]
}

/// Line ranges including the trailing newline.
fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            out.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < text.len() {
        out.push(start..text.len());
    }
    out
}

/// `(commented, content without the comment marker, byte offset of content)`.
fn strip_comment(raw: &str) -> (bool, &str, usize) {
    let lead = raw.len() - raw.trim_start().len();
    let trimmed = &raw[lead..];
    if let Some(rest) = trimmed.strip_prefix('%') {
        let inner = rest.trim_start_matches([' ', '\t']);
        let extra = rest.len() - inner.len();
        (true, inner, lead + 1 + extra)
    } else {
        (false, trimmed, lead)
    }
}

/// Position of `needle` in a line, unless escaped (`\\tableofcontents`).
fn find_token(line: &str, needle: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(i) = line[from..].find(needle) {
        let at = from + i;
        let after = line[at + needle.len()..].chars().next();
        let boundary = after.is_none_or(|c| !(c.is_ascii_alphabetic() || c == '*'));
        let escaped = at > 0 && line.as_bytes()[at - 1] == b'\\';
        if boundary && !escaped {
            return Some(at);
        }
        from = at + needle.len();
    }
    None
}

/// Comment every line of `block` out (`% `) or back in.
fn toggle_block(block: &str, enabled: bool) -> String {
    let mut out = String::with_capacity(block.len() + 8);
    for line in block.split_inclusive('\n') {
        let (body, newline) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        if enabled {
            let lead = body.len() - body.trim_start().len();
            let trimmed = &body[lead..];
            out.push_str(&body[..lead]);
            match trimmed.strip_prefix('%') {
                Some(rest) => out.push_str(rest.strip_prefix(' ').unwrap_or(rest)),
                None => out.push_str(trimmed),
            }
        } else if body.trim().is_empty() {
            out.push_str(body);
        } else {
            let lead = body.len() - body.trim_start().len();
            out.push_str(&body[..lead]);
            let trimmed = &body[lead..];
            if !trimmed.starts_with('%') {
                out.push_str("% ");
            }
            out.push_str(trimmed);
        }
        out.push_str(newline);
    }
    out
}

/// Insert a missing part in reading order.
fn insert_part(text: &str, kind: PartKind) -> Vec<Edit> {
    match kind {
        PartKind::Abstract => {
            insert_after_part_or(text, &[PartKind::Abstract], "\\maketitle", "\\begin{abstract}\n\n\\end{abstract}")
        }
        PartKind::Contents => insert_after_part_or(text, &[PartKind::Abstract], "\\maketitle", "\\tableofcontents"),
        PartKind::ListOfFigures => {
            insert_after_part_or(text, &[PartKind::Contents, PartKind::Abstract], "\\maketitle", "\\listoffigures")
        }
        PartKind::ListOfTables => insert_after_part_or(
            text,
            &[PartKind::ListOfFigures, PartKind::Contents, PartKind::Abstract],
            "\\maketitle",
            "\\listoftables",
        ),
        PartKind::Bibliography => {
            let at = end_document_line(text).map_or(text.len(), |r| r.start);
            let block = if crate::packages(text).iter().any(|p| p == "biblatex") {
                "\\printbibliography\n"
            } else {
                "\\bibliographystyle{plain}\n\\bibliography{refs}\n"
            };
            vec![Edit { range: at..at, text: format!("{block}\n") }]
        }
        PartKind::Appendix => {
            let at = bibliography_line(text)
                .map(|r| r.start)
                .or_else(|| end_document_line(text).map(|r| r.start))
                .unwrap_or(text.len());
            vec![Edit { range: at..at, text: "\\appendix\n\n".into() }]
        }
    }
}

/// Insert after the first existing part in `after`, else after `command`, else
/// after `\begin{document}` (or at the end).
fn insert_after_part_or(text: &str, after: &[PartKind], command: &str, block: &str) -> Vec<Edit> {
    let parts = detect(text);
    let anchor = after
        .iter()
        .find_map(|kind| parts.iter().rev().find(|p| p.kind == *kind).map(|p| p.range.end))
        .or_else(|| command_line(text, command).map(|r| r.end))
        .or_else(|| command_line(text, "\\begin{document}").map(|r| r.end))
        .unwrap_or(text.len());
    vec![Edit { range: anchor..anchor, text: format!("\n{block}\n") }]
}

fn command_line(text: &str, needle: &str) -> Option<Range<usize>> {
    line_ranges(text).into_iter().find(|r| {
        let (commented, content, _) = strip_comment(&text[r.clone()]);
        !commented && find_token(content, needle).is_some()
    })
}

fn end_document_line(text: &str) -> Option<Range<usize>> {
    command_line(text, "\\end{document}")
}

fn bibliography_line(text: &str) -> Option<Range<usize>> {
    command_line(text, "\\printbibliography").or_else(|| command_line(text, "\\bibliography"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEMINAR: &str = "\\documentclass{article}\n\\begin{document}\n\\maketitle\n\n\\begin{abstract}\nShort.\n\\end{abstract}\n\n\\tableofcontents\n\\newpage\n\n\\input{chapters/01}\n\\input{chapters/02}\n\n\\appendix\n\\input{chapters/06-appendix}\n\n\\printbibliography\n\n\\end{document}\n";

    #[test]
    fn arrange_keeps_an_unchanged_order() {
        use PartKind::*;
        assert_eq!(arrange(SEMINAR, &[Abstract, Contents], &[Appendix, Bibliography]), None);
        assert_eq!(main_text_start(SEMINAR), SEMINAR.find("\\input{chapters/01}"));
    }

    #[test]
    fn arrange_reorders_within_and_across_the_main_text() {
        use PartKind::*;
        let swapped = arrange(SEMINAR, &[Contents, Abstract], &[Appendix, Bibliography]).unwrap();
        assert!(
            swapped.contains("\\maketitle\n\n\\tableofcontents\n\n\\begin{abstract}\nShort.\n\\end{abstract}\n\n\\newpage\n\n\\input{chapters/01}"),
            "{swapped}"
        );
        // Bibliography before the appendix; contents moves to the end.
        let moved = arrange(SEMINAR, &[Abstract], &[Bibliography, Appendix, Contents]).unwrap();
        assert!(
            moved.contains("\\input{chapters/02}\n\n\\printbibliography\n\n\\appendix\n\\input{chapters/06-appendix}\n\n\\tableofcontents\n\n\\end{document}"),
            "{moved}"
        );
        assert!(moved.contains("\\end{abstract}\n\n\\newpage\n"), "{moved}");
        assert_eq!(detect(&moved).len(), 4);
        // And back again.
        let back = arrange(&moved, &[Abstract, Contents], &[Appendix, Bibliography]).unwrap();
        assert_eq!(
            detect(&back).iter().map(|p| p.kind).collect::<Vec<_>>(),
            vec![Abstract, Contents, Appendix, Bibliography]
        );
        assert!(back.contains("\\end{abstract}\n\n\\tableofcontents\n\n\\newpage"), "{back}");
    }

    #[test]
    fn arrange_moves_a_part_before_the_main_text_when_that_side_was_empty() {
        use PartKind::*;
        let text = "\\begin{document}\n\\maketitle\n\\input{a}\n\n\\tableofcontents\n\\end{document}\n";
        let out = arrange(text, &[Contents], &[]).unwrap();
        assert_eq!(out, "\\begin{document}\n\\maketitle\n\n\\tableofcontents\n\n\\input{a}\n\n\\end{document}\n");
    }

    #[test]
    fn appendix_toggle_covers_its_included_files() {
        let text = "\\input{chapters/05}\n\n\\appendix\n\\input{chapters/06-appendix}\n\n\\printbibliography\n\\end{document}\n";
        let edits = set_part_enabled(text, PartKind::Appendix, false);
        let off = crate::apply_edits(text, &edits);
        assert!(off.contains("% \\appendix\n% \\input{chapters/06-appendix}\n"), "{off}");
        assert!(off.contains("\n\\printbibliography"), "bibliography untouched: {off}");
        assert!(off.starts_with("\\input{chapters/05}"), "chapters before untouched: {off}");
        let on = crate::apply_edits(&off, &set_part_enabled(&off, PartKind::Appendix, true));
        assert_eq!(on, text);
    }
    use crate::apply_edits;

    const MAIN: &str = "\\documentclass[11pt]{article}\n\\begin{document}\n\\maketitle\n\n\\begin{abstract}\nText.\n\\end{abstract}\n\n\\tableofcontents\n\\newpage\n\n\\input{chapters/01-intro}\n\\appendix\n\\input{chapters/02-appendix}\n\n\\printbibliography\n\\end{document}\n";

    #[test]
    fn detects_parts_in_source_order() {
        let parts = detect(MAIN);
        let found: Vec<_> = parts.iter().map(|p| (p.kind, p.enabled)).collect();
        assert_eq!(
            found,
            [
                (PartKind::Abstract, true),
                (PartKind::Contents, true),
                (PartKind::Appendix, true),
                (PartKind::Bibliography, true)
            ]
        );
        assert_eq!(&MAIN[parts[0].offset..parts[0].offset + 16], "\\begin{abstract}");
    }

    #[test]
    fn detects_commented_parts_as_present_but_off() {
        let text = "\\begin{document}\n\\maketitle\n% \\tableofcontents\n%\\listoffigures\n\\end{document}\n";
        let parts = detect(text);
        assert_eq!(parts[0].kind, PartKind::Contents);
        assert!(!parts[0].enabled);
        assert_eq!(parts[1].kind, PartKind::ListOfFigures);
        assert!(!parts[1].enabled);
    }

    #[test]
    fn toggle_comments_lines_and_round_trips() {
        let off = apply_edits(MAIN, &set_part_enabled(MAIN, PartKind::Abstract, false));
        assert!(off.contains("% \\begin{abstract}"));
        assert!(off.contains("% Text."));
        assert!(off.contains("% \\end{abstract}"));
        assert!(off.contains("\\tableofcontents"));
        assert!(!detect(&off).iter().find(|p| p.kind == PartKind::Abstract).unwrap().enabled);
        let on = apply_edits(&off, &set_part_enabled(&off, PartKind::Abstract, true));
        assert_eq!(on, MAIN);
    }

    #[test]
    fn inserts_missing_parts_at_their_spots() {
        let bare = "\\documentclass{article}\n\\begin{document}\n\\maketitle\n\nHi.\n\\end{document}\n";
        let with = apply_edits(bare, &set_part_enabled(bare, PartKind::Abstract, true));
        let with = apply_edits(&with, &set_part_enabled(&with, PartKind::Contents, true));
        let with = apply_edits(&with, &set_part_enabled(&with, PartKind::Bibliography, true));
        let kinds: Vec<_> = detect(&with).iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [PartKind::Abstract, PartKind::Contents, PartKind::Bibliography], "{with}");
        assert!(with.contains("\\begin{abstract}\n\n\\end{abstract}"));
        assert!(with.find("\\end{abstract}").unwrap() < with.find("\\tableofcontents").unwrap());
        let bib = with.find("\\bibliography{refs}").unwrap();
        assert!(bib < with.find("\\end{document}").unwrap(), "{with}");
    }

    #[test]
    fn toc_depth_reads_and_writes_the_preamble() {
        let text = "\\documentclass{article}\n\\setcounter{tocdepth}{2}\n\\begin{document}\n\\setcounter{tocdepth}{9}\n\\end{document}\n";
        assert_eq!(toc_depth(text), Some(2));
        let out = apply_edits(text, &set_toc_depth(text, 3));
        assert_eq!(toc_depth(&out), Some(3));
        assert!(out.contains("\\setcounter{tocdepth}{3}\n\\begin{document}"));
        assert!(out.contains("\\begin{document}\n\\setcounter{tocdepth}{9}"));
    }
}
