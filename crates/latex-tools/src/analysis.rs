//! Source scans over the token stream: headings, citations, labels, references,
//! includes and their edits, word count, prose runs, packages and definitions.

use std::ops::Range;

use crate::syntax::{args_from, command_name, indent_at, line_of, line_range, matching, skip_trivia, star, trim_arg};
use crate::token::{self, Token, TokenKind};
use crate::{Citation, Edit, Heading, Include, IncludeKind, LabelDef, MagicComments, Reference};

const SECTIONING: &[(&str, u8)] = &[
    ("part", 0),
    ("chapter", 1),
    ("section", 2),
    ("subsection", 3),
    ("subsubsection", 4),
    ("paragraph", 5),
    ("subparagraph", 6),
    ("addpart", 0),
    ("addchap", 1),
    ("addsec", 2),
    ("minisec", 5),
];

const REFERENCE_COMMANDS: &[&str] = &[
    "ref",
    "eqref",
    "autoref",
    "cref",
    "Cref",
    "pageref",
    "autopageref",
    "nameref",
    "vref",
    "Vref",
    "labelcref",
    "cpageref",
    "Cpageref",
    "namecref",
    "Namecref",
];

const CITE_COMMANDS: &[&str] = &[
    "cite",
    "citep",
    "citet",
    "citealt",
    "citealp",
    "citeauthor",
    "citeyear",
    "citeyearpar",
    "Citeauthor",
    "Citeyear",
    "Citep",
    "Citet",
    "Citealt",
    "Citealp",
    "nocite",
    "autocite",
    "Autocite",
    "textcite",
    "Textcite",
    "parencite",
    "Parencite",
    "footcite",
    "footcitetext",
    "smartcite",
    "Smartcite",
    "supercite",
    "cites",
    "Cites",
    "citeps",
    "citets",
    "autocites",
    "Autocites",
    "textcites",
    "Textcites",
    "parencites",
    "Parencites",
    "footcites",
    "footcitetexts",
    "smartcites",
    "Smartcites",
    "supercites",
];

const TEXT_COMMANDS: &[&str] = &[
    "emph",
    "textbf",
    "textit",
    "textsl",
    "textsc",
    "texttt",
    "textrm",
    "textsf",
    "textup",
    "textmd",
    "textnormal",
    "text",
    "underline",
    "uline",
    "sout",
    "enquote",
    "foreignquote",
    "hyphenquote",
    "footnote",
    "footnotetext",
    "caption",
    "title",
    "author",
    "date",
    "subtitle",
    "thanks",
    "marginpar",
    "item",
    "mbox",
    "fbox",
    "makebox",
    "framebox",
    "parbox",
    "raisebox",
    "centerline",
    "leftline",
    "rightline",
    "phantom",
    "hphantom",
    "vphantom",
    "shortstack",
    "ensuremath",
    "intertext",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
    "part",
    "addchap",
    "addsec",
    "addpart",
    "minisec",
    "captionof",
    "href",
    "textcolor",
    "colorbox",
    "fcolorbox",
    "rotatebox",
    "scalebox",
    "resizebox",
    "foreignlanguage",
];

/// Environments whose content is not prose.
const EXCLUDED_ENVIRONMENTS: &[&str] = &[
    "equation",
    "equation*",
    "align",
    "align*",
    "alignat",
    "alignat*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "eqnarray",
    "eqnarray*",
    "math",
    "displaymath",
    "split",
    "aligned",
    "alignedat",
    "cases",
    "matrix",
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "smallmatrix",
    "array",
    "tabular",
    "tabular*",
    "tabularx",
    "tabulary",
    "longtable",
    "longtable*",
    "tabu",
    "supertabular",
    "xtabular",
    "tikzpicture",
    "axis",
    "pspicture",
    "picture",
    "thebibliography",
    "filecontents",
    "filecontents*",
    "comment",
    "verbatim",
    "verbatim*",
    "Verbatim",
    "Verbatim*",
    "lstlisting",
    "minted",
];

fn cite_command(name: &str) -> bool {
    CITE_COMMANDS.contains(&name) || CITE_COMMANDS.contains(&name.trim_end_matches('*'))
}

