//! Form ⇄ LaTeX settings (Issue 6 §4): read and patch `\twset{key}{value}`
//! macros in our `settings.tex`, and the standard `\title` / `\author` /
//! `\date` macros of foreign-style templates.
//!
//! Patching is brace-aware and replaces only the value group, so comments and
//! the rest of the file stay byte-identical (one undoable edit, like the Typst
//! `templates::config` edits). Form input is escaped with
//! `latex_tools::escape_text`; values that contain macros are returned as code
//! so Document Settings can show "Edit in source".

use std::ops::Range;

use latex_tools::Edit;

pub use latex_tools::Edit as LatexEdit;

/// A form value read from a LaTeX settings file.
#[derive(Debug, Clone, PartialEq)]
pub enum LatexValue {
    /// Plain text (form-editable; escaped when written).
    Text(String),
    Bool(bool),
    Int(i64),
    /// TeX code (macros, file paths with commands, …): show "Edit in source".
    Code(String),
}

impl LatexValue {
    /// The source text of the value.
    pub fn source(&self) -> &str {
        match self {
            Self::Text(s) | Self::Code(s) => s,
            Self::Bool(_) | Self::Int(_) => "",
        }
    }
}

/// Where a macro was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatexEntryKind {
    /// `\twset{key}{value}` in `settings.tex`.
    Key,
    /// `\title{value}` / `\author{value}` / `\date{value}` in the main file.
    Command,
}

/// One form value with the ranges an edit needs.
#[derive(Debug, Clone, PartialEq)]
pub struct LatexEntry {
    /// `twset` key or command name without backslash (`title`).
    pub key: String,
    pub kind: LatexEntryKind,
    pub value: LatexValue,
    /// Byte range of the value group's contents (between `{` and `}`).
    pub value_range: Range<usize>,
    /// Byte range of the whole command incl. its arguments.
    pub range: Range<usize>,
    /// Source text of the value.
    pub source: String,
}

/// Every `\twset` and known macro of one file, in source order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LatexDoc {
    pub entries: Vec<LatexEntry>,
}

impl LatexDoc {
    pub fn get(&self, key: &str) -> Option<&LatexEntry> {
        self.entries.iter().find(|e| e.kind == LatexEntryKind::Key && e.key == key)
    }

    pub fn command(&self, name: &str) -> Option<&LatexEntry> {
        self.entries.iter().find(|e| e.kind == LatexEntryKind::Command && e.key == name)
    }

    /// Text value of a key (`None` for macros/bools).
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)?.value {
            LatexValue::Text(ref s) | LatexValue::Code(ref s) => Some(s),
            _ => None,
        }
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.get(key)?.value {
            LatexValue::Bool(b) => Some(b),
            _ => None,
        }
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        match self.get(key)?.value {
            LatexValue::Int(n) => Some(n),
            _ => None,
        }
    }

    /// Comma-separated code list (`parts-before`), split and trimmed.
    pub fn list(&self, key: &str) -> Option<Vec<String>> {
        let raw = self.text(key)?;
        Some(raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect())
    }
}

/// A form target: `\twset{key}{…}` or `\title{…}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatexTarget<'a> {
    Key(&'a str),
    Command(&'a str),
}

impl<'a> LatexTarget<'a> {
    /// `key` → `\twset` in the settings file, `command` → main file macro.
    pub fn from_parts(key: Option<&'a str>, command: Option<&'a str>) -> Option<Self> {
        match (key, command) {
            (Some(key), _) if !key.is_empty() => Some(Self::Key(key)),
            (_, Some(command)) if !command.is_empty() => Some(Self::Command(command)),
            _ => None,
        }
    }
}

const STD_COMMANDS: [&str; 4] = ["title", "author", "date", "subtitle"];

/// Parse `\twset{key}{value}` plus `\title` / `\author` / `\date` /
/// `\subtitle` macros. Never fails on broken input.
pub fn parse(text: &str) -> LatexDoc {
    let mut entries = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }
        if in_comment(text, i) {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let name_start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        let name = &text[name_start..i];
        if name == "twset" {
            if let Some((key, key_r, value_range, value, end)) = twset_at(text, i) {
                entries.push(LatexEntry {
                    key,
                    kind: LatexEntryKind::Key,
                    value: classify(&value),
                    value_range: value_range.clone(),
                    range: start..end,
                    source: value,
                });
                let _ = key_r;
                i = end;
                continue;
            }
        } else if STD_COMMANDS.contains(&name) && line_starts_with(text, start) {
            let Some(open) = skip_ws(text, i) else {
                i = start + 1;
                continue;
            };
            if text.as_bytes().get(open) == Some(&b'{')
                && let Some(close) = group_end(text, open)
            {
                let value = text[open + 1..close - 1].to_string();
                entries.push(LatexEntry {
                    key: name.to_string(),
                    kind: LatexEntryKind::Command,
                    value: classify(&value),
                    value_range: open + 1..close - 1,
                    range: start..close,
                    source: value,
                });
                i = close;
                continue;
            }
        }
        i = start + 1;
    }
    LatexDoc { entries }
}

