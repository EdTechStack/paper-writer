//! Editor intelligence for LaTeX (completion, hover, go to definition), used by
//! `latex-host` to answer the engine protocol's `Autocomplete`/`Tooltip`/`Definition`.

use std::ops::Range;
use std::sync::OnceLock;

use crate::syntax::{args_from, command_name, matching};
use crate::token::{self, TokenKind};

/// What the project knows besides the current file.
#[derive(Debug, Clone, Default)]
pub struct ProjectIndex {
    /// `(path, text)` of every `.tex` file in the project.
    pub files: Vec<(String, String)>,
    /// Cite keys from the project's `.bib` files, with a short label ("Corrigan 2024 · Tessera").
    pub cite_keys: Vec<(String, String)>,
    /// Package names available to `\usepackage{` (from the distribution index).
    pub packages: Vec<String>,
    /// Project files usable in `\includegraphics{` / `\input{` (relative paths).
    pub assets: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Command,
    Environment,
    Label,
    Cite,
    File,
    Package,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub label: String,
    /// Text to insert; `${1:placeholder}` snippet syntax allowed.
    pub apply: String,
    pub detail: Option<String>,
    pub kind: CompletionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    /// Byte offset where the replaced word starts.
    pub from: usize,
    pub items: Vec<Completion>,
}

/// Source position of a definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: String,
    pub range: Range<usize>,
}

struct StaticCommand {
    label: &'static str,
    apply: &'static str,
    detail: &'static str,
}

struct StaticEnvironment {
    label: &'static str,
    detail: &'static str,
}

fn command_data() -> &'static [StaticCommand] {
    static DATA: OnceLock<Vec<StaticCommand>> = OnceLock::new();
    DATA.get_or_init(|| {
        include_str!("data/commands.txt")
            .lines()
            .filter_map(|line| {
                let line = line.trim_end();
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }
                let mut parts = line.splitn(3, '\t');
                Some(StaticCommand { label: parts.next()?, apply: parts.next()?, detail: parts.next().unwrap_or("") })
            })
            .collect()
    })
}

fn environment_data() -> &'static [StaticEnvironment] {
    static DATA: OnceLock<Vec<StaticEnvironment>> = OnceLock::new();
    DATA.get_or_init(|| {
        include_str!("data/environments.txt")
            .lines()
            .filter_map(|line| {
                let line = line.trim_end();
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }
                let mut parts = line.splitn(3, '\t');
                let label = parts.next()?;
                let _apply = parts.next();
                Some(StaticEnvironment { label, detail: parts.next().unwrap_or("") })
            })
            .collect()
    })
}

const REF_COMMANDS: &[&str] = &[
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

const FILE_COMMANDS: &[&str] =
    &["input", "include", "includegraphics", "bibliography", "addbibresource", "inputminted", "lstinputlisting"];
const PACKAGE_COMMANDS: &[&str] = &["usepackage", "RequirePackage"];

fn is_cite(name: &str) -> bool {
    CITE_COMMANDS.contains(&name) || CITE_COMMANDS.contains(&name.trim_end_matches('*'))
}

fn is_ref(name: &str) -> bool {
    REF_COMMANDS.contains(&name)
}

fn clamp_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[derive(Debug)]
struct ArgCtx {
    command: String,
    content: Range<usize>,
    optional: bool,
}

#[derive(Debug)]
struct Group {
    open: usize,
    whole: Range<usize>,
    content: Range<usize>,
}

fn groups(tokens: &[token::Token]) -> Vec<Group> {
    let end = tokens.last().map_or(0, |t| t.range.end);
    let mut out = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if !matches!(token.kind, TokenKind::GroupOpen | TokenKind::BracketOpen) {
            continue;
        }
        match matching(tokens, i) {
            Some(close) => out.push(Group {
                open: i,
                whole: token.range.start..tokens[close].range.end,
                content: token.range.end..tokens[close].range.start,
            }),
            None => out.push(Group { open: i, whole: token.range.start..end, content: token.range.end..end }),
        }
    }
    out
}