/// Every heading of a file, in source order.
pub fn headings(text: &str) -> Vec<Heading> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        let Some(&(_, level)) = SECTIONING.iter().find(|(n, _)| *n == name) else { continue };
        let (starred, start) = star(text, &tokens, i);
        let args = args_from(&tokens, text, start, 1);
        let Some(title) = args.iter().rev().find(|a| !a.optional) else {
            out.push(Heading { level, text: String::new(), label: None, range: token.range.clone(), starred });
            continue;
        };
        let mut range = token.range.start..title.whole.end;
        let mut label = None;
        let mut j = skip_trivia(&tokens, i + 1);
        while j < tokens.len() && tokens[j].range.start < title.whole.end {
            j = skip_trivia(&tokens, j + 1);
        }
        if tokens.get(j).is_some_and(|t| t.kind == TokenKind::ControlWord) && command_name(text, &tokens, j) == "label"
        {
            let label_args = args_from(&tokens, text, j + 1, 1);
            if let Some(arg) = label_args.first() {
                label = Some(trim_arg(text, arg).to_string());
                range = token.range.start..arg.whole.end;
            }
        }
        out.push(Heading { level, text: crate::plain_text(trim_arg(text, title)), label, range, starred });
    }
    out
}

/// Replace the title argument of the first heading command.
pub fn rename_first_heading(text: &str, title: &str) -> Vec<Edit> {
    let tokens = token::tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if !SECTIONING.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let (_, start) = star(text, &tokens, i);
        let args = args_from(&tokens, text, start, 1);
        let Some(arg) = args.iter().rev().find(|a| !a.optional) else { continue };
        let escaped = crate::escape_text(title.trim());
        if text[arg.content.clone()] == escaped {
            return Vec::new();
        }
        return vec![Edit { range: arg.content.clone(), text: escaped }];
    }
    Vec::new()
}

/// `range` trimmed of surrounding whitespace; `None` when empty.
fn trim_text_range(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let slice = text.get(range.clone())?;
    let lead = slice.len() - slice.trim_start().len();
    let trail = slice.len() - slice.trim_end().len();
    let start = range.start + lead;
    let end = range.end.saturating_sub(trail);
    (start < end).then_some(start..end)
}

/// Every citation key of every cite command.
pub fn scan_citations(text: &str) -> Vec<Citation> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if !cite_command(name) {
            continue;
        }
        let (starred, start) = star(text, &tokens, i);
        let command = if starred { format!("{name}*") } else { name.to_string() };
        let mut pending_page: Option<Range<usize>> = None;
        for arg in args_from(&tokens, text, start, 16) {
            if arg.optional {
                // The last optional argument before the key(s) is the postnote/page.
                pending_page = trim_text_range(text, arg.content);
                continue;
            }
            let page_range = pending_page.take();
            let content_start = arg.content.start;
            let content = &text[arg.content.clone()];
            let mut offset = 0;
            for part in content.split(',') {
                let lead = part.len() - part.trim_start().len();
                let key = part.trim();
                if !key.is_empty() {
                    let start = content_start + offset + lead;
                    out.push(Citation {
                        key: key.to_string(),
                        key_range: start..start + key.len(),
                        line: line_of(text, start),
                        command: command.clone(),
                        page_range: page_range.clone(),
                    });
                }
                offset += part.len() + 1;
            }
        }
    }
    out
}

pub fn rename_citations(text: &str, old: &str, new: &str) -> Vec<Edit> {
    if old == new {
        return Vec::new();
    }
    scan_citations(text)
        .into_iter()
        .filter(|c| c.key == old)
        .map(|c| Edit { range: c.key_range, text: new.to_string() })
        .collect()
}

pub fn labels(text: &str) -> Vec<LabelDef> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord || command_name(text, &tokens, i) != "label" {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 1);
        if let Some(arg) = args.first() {
            out.push(LabelDef { name: trim_arg(text, arg).to_string(), range: token.range.start..arg.whole.end });
        }
    }
    out
}