/// Key, first-argument range, second-argument content range, value, end offset.
type Twset = (String, Range<usize>, Range<usize>, String, usize);

fn twset_at(text: &str, after_name: usize) -> Option<Twset> {
    let open = skip_ws(text, after_name)?;
    if text.as_bytes().get(open) != Some(&b'{') {
        return None;
    }
    let key_close = group_end(text, open)?;
    let key = text[open + 1..key_close - 1].trim().to_string();
    let value_open = skip_ws(text, key_close)?;
    if text.as_bytes().get(value_open) != Some(&b'{') {
        return None;
    }
    let value_close = group_end(text, value_open)?;
    let value = text[value_open + 1..value_close - 1].to_string();
    Some((key, open + 1..key_close - 1, value_open + 1..value_close - 1, value, value_close))
}

/// Byte offset after a balanced group starting at `open` (`{…}`).
fn group_end(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}

fn skip_ws(text: &str, mut i: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            _ => return Some(i),
        }
    }
    None
}

fn in_comment(text: &str, at: usize) -> bool {
    let line = &text[..at];
    let start = line.rfind('\n').map_or(0, |i| i + 1);
    let mut escaped = false;
    for b in line[start..].bytes() {
        match (escaped, b) {
            (true, _) => escaped = false,
            (false, b'\\') => escaped = true,
            (false, b'%') => return true,
            _ => {}
        }
    }
    false
}

/// Command at the start of a line (not inside `\newcommand{…}`).
fn line_starts_with(text: &str, at: usize) -> bool {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    text[start..at].trim().is_empty()
}

fn classify(raw: &str) -> LatexValue {
    let t = raw.trim();
    if t == "true" {
        return LatexValue::Bool(true);
    }
    if t == "false" {
        return LatexValue::Bool(false);
    }
    if let Ok(n) = t.parse::<i64>() {
        return LatexValue::Int(n);
    }
    // A value that is just `escape_text`/simple TeX plain text is still form
    // text; show it unescaped instead of sending the user to "Edit in source".
    if let Some(text) = latex_tools::tex_to_plain(raw) {
        return LatexValue::Text(text);
    }
    LatexValue::Code(raw.to_string())
}

/// Apply edits from this module to `text`.
pub fn apply(text: &str, edits: &[Edit]) -> String {
    latex_tools::apply_edits(text, edits)
}

/// Write plain text as simple TeX (newlines → `\\`, specials escaped).
pub fn set_text(text: &str, target: LatexTarget<'_>, value: &str) -> Vec<Edit> {
    set_value(text, target, &latex_tools::plain_to_tex(value), true)
}

/// Write TeX code as-is (file lists, logo paths, macro values from the source).
pub fn set_code(text: &str, target: LatexTarget<'_>, value: &str) -> Vec<Edit> {
    set_value(text, target, value, false)
}

fn set_value(text: &str, target: LatexTarget<'_>, value: &str, _escaped: bool) -> Vec<Edit> {
    let doc = parse(text);
    match target {
        LatexTarget::Key(key) => match doc.get(key) {
            Some(e) if e.source == value => vec![],
            Some(e) => vec![Edit { range: e.value_range.clone(), text: value.to_string() }],
            None => vec![insert_twset(text, &doc, key, value)],
        },
        LatexTarget::Command(command) => match doc.command(command) {
            Some(e) if e.source == value => vec![],
            Some(e) => vec![Edit { range: e.value_range.clone(), text: value.to_string() }],
            None => vec![insert_command(text, command, value)],
        },
    }
}

fn insert_twset(text: &str, doc: &LatexDoc, key: &str, value: &str) -> Edit {
    let entry = format!("\\twset{{{key}}}{{{value}}}");
    let anchor = doc.entries.iter().filter(|e| e.kind == LatexEntryKind::Key).map(|e| e.range.end).max();
    match anchor {
        Some(end) => {
            let line_end = text[end..].find('\n').map_or(text.len(), |i| end + i);
            let line_start = text[..end].rfind('\n').map_or(0, |i| i + 1);
            let indent: String = text[line_start..end].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            Edit { range: line_end..line_end, text: format!("\n{indent}{entry}") }
        }
        None => {
            let prefix = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
            Edit { range: text.len()..text.len(), text: format!("{prefix}{entry}\n") }
        }
    }
}