fn argument_at(text: &str, offset: usize) -> Option<ArgCtx> {
    let tokens = token::tokenize(text);
    let mut found: Option<ArgCtx> = None;
    for group in groups(&tokens) {
        if !(group.content.start <= offset && offset <= group.content.end) {
            continue;
        }
        if found.as_ref().is_some_and(|f| {
            let width = f.content.end - f.content.start;
            group.content.end - group.content.start >= width
        }) {
            continue;
        }
        // Find the nearest preceding control word whose arguments include this group.
        for ci in (0..group.open).rev() {
            if tokens[ci].kind != TokenKind::ControlWord {
                continue;
            }
            let name = command_name(text, &tokens, ci);
            let max = if is_cite(name) { 16 } else { 8 };
            let args = args_from(&tokens, text, ci + 1, max);
            if let Some(pos) = args.iter().position(|a| a.whole == group.whole) {
                found = Some(ArgCtx {
                    command: name.to_string(),
                    content: group.content.clone(),
                    optional: args[pos].optional,
                });
                break;
            }
        }
    }
    found
}

fn command_word_start(text: &str, offset: usize) -> Option<usize> {
    let mut start = offset;
    while start > 0 {
        let prev = text[..start].chars().next_back()?;
        if prev.is_ascii_alphabetic() || prev == '@' {
            start -= prev.len_utf8();
        } else {
            break;
        }
    }
    if start > 0 && text[..start].ends_with('\\') { Some(start - 1) } else { None }
}

fn list_start(text: &str, content: &Range<usize>, offset: usize, separators: &[char]) -> usize {
    let mut start = offset;
    while start > content.start {
        let prev = text[..start].chars().next_back().unwrap_or(' ');
        if separators.contains(&prev) || prev.is_whitespace() {
            break;
        }
        start -= prev.len_utf8();
    }
    start
}

fn matches_prefix(candidate: &str, prefix: &str) -> bool {
    candidate.to_lowercase().starts_with(&prefix.to_lowercase())
}

fn command_items(prefix: &str) -> Vec<Completion> {
    command_data()
        .iter()
        .filter(|c| matches_prefix(c.label.trim_start_matches('\\'), prefix.trim_start_matches('\\')))
        .map(|c| Completion {
            label: c.label.to_string(),
            apply: c.apply.to_string(),
            detail: (!c.detail.is_empty()).then(|| c.detail.to_string()),
            kind: CompletionKind::Command,
        })
        .collect()
}

fn environment_items(prefix: &str) -> Vec<Completion> {
    environment_data()
        .iter()
        .filter(|e| matches_prefix(e.label, prefix))
        .map(|e| Completion {
            label: e.label.to_string(),
            apply: e.label.to_string(),
            detail: (!e.detail.is_empty()).then(|| e.detail.to_string()),
            kind: CompletionKind::Environment,
        })
        .collect()
}

fn label_items(index: &ProjectIndex, text: &str, prefix: &str) -> Vec<Completion> {
    let mut labels = crate::labels(text);
    for (_, other) in &index.files {
        labels.extend(crate::labels(other));
    }
    let mut names: Vec<String> = Vec::new();
    for label in labels {
        if matches_prefix(&label.name, prefix) && !names.contains(&label.name) {
            names.push(label.name);
        }
    }
    names
        .into_iter()
        .map(|name| {
            let detail = enclosing_heading(index, &name).unwrap_or_else(|| "label".to_string());
            Completion { label: name.clone(), apply: name, detail: Some(detail), kind: CompletionKind::Label }
        })
        .collect()
}

fn enclosing_heading(index: &ProjectIndex, label: &str) -> Option<String> {
    for (path, text) in &index.files {
        for heading in crate::headings(text) {
            if heading.label.as_deref() == Some(label) {
                return Some(format!("{} · {path}", heading.text));
            }
        }
    }
    None
}

fn cite_items(index: &ProjectIndex, prefix: &str) -> Vec<Completion> {
    index
        .cite_keys
        .iter()
        .filter(|(key, _)| matches_prefix(key, prefix))
        .map(|(key, label)| Completion {
            label: key.clone(),
            apply: key.clone(),
            detail: (!label.is_empty()).then(|| label.clone()),
            kind: CompletionKind::Cite,
        })
        .collect()
}