pub fn references(text: &str) -> Vec<Reference> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if !REFERENCE_COMMANDS.contains(&name) {
            continue;
        }
        let max = if matches!(name, "cref" | "Cref" | "labelcref" | "cpageref" | "Cpageref") { 8 } else { 1 };
        for arg in args_from(&tokens, text, i + 1, max) {
            if arg.optional {
                continue;
            }
            let base = arg.content.start;
            let mut offset = 0;
            for part in text[arg.content.clone()].split(',') {
                let lead = part.len() - part.trim_start().len();
                let key = part.trim();
                if !key.is_empty() {
                    let start = base + offset + lead;
                    out.push(Reference {
                        key: key.to_string(),
                        range: start..start + key.len(),
                        command: name.to_string(),
                    });
                }
                offset += part.len() + 1;
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
struct IncludeSite {
    path: String,
    content: Range<usize>,
    command: Range<usize>,
    /// Whole line incl. trailing newline when the line holds only the include.
    line: Range<usize>,
    kind: IncludeKind,
}

fn include_sites(text: &str) -> Vec<IncludeSite> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        let kind = match name {
            "include" => IncludeKind::Include,
            "input" => IncludeKind::Input,
            _ => continue,
        };
        let args = args_from(&tokens, text, i + 1, 1);
        let (path, content, command_end) = if let Some(arg) = args.first() {
            (trim_arg(text, arg).to_string(), arg.content.clone(), arg.whole.end)
        } else {
            // Bare `\input file` form.
            let j = skip_trivia(&tokens, i + 1);
            let Some(next) = tokens.get(j) else { continue };
            if next.kind != TokenKind::Text {
                continue;
            }
            (text[next.range.clone()].trim().to_string(), next.range.clone(), next.range.end)
        };
        if path.is_empty() {
            continue;
        }
        let line = line_range(text, token.range.start);
        let only = {
            let before = text[line.start..token.range.start].trim().is_empty();
            let after = text[command_end..line.end].trim();
            before && (after.is_empty() || after.starts_with('%'))
        };
        let line = if only { line } else { token.range.start..command_end };
        out.push(IncludeSite { path, content, command: token.range.start..command_end, line, kind });
    }
    out
}

pub fn includes(main: &str) -> Vec<Include> {
    include_sites(main).into_iter().map(|s| Include { path: s.path, range: s.line, kind: s.kind }).collect()
}

fn include_stmt(kind: IncludeKind, path: &str) -> String {
    let cmd = match kind {
        IncludeKind::Include => "include",
        IncludeKind::Input => "input",
    };
    format!("\\{cmd}{{{path}}}")
}

/// Insert `\include{path}` (or `\input{path}`) after the include of `after`
/// (or after the last include). Without an explicit kind the anchor's command
/// wins, so `\input` projects stay break-free.
pub fn add_include(main: &str, path: &str, after: Option<&str>, kind: Option<IncludeKind>) -> Vec<Edit> {
    let sites = include_sites(main);
    let anchor = after.and_then(|a| sites.iter().find(|s| s.path == a)).or(sites.last());
    let kind = kind.or_else(|| anchor.map(|s| s.kind)).unwrap_or(IncludeKind::Include);
    let stmt = include_stmt(kind, path);
    if let Some(site) = anchor {
        let indent = indent_at(main, site.command.start);
        let at = site.line.end;
        let text = if main[..at].ends_with('\n') { format!("{indent}{stmt}\n") } else { format!("\n{indent}{stmt}") };
        return vec![Edit { range: at..at, text }];
    }
    if let Some(end) = find_end_document(main) {
        let line = line_range(main, end);
        let indent = indent_at(main, line.start);
        return vec![Edit { range: line.start..line.start, text: format!("{indent}{stmt}\n") }];
    }
    if let Some(bib) = find_bibliography_command(main) {
        let line = line_range(main, bib);
        if main[line.start..bib].trim().is_empty() {
            return vec![Edit { range: line.start..line.start, text: format!("{}{stmt}\n", &main[line.start..bib]) }];
        }
        return vec![Edit { range: bib..bib, text: format!("{stmt} ") }];
    }
    let at = main.len();
    let text = if main.is_empty() || main.ends_with('\n') { format!("{stmt}\n") } else { format!("\n{stmt}\n") };
    vec![Edit { range: at..at, text }]
}

pub fn remove_include(main: &str, path: &str) -> Vec<Edit> {
    include_sites(main)
        .into_iter()
        .filter(|s| s.path == path)
        .map(|s| Edit { range: s.line, text: String::new() })
        .collect()
}