fn insert_command(text: &str, command: &str, value: &str) -> Edit {
    let line = format!("\\{command}{{{value}}}\n");
    match text.find("\\begin{document}") {
        Some(at) => {
            let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            Edit { range: line_start..line_start, text: line }
        }
        None => Edit { range: text.len()..text.len(), text: format!("\n{line}") },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use latex_tools::apply_edits;

    const SETTINGS: &str = "\\input{twthesis}\n\\twset{title}{Old title}\n% keep this comment\n\\twset{author}{Lena Hoffmann}\n\\twset{parts-before}{abstract,toc}\n\\twset{logo}{figures/logo.pdf}\n";

    #[test]
    fn parses_keys_comments_and_lists() {
        let doc = parse(SETTINGS);
        assert_eq!(doc.text("title"), Some("Old title"));
        assert_eq!(doc.text("author"), Some("Lena Hoffmann"));
        assert_eq!(doc.list("parts-before").unwrap(), ["abstract", "toc"]);
        assert_eq!(doc.text("logo"), Some("figures/logo.pdf"));
        assert!(doc.get("missing").is_none());
    }

    #[test]
    fn patches_only_the_value_group_and_keeps_comments() {
        let edits = set_text(SETTINGS, LatexTarget::Key("title"), "When to Retrieve");
        assert_eq!(edits.len(), 1);
        let out = apply_edits(SETTINGS, &edits);
        assert_eq!(out, SETTINGS.replace("Old title", "When to Retrieve"));
        assert!(out.contains("% keep this comment"));
        // No-op edit when the value is unchanged.
        assert!(set_text(&out, LatexTarget::Key("title"), "When to Retrieve").is_empty());
    }

    #[test]
    fn escapes_form_input() {
        let out = apply_edits(SETTINGS, &set_text(SETTINGS, LatexTarget::Key("title"), "A & B, 100% #1 _x_"));
        assert!(out.contains("\\twset{title}{A \\& B, 100\\% \\#1 \\_x\\_}"), "{out}");
        assert_eq!(parse(&out).text("title"), Some("A & B, 100% #1 _x_"));
    }

    #[test]
    fn escape_only_values_round_trip_as_text() {
        let out = apply_edits(SETTINGS, &set_text(SETTINGS, LatexTarget::Key("title"), "Retrieval & Generation"));
        let doc = parse(&out);
        assert_eq!(doc.get("title").unwrap().value, LatexValue::Text("Retrieval & Generation".into()));
        // Editing the same text again is a no-op, not a double escape.
        assert!(set_text(&out, LatexTarget::Key("title"), "Retrieval & Generation").is_empty());
    }

    #[test]
    fn brace_aware_values_stay_code() {
        let src = "\\twset{title}{\\textbf{Old} {nested}}\n";
        let doc = parse(src);
        assert_eq!(doc.get("title").unwrap().value, LatexValue::Code("\\textbf{Old} {nested}".into()));
        let out = apply_edits(src, &set_code(src, LatexTarget::Key("title"), "\\emph{New} {x}"));
        assert_eq!(out, "\\twset{title}{\\emph{New} {x}}\n");
    }

    #[test]
    fn command_macros_in_the_main_file() {
        let src =
            "\\documentclass{article}\n\\title{Old}\n\\author{Old author}\n\\date{2027-02-14}\n\\begin{document}\n";
        let doc = parse(src);
        assert_eq!(doc.command("title").unwrap().value, LatexValue::Text("Old".into()));
        let out = apply_edits(src, &set_text(src, LatexTarget::Command("title"), "New & Better"));
        assert!(out.contains("\\title{New \\& Better}\n"));
        assert!(out.contains("\\author{Old author}"));
        // Missing macro is inserted before \begin{document}.
        let src2 = "\\documentclass{article}\n\\begin{document}\n";
        let out2 = apply_edits(src2, &set_text(src2, LatexTarget::Command("title"), "Fresh"));
        assert!(out2.contains("\\title{Fresh}\n\\begin{document}"));
    }

    #[test]
    fn inserts_missing_keys_after_the_last_twset() {
        let src = "\\twset{title}{T}\n\\twset{author}{A}\n\\endinput\n";
        let out = apply_edits(src, &set_text(src, LatexTarget::Key("date"), "2027-02-14"));
        assert_eq!(out, "\\twset{title}{T}\n\\twset{author}{A}\n\\twset{date}{2027-02-14}\n\\endinput\n");
    }

    #[test]
    fn ignores_commented_and_defined_commands() {
        let src = "% \\twset{title}{commented}\n\\newcommand{\\title}[1]{#1}\n\\title{Real}\n";
        let doc = parse(src);
        assert_eq!(doc.get("title"), None);
        assert_eq!(doc.command("title").unwrap().source, "Real");
    }
}