fn file_items(index: &ProjectIndex, prefix: &str) -> Vec<Completion> {
    let mut assets: Vec<String> = index.assets.clone();
    for (path, _) in &index.files {
        if !assets.iter().any(|a| a == path) {
            assets.push(path.clone());
        }
    }
    assets
        .into_iter()
        .filter(|path| matches_prefix(path, prefix))
        .map(|path| Completion {
            label: path.rsplit('/').next().unwrap_or(&path).to_string(),
            detail: Some(path.clone()),
            apply: path,
            kind: CompletionKind::File,
        })
        .collect()
}

fn package_items(index: &ProjectIndex, prefix: &str) -> Vec<Completion> {
    index
        .packages
        .iter()
        .filter(|package| matches_prefix(package, prefix))
        .map(|package| Completion {
            label: package.clone(),
            apply: package.clone(),
            detail: Some("package".to_string()),
            kind: CompletionKind::Package,
        })
        .collect()
}

pub fn complete(index: &ProjectIndex, _path: &str, text: &str, offset: usize) -> Option<Completions> {
    let offset = clamp_boundary(text, offset);
    if let Some(ctx) = argument_at(text, offset) {
        if ctx.optional {
            return None;
        }
        let name = ctx.command.trim_end_matches('*');
        let content = ctx.content.clone();
        let start = list_start(text, &content, offset, &[',']);
        let prefix = &text[start..offset];
        let items = if is_ref(name) {
            label_items(index, text, prefix)
        } else if is_cite(name) {
            cite_items(index, prefix)
        } else if matches!(name, "begin" | "end") {
            environment_items(prefix)
        } else if FILE_COMMANDS.contains(&name) {
            file_items(index, prefix)
        } else if PACKAGE_COMMANDS.contains(&name) {
            package_items(index, prefix)
        } else {
            return None;
        };
        if items.is_empty() {
            return None;
        }
        return Some(Completions { from: start, items });
    }
    let start = command_word_start(text, offset)?;
    let prefix = &text[start + 1..offset];
    let items = command_items(prefix);
    (!items.is_empty()).then_some(Completions { from: start, items })
}

/// Hover text for a cite key or `\ref` label under the cursor.
pub fn tooltip(index: &ProjectIndex, _path: &str, text: &str, offset: usize) -> Option<String> {
    let offset = clamp_boundary(text, offset);
    for citation in crate::scan_citations(text) {
        if citation.key_range.start <= offset && offset <= citation.key_range.end {
            return Some(match index.cite_keys.iter().find(|(key, _)| key == &citation.key) {
                Some((key, label)) if !label.is_empty() => format!("{key} — {label}"),
                _ => format!("{} — cite key not found in the bibliography", citation.key),
            });
        }
    }
    for reference in crate::references(text) {
        if reference.range.start <= offset && offset <= reference.range.end {
            return Some(label_tooltip(index, &reference.key));
        }
    }
    None
}

fn label_tooltip(index: &ProjectIndex, key: &str) -> String {
    for (path, text) in &index.files {
        if crate::labels(text).iter().any(|label| label.name == key) {
            if let Some(heading) = crate::headings(text).into_iter().find(|h| h.label.as_deref() == Some(key)) {
                return format!("{key} — {} ({path})", heading.text);
            }
            return format!("{key} — label in {path}");
        }
    }
    format!("{key} — label not found")
}

pub fn definition(index: &ProjectIndex, path: &str, text: &str, offset: usize) -> Option<Location> {
    let offset = clamp_boundary(text, offset);
    for reference in crate::references(text) {
        if reference.range.start <= offset && offset <= reference.range.end {
            for (file, content) in &index.files {
                if let Some(label) = crate::labels(content).into_iter().find(|l| l.name == reference.key) {
                    return Some(Location { path: file.clone(), range: label.range });
                }
            }
            return None;
        }
    }
    // `\input` / `\include` / `\includegraphics` → file.
    if let Some(arg) = argument_at(text, offset)
        && FILE_COMMANDS.contains(&arg.command.as_str())
    {
        let relative = text[arg.content.clone()].trim();
        for candidate in resolve_path(path, relative) {
            if let Some((file, _)) = index.files.iter().find(|(f, _)| f == &candidate) {
                return Some(Location { path: file.clone(), range: 0..0 });
            }
        }
        return None;
    }
    // A user macro → its definition.
    let tokens = token::tokenize(text);
    let name = tokens.iter().enumerate().find_map(|(i, token)| {
        (token.kind == TokenKind::ControlWord && token.range.start <= offset && offset <= token.range.end)
            .then(|| command_name(text, &tokens, i).trim_end_matches('*').to_string())
    })?;
    if name.is_empty() {
        return None;
    }
    for (file, content) in &index.files {
        if let Some(definition) = crate::defined_commands(content).into_iter().find(|d| d.name == name) {
            return Some(Location { path: file.clone(), range: definition.range });
        }
    }
    None
}

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let out = parts.join("/");
    out.strip_prefix("./").unwrap_or(&out).to_string()
}