pub fn rename_include(main: &str, from: &str, to: &str) -> Vec<Edit> {
    include_sites(main)
        .into_iter()
        .filter(|s| s.path == from)
        .map(|s| Edit { range: s.content, text: to.to_string() })
        .collect()
}

/// Reorder include lines to `order`; unlisted includes keep their order at the end.
pub fn reorder_includes(main: &str, order: &[&str]) -> Vec<Edit> {
    let sites = include_sites(main);
    let mut remaining: Vec<usize> = (0..sites.len()).collect();
    let mut wanted = Vec::with_capacity(sites.len());
    for p in order {
        if let Some(pos) = remaining.iter().position(|&i| sites[i].path == *p) {
            wanted.push(remaining.remove(pos));
        }
    }
    wanted.extend(remaining);
    sites
        .iter()
        .zip(wanted)
        .filter(|(slot, src)| main[slot.line.clone()] != main[sites[*src].line.clone()])
        .map(|(slot, src)| Edit { range: slot.line.clone(), text: main[sites[src].line.clone()].to_string() })
        .collect()
}

fn find_end_document(text: &str) -> Option<usize> {
    let tokens = token::tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::ControlWord
            && command_name(text, &tokens, i) == "end"
            && let Some(arg) = args_from(&tokens, text, i + 1, 1).first()
            && trim_arg(text, arg) == "document"
        {
            return Some(token.range.start);
        }
    }
    None
}

fn find_bibliography_command(text: &str) -> Option<usize> {
    let tokens = token::tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::ControlWord
            && matches!(command_name(text, &tokens, i), "bibliography" | "printbibliography" | "begin")
        {
            if command_name(text, &tokens, i) == "begin" {
                let arg = args_from(&tokens, text, i + 1, 1);
                if !arg.first().is_some_and(|a| trim_arg(text, a) == "thebibliography") {
                    continue;
                }
            }
            return Some(token.range.start);
        }
    }
    None
}

/// Package names of every `\usepackage{…}` / `\RequirePackage{…}`.
pub fn packages(text: &str) -> Vec<String> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        if !matches!(command_name(text, &tokens, i), "usepackage" | "RequirePackage") {
            continue;
        }
        for arg in args_from(&tokens, text, i + 1, 1) {
            if arg.optional {
                continue;
            }
            for name in text[arg.content.clone()].split(',') {
                let name = name.trim();
                if !name.is_empty() && !out.iter().any(|p| p == name) {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

/// Commands defined with `\newcommand`, `\renewcommand`, `\DeclareMathOperator` or `\def`.
pub fn defined_commands(text: &str) -> Vec<LabelDef> {
    let tokens = token::tokenize(text);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, &tokens, i);
        if matches!(name, "def" | "gdef" | "edef" | "xdef") {
            let j = skip_trivia(&tokens, i + 1);
            let Some(target) = tokens.get(j) else { continue };
            if target.kind != TokenKind::ControlWord {
                continue;
            }
            let mut end = target.range.end;
            if let Some(k) = (j + 1..tokens.len()).find(|&k| tokens[k].kind == TokenKind::GroupOpen)
                && let Some(close) = matching(&tokens, k)
            {
                end = tokens[close].range.end;
            }
            out.push(LabelDef { name: command_name(text, &tokens, j).to_string(), range: token.range.start..end });
            continue;
        }
        if !matches!(
            name,
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" | "DeclareMathOperator"
        ) {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 3);
        let Some(target) = args.iter().find(|a| !a.optional) else { continue };
        let target_name = crate::syntax::command_target(trim_arg(text, target));
        if target_name.is_empty() {
            continue;
        }
        let end = args.iter().rfind(|a| !a.optional).map(|a| a.whole.end).unwrap_or(target.whole.end);
        out.push(LabelDef { name: target_name.to_string(), range: token.range.start..end });
    }
    out
}

/// Magic comments (`% !TEX root = …`, `% !TEX program = …`).
pub fn magic_comments(text: &str) -> MagicComments {
    let mut out = MagicComments::default();
    for line in text.lines().take(80) {
        let Some(comment) = line.trim_start().strip_prefix('%') else { continue };
        let comment = comment.trim_start();
        let lower = comment.to_ascii_lowercase();
        if !lower.starts_with("!tex") {
            continue;
        }
        let rest = comment[4..].trim_start();
        for (key, slot) in [("root", &mut out.root), ("program", &mut out.program)] {
            if let Some(value) = strip_key(rest, key)
                && slot.is_none()
            {
                *slot = Some(value);
            }
        }
    }
    out
}

fn strip_key(rest: &str, key: &str) -> Option<String> {
    let lower = rest.to_ascii_lowercase();
    if !lower.starts_with(key) {
        return None;
    }
    let after = rest[key.len()..].trim_start();
    let value = after.strip_prefix('=').unwrap_or(after).trim();
    (!value.is_empty()).then(|| value.to_string())
}

pub fn is_main_file(text: &str) -> bool {
    let tokens = token::tokenize(text);
    let mut documentclass = false;
    let mut document = false;
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        match command_name(text, &tokens, i) {
            "documentclass" => documentclass = true,
            "begin" if args_from(&tokens, text, i + 1, 1).first().is_some_and(|a| trim_arg(text, a) == "document") => {
                document = true;
            }
            _ => {}
        }
    }
    documentclass && document
}

pub fn main_file_candidates<'a>(files: &[(&'a str, &'a str)]) -> Vec<&'a str> {
    files.iter().filter(|(_, text)| is_main_file(text)).map(|(path, _)| *path).collect()
}

// ---------------------------------------------------------------------------
// Word count and prose runs

/// Body range: front-matter label to back-matter label, else `document`.
fn body_range(text: &str, tokens: &[Token]) -> Range<usize> {
    let mut start = 0usize;
    let mut end = text.len();
    let mut saw_document = false;
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        match command_name(text, tokens, i) {
            "begin" => {
                let args = args_from(tokens, text, i + 1, 1);
                if args.first().is_some_and(|a| trim_arg(text, a) == "document") {
                    start = args[0].whole.end;
                    saw_document = true;
                }
            }
            "end" => {
                let args = args_from(tokens, text, i + 1, 1);
                if args.first().is_some_and(|a| trim_arg(text, a) == "document") && saw_document {
                    end = token.range.start;
                    break;
                }
            }
            "label" => {
                let args = args_from(tokens, text, i + 1, 1);
                if let Some(arg) = args.first() {
                    match trim_arg(text, arg) {
                        "tw-front-matter-end" => start = arg.whole.end,
                        "tw-back-matter-start" => end = token.range.start,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if start > end {
        start = end;
    }
    start..end
}

#[derive(Debug, Clone)]
struct Env {
    name: String,
    body_start: usize,
    excluded: bool,
}

/// Exclusion ranges for comments, math, verbatim, non-text command arguments and
/// non-prose environments.
fn exclusions(text: &str, tokens: &[Token], body: &Range<usize>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    // Comments and verbatim tokens.
    for token in tokens {
        if matches!(token.kind, TokenKind::Comment | TokenKind::Verbatim) {
            out.push(token.range.clone());
        }
    }
    // Math shifts.
    let mut math: Option<(String, usize)> = None;
    for token in tokens {
        if token.kind != TokenKind::MathShift {
            continue;
        }
        let s = &text[token.range.clone()];
        if let Some((open, start)) = &math {
            let close = match open.as_str() {
                "$" => s == "$",
                "$$" => s == "$$",
                "\\(" => s == "\\)",
                "\\[" => s == "\\]",
                _ => false,
            };
            if close {
                out.push(*start..token.range.end);
                math = None;
            }
        } else if matches!(s, "$" | "$$" | "\\(" | "\\[") {
            math = Some((s.to_string(), token.range.start));
        }
    }
    if let Some((_, start)) = math {
        out.push(start..text.len());
    }
    // Environments.
    let mut envs: Vec<Env> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, tokens, i);
        if name == "begin" {
            let args = args_from(tokens, text, i + 1, 1);
            let Some(arg) = args.first() else { continue };
            let env = trim_arg(text, arg).to_string();
            let parent_excluded = envs.last().is_some_and(|e| e.excluded);
            envs.push(Env {
                excluded: parent_excluded || EXCLUDED_ENVIRONMENTS.contains(&env.as_str()),
                name: env,
                body_start: arg.whole.end,
            });
        } else if name == "end" {
            let args = args_from(tokens, text, i + 1, 1);
            let Some(arg) = args.first() else { continue };
            let env = trim_arg(text, arg);
            if let Some(pos) = envs.iter().rposition(|e| e.name == env) {
                let closed = envs.split_off(pos).remove(0);
                if closed.excluded {
                    out.push(closed.body_start..token.range.start);
                }
            }
        }
    }
    for env in envs {
        if env.excluded {
            out.push(env.body_start..text.len());
        }
    }
    // Command arguments (only inside the body to keep this cheap).
    for (i, token) in tokens.iter().enumerate() {
        if token.range.end <= body.start || token.range.start >= body.end {
            continue;
        }
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        let name = command_name(text, tokens, i);
        if matches!(name, "def" | "gdef" | "edef" | "xdef") {
            let mut end = token.range.end;
            if let Some(k) = (i + 1..tokens.len()).find(|&k| tokens[k].kind == TokenKind::GroupOpen)
                && let Some(close) = matching(tokens, k)
            {
                end = tokens[close].range.end;
            }
            out.push(token.range.start..end);
            continue;
        }
        let max = if cite_command(name) { 16 } else { arg_count(name) };
        let args = args_from(tokens, text, i + 1, max);
        for (index, arg) in args.iter().enumerate() {
            let required_index = args[..index].iter().filter(|a| !a.optional).count();
            let keep = if arg.optional { name == "item" } else { keeps_required_arg(name, required_index) };
            if !keep {
                out.push(arg.whole.clone());
            }
        }
    }
    out.sort_by_key(|r| r.start);
    out
}

#[derive(Debug, Clone, Copy)]
enum TextArgs {
    All,
    Index(usize),
}

fn text_arg(name: &str) -> TextArgs {
    match name {
        "href" => TextArgs::Index(1),
        "textcolor" | "colorbox" | "captionof" | "raisebox" | "parbox" => TextArgs::Index(1),
        "fcolorbox" => TextArgs::Index(2),
        "rotatebox" => TextArgs::Index(1),
        "scalebox" | "resizebox" => TextArgs::Index(2),
        "foreignlanguage" => TextArgs::Index(1),
        _ => TextArgs::All,
    }
}

/// Whether required argument `index` (0-based, optionals excluded) is prose.
pub(crate) fn keeps_required_arg(name: &str, index: usize) -> bool {
    if !TEXT_COMMANDS.contains(&name) {
        return false;
    }
    match text_arg(name) {
        TextArgs::All => true,
        TextArgs::Index(n) => index == n,
    }
}

fn arg_count(name: &str) -> usize {
    match name {
        "newcommand"
        | "renewcommand"
        | "providecommand"
        | "DeclareRobustCommand"
        | "newenvironment"
        | "renewenvironment"
        | "newtheorem" => 3,
        "DeclareMathOperator" | "setlength" | "addtolength" | "setcounter" | "addtocounter" | "newcounter" => 2,
        "href" | "textcolor" | "colorbox" | "captionof" | "raisebox" | "parbox" | "makebox" | "framebox"
        | "rotatebox" | "scalebox" | "foreignlanguage" => 2,
        "fcolorbox" | "resizebox" => 3,
        _ => 1,
    }
}

fn overlaps(ranges: &[Range<usize>], r: &Range<usize>) -> bool {
    ranges.iter().any(|x| x.start < r.end && r.start < x.end)
}

fn in_body(body: &Range<usize>, token: &Token) -> bool {
    token.range.start >= body.start && token.range.end <= body.end
}

/// Text-collecting command that contributes letters (not a break).
fn letter_command(name: &str) -> Option<&'static str> {
    match name {
        "ss" => Some("ß"),
        "ae" => Some("æ"),
        "AE" => Some("Æ"),
        "oe" => Some("œ"),
        "OE" => Some("Œ"),
        "aa" => Some("å"),
        "AA" => Some("Å"),
        "o" => Some("ø"),
        "O" => Some("Ø"),
        "l" => Some("ł"),
        "L" => Some("Ł"),
        "i" => Some("ı"),
        "j" => Some("ȷ"),
        "LaTeX" => Some("LaTeX"),
        "TeX" => Some("TeX"),
        "LaTeXe" => Some("LaTeX2e"),
        _ => None,
    }
}

fn is_accent(name: &str) -> bool {
    matches!(name, "'" | "`" | "\"" | "^" | "~" | "=" | "." | "u" | "v" | "H" | "c" | "d" | "b" | "r" | "t" | "k")
}

#[derive(Default)]
struct WordCounter {
    count: u32,
    in_word: bool,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '-') || ('\u{300}'..='\u{36f}').contains(&c)
}