fn resolve_path(current: &str, relative: &str) -> Vec<String> {
    let dir = current.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let relative = relative.trim_start_matches("./");
    let joined = if relative.starts_with('/') || dir.is_empty() {
        normalize(relative)
    } else {
        normalize(&format!("{dir}/{relative}"))
    };
    let mut out = vec![joined.clone()];
    if joined.ends_with(".tex") {
        out.push(joined.trim_end_matches(".tex").to_string());
    } else {
        out.push(format!("{joined}.tex"));
        out.push(format!("{joined}.pdf"));
        out.push(format!("{joined}.png"));
        out.push(format!("{joined}.jpg"));
    }
    out
}

/// `true` when `offset` is in prose (not math, verbatim, a command name, a comment
/// or `\makeatletter` code): where `@` opens the cite picker (D5).
pub fn is_prose_at(text: &str, offset: usize) -> bool {
    let offset = clamp_boundary(text, offset);
    let tokens = token::tokenize(text);
    let math = math_ranges(text, &tokens);
    let mut makeatletter: Option<usize> = None;
    for (i, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::Comment | TokenKind::Verbatim => {
                if token.range.start <= offset && offset < token.range.end {
                    return false;
                }
            }
            TokenKind::ControlWord => {
                let name = command_name(text, &tokens, i);
                if name == "makeatletter" {
                    makeatletter = Some(token.range.end);
                } else if name == "makeatother" {
                    makeatletter = None;
                }
                if token.range.start <= offset && offset <= token.range.end {
                    return false;
                }
            }
            TokenKind::ControlSymbol if token.range.start <= offset && offset < token.range.end => {
                return false;
            }
            _ => {}
        }
    }
    if makeatletter.is_some_and(|start| offset >= start) {
        return false;
    }
    if math.iter().any(|r| r.start <= offset && offset < r.end) {
        return false;
    }
    true
}

fn math_ranges(text: &str, tokens: &[token::Token]) -> Vec<Range<usize>> {
    const MATH_ENVS: &[&str] = &[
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
        "displaymath",
        "math",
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
    ];
    let mut out = Vec::new();
    let mut math: Option<(String, usize)> = None;
    let mut envs: Vec<(String, usize)> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == TokenKind::MathShift {
            let s = &text[token.range.clone()];
            if let Some((open, start)) = &math {
                let close = matches!((open.as_str(), s), ("$", "$") | ("$$", "$$") | ("\\(", "\\)") | ("\\[", "\\]"));
                if close {
                    out.push(*start..token.range.end);
                    math = None;
                }
            } else if matches!(s, "$" | "$$" | "\\(" | "\\[") {
                math = Some((s.to_string(), token.range.start));
            }
        } else if token.kind == TokenKind::ControlWord {
            let name = command_name(text, tokens, i);
            if name == "begin" {
                if let Some(arg) = args_from(tokens, text, i + 1, 1).first() {
                    let env = text[arg.content.clone()].trim().to_string();
                    if MATH_ENVS.contains(&env.as_str()) {
                        envs.push((env, arg.whole.end));
                    }
                }
            } else if name == "end"
                && let Some(arg) = args_from(tokens, text, i + 1, 1).first()
            {
                let env = text[arg.content.clone()].trim();
                if let Some(pos) = envs.iter().rposition(|(n, _)| n == env) {
                    let (_, start) = envs.split_off(pos).remove(0);
                    out.push(start..token.range.start);
                }
            }
        }
    }
    if let Some((_, start)) = math {
        out.push(start..text.len());
    }
    for (_, start) in envs {
        out.push(start..text.len());
    }
    out
}