impl WordCounter {
    fn feed(&mut self, s: &str) {
        for c in s.chars() {
            if is_word_char(c) {
                if !self.in_word {
                    self.count += 1;
                    self.in_word = true;
                }
            } else {
                self.in_word = false;
            }
        }
    }

    fn break_word(&mut self) {
        self.in_word = false;
    }
}

/// Prose words per §2.3.
pub fn count_words(text: &str) -> u32 {
    let tokens = token::tokenize(text);
    let body = body_range(text, &tokens);
    let excluded = exclusions(text, &tokens, &body);
    let mut counter = WordCounter::default();
    for (i, token) in tokens.iter().enumerate() {
        if !in_body(&body, token) {
            continue;
        }
        if overlaps(&excluded, &token.range) {
            counter.break_word();
            continue;
        }
        match token.kind {
            TokenKind::Text => counter.feed(&text[token.range.clone()]),
            TokenKind::Whitespace => counter.feed(" "),
            TokenKind::Comment | TokenKind::Verbatim | TokenKind::MathShift => counter.break_word(),
            TokenKind::ControlWord => {
                let name = command_name(text, &tokens, i);
                if let Some(expanded) = letter_command(name) {
                    counter.feed(expanded);
                } else {
                    counter.break_word();
                }
            }
            TokenKind::ControlSymbol => {
                // Accents and hyphenation continue the word; everything else breaks.
                let raw = &text[token.range.clone()];
                let symbol = raw.strip_prefix('\\').unwrap_or(raw);
                if !(is_accent(symbol) || symbol == "-") {
                    counter.break_word();
                }
            }
            TokenKind::GroupOpen | TokenKind::GroupClose | TokenKind::BracketOpen | TokenKind::BracketClose => {}
        }
    }
    // texcount counts `\title` even though it sits in the preamble, and adds one
    // header word for an abstract heading. Mirror both so the numbers line up.
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord || in_body(&body, token) {
            continue;
        }
        if command_name(text, &tokens, i) == "title"
            && let Some(arg) = args_from(&tokens, text, i + 1, 1).first()
        {
            counter.feed(&crate::plain_text(trim_arg(text, arg)));
        }
    }
    let abstracts = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| token.kind == TokenKind::ControlWord)
        .filter(|(i, _)| command_name(text, &tokens, *i) == "begin")
        .filter(|(_, token)| in_body(&body, token))
        .filter(|(i, _)| args_from(&tokens, text, i + 1, 1).first().is_some_and(|a| trim_arg(text, a) == "abstract"))
        .count() as u32;
    counter.count + abstracts
}

/// Byte ranges of checkable prose (spell check, §2.4).
pub fn prose_runs(text: &str) -> Vec<Range<usize>> {
    let tokens = token::tokenize(text);
    let body = body_range(text, &tokens);
    let excluded = exclusions(text, &tokens, &body);
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if !in_body(&body, token) || overlaps(&excluded, &token.range) {
            continue;
        }
        let include = match token.kind {
            TokenKind::Text | TokenKind::Whitespace => true,
            TokenKind::ControlSymbol => {
                let raw = &text[token.range.clone()];
                let symbol = raw.strip_prefix('\\').unwrap_or(raw);
                is_accent(symbol) || symbol == "-"
            }
            TokenKind::ControlWord => letter_command(command_name(text, &tokens, i)).is_some(),
            _ => false,
        };
        if include {
            match runs.last_mut() {
                Some(last) if last.end == token.range.start => last.end = token.range.end,
                _ => runs.push(token.range.clone()),
            }
        }
    }
    runs
}
