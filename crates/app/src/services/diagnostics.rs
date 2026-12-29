//! Friendly diagnostics (Issue 2 §4, 03E): [`humanize`] maps Typst messages to
//! copy a student understands (the original stays in `message`, shown under
//! "Details"), and [`QuickFixProvider`]s attach one-click fixes.
//!
//! Offsets: providers work on byte ranges of the file text and emit UTF-16
//! [`FileEdit`]s through `store::str_byte_to_utf16` (the DocumentStore's
//! conversion helpers; no other conversion code).

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

use crate::commands::engine::{DiagSeverity, DiagnosticDto, FileEdit, FixAction, QuickFix};
use crate::services::write::store::str_byte_to_utf16;

// ── Project warnings (seam for slice `unfilled`) ─────────────────────────────
//
// Warnings about the project that do not come from a compiler join the
// compiler's diagnostics in one place: [`append_project_warnings`], called by
// `WriteSession::convert_diagnostics` after the compiler diagnostics. Providers
// are registered once (e.g. `unfilled` for empty block fields) and receive the
// project files with their current text (open buffer or disk, so typing shows
// up immediately). Each warning carries a byte range and becomes a warning
// whose action "Select Field" opens the file and selects it.

/// Project state shown to [`ProjectWarningProvider`]s.
#[derive(Debug, Clone)]
pub struct ProjectWarningContext {
    pub root: PathBuf,
    /// Project-relative paths of all files.
    pub files: Vec<String>,
    /// Files that belong to the document (main file and its includes), in
    /// document order. Only these are checked for empty fields.
    pub document_files: Vec<String>,
    /// Current text of every prose file that contains a field marker (open
    /// buffer or disk), by relative path.
    pub texts: BTreeMap<String, String>,
    /// The project compiles with LaTeX (else Typst).
    pub latex: bool,
}

/// A warning about the project's text, not from a compiler. Byte range in `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectWarning {
    /// Friendly title: "Fill in: Service period".
    pub title: String,
    /// Optional second line.
    pub body: Option<String>,
    /// Optional quiet note under the action.
    pub note: Option<String>,
    /// Project-relative path.
    pub path: String,
    /// Byte range in `path`'s current text; the action selects it.
    pub range: Range<usize>,
}

impl ProjectWarning {
    pub fn new(title: impl Into<String>, path: impl Into<String>, range: Range<usize>) -> Self {
        Self { title: title.into(), body: None, note: None, path: path.into(), range }
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// A source of project warnings (registered once at startup; e.g. empty fields).
pub trait ProjectWarningProvider: Send + Sync {
    fn warnings(&self, ctx: &ProjectWarningContext) -> Vec<ProjectWarning>;
}

static PROVIDERS: OnceLock<RwLock<Vec<Box<dyn ProjectWarningProvider>>>> = OnceLock::new();

fn warning_providers() -> &'static RwLock<Vec<Box<dyn ProjectWarningProvider>>> {
    PROVIDERS.get_or_init(|| RwLock::new(Vec::new()))
}

/// Register a provider for project warnings.
pub fn register_project_warning_provider(provider: Box<dyn ProjectWarningProvider>) {
    if let Ok(mut list) = warning_providers().write() {
        list.push(provider);
    }
}

/// Whether any project warning provider is registered (skips the text scan when not).
pub fn has_project_warning_providers() -> bool {
    warning_providers().read().map(|list| !list.is_empty()).unwrap_or(false)
}

/// Append the registered providers' warnings to `out` as typed diagnostics.
/// `seq` is the compile sequence (stable ids); `first_id` keeps ids unique.
pub fn append_project_warnings(ctx: &ProjectWarningContext, seq: u64, out: &mut Vec<DiagnosticDto>) {
    let Ok(list) = warning_providers().read() else { return };
    let refs: Vec<&dyn ProjectWarningProvider> = list.iter().map(|p| p.as_ref()).collect();
    let first_id = out.len();
    out.extend(project_warning_dtos(&refs, ctx, seq, first_id));
}

/// Turn providers' warnings into diagnostics (typed, with "Select Field").
pub fn project_warning_dtos(
    providers: &[&dyn ProjectWarningProvider],
    ctx: &ProjectWarningContext,
    seq: u64,
    first_id: usize,
) -> Vec<DiagnosticDto> {
    let mut out = Vec::new();
    for provider in providers {
        for w in provider.warnings(ctx) {
            let Some(text) = ctx.texts.get(&w.path) else { continue };
            let start = clamp_boundary(text, w.range.start.min(text.len()));
            let end = clamp_boundary(text, w.range.end.min(text.len()).max(start));
            let (line, col) = crate::services::write::store::str_line_col(text, start);
            let from = str_byte_to_utf16(text, start);
            let to = str_byte_to_utf16(text, end);
            let id = format!("{seq}-w{}", out.len() + first_id);
            out.push(DiagnosticDto {
                id,
                severity: DiagSeverity::Warning,
                title: w.title.clone(),
                body: w.body.clone(),
                suggestion: None,
                message: w.title.clone(),
                hints: Vec::new(),
                path: Some(w.path.clone()),
                from,
                to,
                line,
                col,
                fixes: vec![QuickFix {
                    title: "Select Field".into(),
                    edits: Vec::new(),
                    action: Some(FixAction::SelectRange { path: w.path.clone(), from, to }),
                }],
                meta: Some(format!("Line {line}")),
                note: w.note.clone(),
            });
        }
    }
    out
}

fn clamp_boundary(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// What a Typst message is about (drives quick fixes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagKind {
    /// `key `x` does not exist in the bibliography`, or `@x` that looks like a citation.
    UnknownCitation {
        key: String,
    },
    /// `label `<x>` does not exist in the document`.
    UnknownLabel {
        label: String,
    },
    DuplicateLabel {
        label: String,
    },
    /// Project-relative when inside the project.
    FileNotFound {
        path: String,
    },
    UnknownFont {
        family: String,
    },
    /// Letters no installed font can print (Issue 12 §4).
    MissingLetters {
        count: u32,
        letters: String,
        /// Typst: Settings › Editor › `use_system_fonts` is already on.
        system_fonts: bool,
        /// LaTeX: the project uses pdfLaTeX (offer Switch to LuaLaTeX).
        pdftex: bool,
        /// The project compiles with LaTeX (not Typst).
        latex: bool,
    },
    UnknownVariable {
        name: String,
    },
    PackageNotFound {
        spec: String,
    },
    // ── LaTeX (Issue 6 §3.5) ──
    /// `Undefined control sequence: \autocitee`.
    UnknownCommand {
        command: String,
    },
    /// `File `siunitx.sty' not found`.
    MissingPackage {
        file: String,
    },
    /// `Environment foo undefined`.
    EnvironmentNotFound {
        name: String,
    },
    /// Any other TeX error (math, braces, capacity, …).
    TexSyntax,
    Other,
}

/// Friendly title + optional body. `body` may be replaced by a quick-fix
/// provider ("Did you mean").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Humanized {
    pub title: String,
    pub body: Option<String>,
    pub kind: DiagKind,
}

fn h(title: impl Into<String>, body: Option<&str>, kind: DiagKind) -> Humanized {
    Humanized { title: title.into(), body: body.map(str::to_string), kind }
}

/// Text between the first pair of backticks: "label `<x>` does …" → "<x>".
fn backticked(msg: &str) -> Option<&str> {
    let start = msg.find('`')? + 1;
    let end = start + msg[start..].find('`')?;
    Some(&msg[start..end])
}

fn trim_label(s: &str) -> String {
    s.trim_start_matches('<').trim_end_matches('>').to_string()
}

/// `3 letters (王小明)` → `(3, "王小明")`.
fn parse_missing_letters(rest: &str) -> Option<(u32, String)> {
    let (count, tail) = rest.trim().split_once(' ')?;
    let count: u32 = count.parse().ok()?;
    let open = tail.find('(')?;
    let close = tail.rfind(')')?;
    if close <= open {
        return None;
    }
    Some((count, tail[open + 1..close].to_string()))
}

/// Make an absolute path in a message project-relative.
fn rel_to(root: Option<&std::path::Path>, path: &str) -> String {
    let p = std::path::Path::new(path);
    if let Some(root) = root {
        let canon = dunce::canonicalize(root).ok();
        for r in [Some(root.to_path_buf()), canon].into_iter().flatten() {
            if let Ok(rel) = p.strip_prefix(&r) {
                return rel.to_string_lossy().replace('\\', "/");
            }
        }
    }
    path.trim_start_matches('/').to_string()
}

/// Map a Typst diagnostic message (+ hints) to friendly copy.
///
/// `cite_like` decides whether an unknown label should be reported as an
/// unknown citation key (the caller knows the bibliography keys).
pub fn humanize(
    message: &str,
    hints: &[String],
    project_root: Option<&std::path::Path>,
    cite_like: &dyn Fn(&str) -> bool,
) -> Humanized {
    use DiagKind::*;
    let m = message.trim();
    let quoted = backticked(m);

    if m.contains("does not exist in the bibliography") {
        let key = quoted.unwrap_or_default().to_string();
        return h(
            format!("Unknown citation key {key}"),
            Some("This key is not in your bibliography."),
            UnknownCitation { key },
        );
    }
    if m.starts_with("label") && m.contains("does not exist in the document") {
        let label = trim_label(quoted.unwrap_or_default());
        if cite_like(&label) {
            return h(
                format!("Unknown citation key {label}"),
                Some("This key is neither in your bibliography nor a label in the document."),
                UnknownCitation { key: label },
            );
        }
        return h(
            format!("Unknown reference @{label}"),
            Some("No heading, figure or equation has this label."),
            UnknownLabel { label },
        );
    }
    if m.contains("occurs multiple times in the document") {
        let label = trim_label(quoted.unwrap_or_default());
        return h(
            format!("Label <{label}> is used more than once"),
            Some("Labels must be unique so references know where to point. Rename one of them."),
            DuplicateLabel { label },
        );
    }
    if m.contains("does not contain a bibliography") {
        return h(
            "No bibliography in the document",
            Some("Citations need a bibliography. Add #bibliography(\"refs.bib\") at the end of main.typ."),
            Other,
        );
    }
    if m.contains("multiple bibliographies") {
        return h("Only one bibliography is supported", Some("Remove the extra #bibliography call."), Other);
    }
    if let Some(rest) = m.strip_prefix("file not found").map(|r| r.trim_start_matches([',', ' ', '('])) {
        let path = rest.trim_start_matches("searched at ").trim_end_matches(')').trim();
        let path = rel_to(project_root, path);
        let title = if path.is_empty() { "File not found".to_string() } else { format!("File not found: {path}") };
        return h(title, Some("Check the file name, or create the file."), FileNotFound { path });
    }
    if let Some(family) = m.strip_prefix("unknown font family:") {
        let family = family.trim().to_string();
        return h(
            format!("Font \u{201c}{family}\u{201d} is not installed"),
            Some("Typst falls back to another font. Pick an installed font."),
            UnknownFont { family },
        );
    }
    if let Some(rest) = m.strip_prefix("Missing letters: ")
        && let Some((count, letters)) = parse_missing_letters(rest)
    {
        let word = if count == 1 { "letter" } else { "letters" };
        let system_fonts = hints.iter().any(|h| h == "System fonts are on.");
        let title = if system_fonts {
            format!("{count} {word} can't be printed: {letters}")
        } else {
            format!("{count} {word} can't be printed with the installed fonts")
        };
        let body = system_fonts.then(|| "No font on this computer has them. Install a font that has them.".to_string());
        return Humanized {
            title,
            body,
            kind: MissingLetters { count, letters, system_fonts, pdftex: false, latex: false },
        };
    }
    if m == "unclosed delimiter" {
        return h("Missing closing bracket", Some("A (, [ or { is opened here but never closed."), Other);
    }
    if m == "unclosed string" {
        return h("Missing closing quote", Some("This string is missing its closing \"."), Other);
    }
    if m == "unclosed raw text" {
        return h("Missing closing backtick", Some("Raw text (code) started with ` must end with ` too."), Other);
    }
    if m == "unclosed label" {
        return h("Missing closing >", Some("Labels look like <name>."), Other);
    }
    if m.starts_with("expected expression") {
        return h(
            "Something is missing after #",
            Some("Typst expected a value or function call here. To write a literal #, use \\#."),
            Other,
        );
    }
    if m.starts_with("the character") && m.ends_with("is not valid in code") {
        let c = quoted.unwrap_or("?");
        return h(
            format!("\u{201c}{c}\u{201d} can't be used in code"),
            Some("Escape it with a backslash in text."),
            Other,
        );
    }
    if let Some(name) = m.strip_prefix("unknown variable:") {
        let name = name.trim().to_string();
        let math = hints.iter().any(|x| x.contains("multiple letters") || x.contains("math"));
        if math {
            return h(
                format!("Unknown symbol \u{201c}{name}\u{201d} in math"),
                Some("In math, several letters form one name. Add spaces between letters, or use a known symbol."),
                UnknownVariable { name },
            );
        }
        return h(
            format!("Unknown name \u{201c}{name}\u{201d}"),
            Some("Nothing with this name is defined or imported here. Check the spelling or the #import."),
            UnknownVariable { name },
        );
    }
    if m == "unknown symbol modifier" {
        return h("Unknown symbol variant in math", Some("This symbol has no variant with that name."), Other);
    }
    if let Some(rest) = m.strip_prefix("expected ")
        && let Some((want, found)) = rest.split_once(", found ")
    {
        return h(
            format!("Wrong kind of value: expected {want}, got {found}"),
            Some("This argument needs a different type of value."),
            Other,
        );
    }
    if let Some(arg) = m.strip_prefix("missing argument:") {
        return h(format!("Missing argument \u{201c}{}\u{201d}", arg.trim()), None, Other);
    }
    if m.starts_with("unexpected argument") {
        return h("This function doesn't take that argument", Some("Check the argument name and spelling."), Other);
    }
    if let Some(spec) = m.strip_prefix("package not found (searched for ") {
        let spec = spec.trim_end_matches(')').to_string();
        return h(
            format!("Package {spec} not found"),
            Some("Check the package name and version on Typst Universe."),
            PackageNotFound { spec },
        );
    }
    if m.starts_with("package found, but version") {
        return h("This package version does not exist", Some("Use a published version number."), Other);
    }
    if m.starts_with("failed to download package") {
        return h(
            "Package download failed",
            Some("Check your internet connection; the package is downloaded once and then works offline."),
            Other,
        );
    }
    if m == "unknown image format" || m.starts_with("failed to decode image") || m.starts_with("failed to parse SVG") {
        return h(
            "This image can't be read",
            Some("Use PNG, JPEG, GIF, SVG or WebP, and check the file isn't damaged."),
            Other,
        );
    }
    if m == "cyclic import" {
        return h("Files import each other in a loop", Some("Two files include or import each other."), Other);
    }
    if m.starts_with("maximum") && m.ends_with("depth exceeded") {
        return h(
            "A rule or function calls itself endlessly",
            Some("A show rule or function keeps calling itself. Check recursive rules."),
            Other,
        );
    }
    if m.contains("did not converge") {
        return h("Layout did not settle", Some("Counters or references keep changing between passes."), Other);
    }
    if m.starts_with("cannot reference") {
        return h(
            "This element can't be referenced",
            Some("Only numbered headings, figures and equations can be referenced with @."),
            Other,
        );
    }
    // Fallback: the Typst message, capitalized.
    let mut c = m.chars();
    let title: String = match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "Compile error".into(),
    };
    h(title, None, Other)
}

// ── LaTeX (Issue 6 §3.5) ─────────────────────────────────────────────────────

/// Between `` ` `` and `'` (TeX quotes a file or macro: ``File `siunitx.sty'``),
/// falling back to `'x'` (warnings: `Citation 'x' undefined`).
fn tex_quoted(msg: &str) -> Option<&str> {
    if let Some(start) = msg.find('`') {
        let rest = &msg[start + 1..];
        let end = rest.find(['\'', '`', '”']).unwrap_or(rest.len());
        return Some(rest[..end].trim());
    }
    let start = msg.find('\'')? + 1;
    let rest = &msg[start..];
    let end = rest.find('\'')?;
    Some(rest[..end].trim())
}

/// Between `"` or `“…”` (fontspec: `The font "X" cannot be found`).
fn dquoted(msg: &str) -> Option<&str> {
    let start = msg.find(['"', '“'])? + 1;
    let rest = &msg[start..];
    let end = rest.find(['"', '”'])?;
    Some(rest[..end].trim())
}

/// Parse `\begin{name}` / `\end{name}`.
fn environment(msg: &str) -> Option<&str> {
    let at = msg.find("\\begin{").or_else(|| msg.find("\\end{"))?;
    let rest = &msg[at + 7..];
    let end = rest.find('}')?;
    Some(rest[..end].trim())
}

/// A TeX command token after the last backslash in `msg` (`Undefined control
/// sequence: \autocitee` → `autocitee`).
fn command(msg: &str) -> Option<&str> {
    let at = msg.rfind('\\')? + 1;
    let rest = &msg[at..];
    let end = rest.find(|c: char| !(c.is_ascii_alphabetic() || c == '@')).unwrap_or(rest.len());
    (end > 0).then_some(&rest[..end])
}

/// `Package biblatex Error: Style 'apa' not found.` → `apa`.
fn biblatex_missing_style(message: &str) -> Option<String> {
    let rest = message.split("Package biblatex Error: Style '").nth(1)?;
    let end = rest.find('\'')?;
    let style = rest[..end].trim();
    rest[end..].contains("not found").then(|| style.to_string())
}

/// Map a TeX diagnostic message (from `latex_host::log`) to friendly copy.
///
/// Matches the 20 most common TeX errors (§3.5); the raw message stays in
/// "Details". "Did you mean" uses the command list from `latex-host`
/// (`latex-tools` owns the canonical one).
pub fn humanize_latex(message: &str, _hints: &[String], project_root: Option<&std::path::Path>) -> Humanized {
    use DiagKind::*;
    let m = message.trim();

    if let Some(rest) = m.strip_prefix("Missing letters") {
        let pdftex = rest.starts_with(" (pdfLaTeX)");
        let rest = rest.strip_prefix(" (pdfLaTeX)").unwrap_or(rest);
        let rest = rest.trim_start_matches(':').trim();
        if let Some((count, letters)) = parse_missing_letters(rest) {
            let word = if count == 1 { "letter" } else { "letters" };
            let title = format!("{count} {word} can't be printed: {letters}");
            let body = if pdftex {
                "pdfLaTeX can't print these letters. LuaLaTeX can use more fonts."
            } else {
                "No font on this computer has them. Choose or install a font that has them."
            };
            return h(title, Some(body), MissingLetters { count, letters, system_fonts: false, pdftex, latex: true });
        }
    }

    if let Some(style) = biblatex_missing_style(m) {
        let known =
            tw_core::citation::styles().into_iter().find(|s| s.biblatex.as_ref().is_some_and(|b| b.style == style));
        let label = known.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| style.clone());
        let package = tw_core::citation::biblatex_package_for_style(&style)
            .or_else(|| known.as_ref().and_then(|s| s.biblatex.as_ref().and_then(|b| b.package.clone())));
        let file = package.clone().unwrap_or_else(|| format!("biblatex-{style}"));
        let body = match package {
            Some(p) => format!("The LaTeX package {p} provides it. Install {p} to use this style."),
            None => "Check the style name in the biblatex options, or install the package that provides it.".into(),
        };
        return Humanized {
            title: format!("Citation style {label} is not installed"),
            body: Some(body),
            kind: MissingPackage { file },
        };
    }

    if let Some(rest) = m.strip_prefix("Undefined control sequence") {
        let command = rest.split_once(':').map(|(_, c)| c.trim()).or_else(|| command(m)).unwrap_or("");
        let command = command.trim_start_matches('\\').to_string();
        let near = latex_host::log::nearest_command(&command);
        let (body, title) = match near {
            Some(near) => (
                Some("Did you mean".to_string()),
                format!("\\{command} is not a known command. Did you mean \\{near}?"),
            ),
            None => (
                Some("Check the spelling, or load the package that defines it.".to_string()),
                format!("\\{command} is not a known command"),
            ),
        };
        return Humanized { title, body, kind: UnknownCommand { command } };
    }
    if m.contains("Missing $ inserted") {
        return h(
            "Missing $ — math needs an opening and closing $",
            Some("Put $…$ around inline math, or remove the stray $ if this is normal text."),
            TexSyntax,
        );
    }
    if m.starts_with("Runaway argument") || m.contains("File ended while scanning use") {
        return h(
            "A command's argument is not closed",
            Some("A { is opened but never closed, or a } is missing before the next command."),
            TexSyntax,
        );
    }
    if (m.contains("File `") && m.contains("' not found")) || m.contains("I can't find file") {
        let file = tex_quoted(m).unwrap_or_default().to_string();
        let title = if file.is_empty() { "File not found".to_string() } else { format!("File not found: {file}") };
        let kind = if file.ends_with(".sty") || file.ends_with(".cls") || file.ends_with(".tex") {
            MissingPackage { file: file.clone() }
        } else {
            FileNotFound { path: rel_to(project_root, &file) }
        };
        let body = if file.ends_with(".sty") || file.ends_with(".cls") {
            format!("The LaTeX package that provides {file} is not installed.")
        } else {
            "Check the file name, or create the file.".to_string()
        };
        return Humanized { title, body: Some(body), kind };
    }
    if m.contains("Missing \\begin{document}") {
        return h(
            "Missing \\begin{document}",
            Some("The text after the preamble must start with \\begin{document}."),
            TexSyntax,
        );
    }
    if m.contains("Environment") && m.contains("undefined") {
        let after = m.split("Environment ").nth(1).unwrap_or_default();
        let name = tex_quoted(m)
            .or_else(|| environment(m))
            .or_else(|| Some(after.split_whitespace().next()?.trim_matches(['\'', '`', '.'])))
            .unwrap_or_default()
            .to_string();
        let title = if name.is_empty() {
            "Environment is not defined".to_string()
        } else {
            format!("Environment {name} is not defined")
        };
        return Humanized {
            title,
            body: Some("Load the package that defines it, or fix the spelling.".into()),
            kind: EnvironmentNotFound { name },
        };
    }
    if m.contains("ended by \\end") {
        let name = environment(m).unwrap_or_default().to_string();
        let title = if name.is_empty() {
            "An environment is closed with the wrong \\end".to_string()
        } else {
            format!("Environment {name} is closed by the wrong \\end")
        };
        return Humanized { title, body: Some("Every \\begin{x} needs a matching \\end{x}.".into()), kind: TexSyntax };
    }
    if m.contains("Extra }") || m.contains("Extra }, or forgotten") || m.contains("Too many }") {
        return h("Extra closing brace }", Some("Remove the } or add the { it belongs to."), TexSyntax);
    }
    if m.contains("Missing } inserted") {
        return h("Missing closing brace }", Some("A { is opened here but never closed."), TexSyntax);
    }
    if m.contains("Misplaced alignment tab") {
        return h(
            "Can't use & here",
            Some("In a table, & separates cells. Elsewhere write \\& for a literal ampersand."),
            TexSyntax,
        );
    }
    if m.contains("Citation") && m.contains("undefined") {
        let key = tex_quoted(m).unwrap_or_default().to_string();
        return h(
            format!("Unknown citation key {key}"),
            Some("This key is not in your bibliography."),
            UnknownCitation { key },
        );
    }
    if m.contains("Reference") && m.contains("undefined") {
        let key = tex_quoted(m).unwrap_or_default().to_string();
        return h(
            format!("Unknown reference {key}"),
            Some("No heading, figure or equation has this label."),
            UnknownLabel { label: key },
        );
    }
    if m.contains("perhaps a missing \\item") {
        return h(
            "A list item is missing \\item",
            Some("Every entry in itemize/enumerate starts with \\item."),
            TexSyntax,
        );
    }
    if m.contains("TeX capacity exceeded") {
        return h(
            "TeX ran out of memory",
            Some("A recursive macro or a very large table caused this. Check the last command you added."),
            TexSyntax,
        );
    }
    if m.contains("Illegal parameter number") {
        return h(
            "Parameter # is not allowed outside a definition",
            Some("In normal text write \\# for a literal #, or define the macro with \\newcommand."),
            TexSyntax,
        );
    }
    if m.contains("Double superscript") {
        return h("Two superscripts in a row", Some("Write x^{a+b} instead of x^a^b."), TexSyntax);
    }
    if m.contains("Double subscript") {
        return h("Two subscripts in a row", Some("Write x_{a+b} instead of x_a_b."), TexSyntax);
    }
    if m.contains("Missing number, treated as zero") {
        return h("A number is missing", Some("This command expects a length or number, for example 1cm."), TexSyntax);
    }
    if m.contains("has an extra }") {
        return h("An argument has an extra }", Some("Check the braces of the command named in Details."), TexSyntax);
    }
    if m.contains("doesn't match its definition") {
        return h(
            "A command is used in a way it does not allow",
            Some("Check its arguments, or whether a package is missing."),
            TexSyntax,
        );
    }
    if m.contains("already defined") {
        let command = command(m).unwrap_or("").to_string();
        let title = if command.is_empty() {
            "This command is already defined".to_string()
        } else {
            format!("\\{command} is already defined")
        };
        return Humanized { title, body: Some("Use \\renewcommand or pick another name.".into()), kind: TexSyntax };
    }
    if m.contains("Unicode character") {
        return h(
            "This character needs a Unicode font",
            Some("Compile with LuaLaTeX or XeLaTeX, or replace the character."),
            TexSyntax,
        );
    }
    if m.contains("Unknown option") {
        let option = tex_quoted(m).or_else(|| dquoted(m)).unwrap_or_default().to_string();
        let title = if option.is_empty() {
            "Unknown package option".to_string()
        } else {
            format!("Unknown option “{option}”")
        };
        return Humanized { title, body: Some("Check the package options in your preamble.".into()), kind: TexSyntax };
    }
    if m.contains("cannot be found") || m.contains("not loadable") || (m.contains("Font") && m.contains("undefined")) {
        let family = dquoted(m).or_else(|| tex_quoted(m)).unwrap_or_default().to_string();
        let title = if family.is_empty() {
            "A font is not available".to_string()
        } else {
            format!("Font “{family}” is not installed")
        };
        return Humanized {
            title,
            body: Some("Pick an installed font in Document Settings › Typography.".into()),
            kind: UnknownFont { family },
        };
    }
    if m.contains("Missing \\right") {
        return h("Missing \\right. in math", Some("Every \\left( needs a matching \\right)."), TexSyntax);
    }
    if m.contains("Bad math environment delimiter") || m.contains("Display math should end with $$") {
        return h(
            "Math delimiters do not match",
            Some("Close inline math with $ and display math with $$ (or \\[ … \\])."),
            TexSyntax,
        );
    }
    if m.contains("There's no line here to end") {
        return h("\\newline has nothing to break", Some("Remove the \\newline or add text before it."), TexSyntax);
    }
    if m.contains("No \\title given") {
        return h("No title given", Some("Add \\title{…} before \\maketitle."), TexSyntax);
    }
    if m.contains("Emergency stop") || m.contains("Fatal error occurred") || m.contains("no output PDF file produced") {
        return h(
            "TeX stopped at a fatal error",
            Some("The first error above is the cause; fixing it usually fixes the rest."),
            TexSyntax,
        );
    }
    if m.starts_with("Overfull") {
        return h(
            "Content is wider than the page",
            Some("TeX usually still prints it; check the box warning in Details."),
            TexSyntax,
        );
    }
    if m.starts_with("Underfull") {
        return h(
            "A line or page is stretched too much",
            Some("TeX usually still prints it; check the box warning in Details."),
            TexSyntax,
        );
    }
    if m.starts_with("Missing character:") {
        return h(
            "A character is missing from the font",
            Some("The PDF shows a blank where this character should be. Pick a font that contains it."),
            TexSyntax,
        );
    }
    // Fallback: the TeX message, capitalized.
    let mut chars = m.chars();
    let title: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "LaTeX error".into(),
    };
    h(title, None, TexSyntax)
}

// ── Quick fixes ─────────────────────────────────────────────────────────────

/// What providers know about the project when a compile reports diagnostics.
#[derive(Debug, Clone, Default)]
pub struct FixContext {
    /// Project folder; lets the case quick fix inspect real file names.
    pub root: Option<std::path::PathBuf>,
    /// Keys from the project's `.bib` files.
    pub bib_keys: Vec<String>,
    /// Bibliography file for "Add to refs.bib…" and its current text.
    pub bib_file: Option<(String, String)>,
    /// Labels defined in the project's Typst/LaTeX files.
    pub labels: Vec<String>,
    /// Installed font families.
    pub fonts: Vec<String>,
}

/// The diagnostic being fixed: its kind, file and byte range in `text`.
pub struct FixTarget<'a> {
    pub kind: &'a DiagKind,
    pub path: Option<&'a str>,
    pub text: Option<&'a str>,
    pub range: Range<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FixOutput {
    /// Replaces the humanized body ("Did you mean").
    pub body: Option<String>,
    /// Accent-mono suggestion after the body ("@corrigan2024segmentlevel").
    pub suggestion: Option<String>,
    pub fixes: Vec<QuickFix>,
    /// Small meta line in the problem list ("王小明 · line 9", "Line 10").
    pub meta: Option<String>,
    /// Quiet note under the action in the problem list.
    pub note: Option<String>,
}

pub trait QuickFixProvider: Send + Sync {
    fn fixes(&self, target: &FixTarget<'_>, ctx: &FixContext) -> Option<FixOutput>;
}

/// The providers, in priority order (the first that answers wins).
pub fn providers() -> Vec<Box<dyn QuickFixProvider>> {
    vec![
        Box::new(CiteKeyFix),
        Box::new(LabelFix),
        Box::new(UnknownCommandFix),
        Box::new(FontFix),
        Box::new(MissingLettersFix),
        Box::new(CaseFix),
        Box::new(MissingPackageFix),
        Box::new(MissingFileFix),
    ]
}

pub fn quick_fixes(target: &FixTarget<'_>, ctx: &FixContext) -> FixOutput {
    providers().iter().find_map(|p| p.fixes(target, ctx)).unwrap_or_default()
}

/// Nearest candidates by Damerau-Levenshtein (case-insensitive), best first.
pub fn nearest<'a>(word: &str, candidates: &'a [String], max: usize) -> Vec<&'a str> {
    let w = word.to_lowercase();
    let limit = (w.chars().count() / 3).max(2);
    let mut scored: Vec<(usize, &str)> = candidates
        .iter()
        .filter(|c| c.as_str() != word)
        .map(|c| (strsim::damerau_levenshtein(&w, &c.to_lowercase()), c.as_str()))
        .filter(|(d, _)| *d <= limit)
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(max).map(|(_, c)| c).collect()
}

/// Edit replacing the first occurrence of `old` inside `range` with `new`.
fn replace_in_span(path: &str, text: &str, range: &Range<usize>, old: &str, new: &str) -> Option<FileEdit> {
    let end = range.end.min(text.len());
    let start = range.start.min(end);
    let span = text.get(start..end)?;
    let at = start + span.find(old)?;
    Some(FileEdit {
        path: path.to_string(),
        from: str_byte_to_utf16(text, at),
        to: str_byte_to_utf16(text, at + old.len()),
        insert: new.to_string(),
    })
}

fn did_you_mean(first: &str, prefix: &str) -> (Option<String>, Option<String>) {
    (Some("Did you mean".to_string()), Some(format!("{prefix}{first}")))
}

/// Unknown cite key → nearest bib keys + "Add to refs.bib…".
pub struct CiteKeyFix;

impl QuickFixProvider for CiteKeyFix {
    fn fixes(&self, t: &FixTarget<'_>, ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::UnknownCitation { key } = t.kind else { return None };
        // refs.bib holds every library paper (Issue 3 §1.3), so `bib_keys` covers library keys.
        let near = nearest(key, &ctx.bib_keys, 3);
        let mut out = FixOutput::default();
        if let (Some(first), Some(path), Some(text)) = (near.first(), t.path, t.text) {
            (out.body, out.suggestion) = did_you_mean(first, "@");
            for (i, k) in near.iter().enumerate() {
                if let Some(edit) = replace_in_span(path, text, &t.range, key, k) {
                    let title = if i == 0 { "Fix".to_string() } else { format!("Use @{k}") };
                    out.fixes.push(QuickFix { title, edits: vec![edit], action: None });
                }
                if i == 0 {
                    out.fixes.extend(add_to_bib(key, ctx));
                }
            }
        } else {
            out.fixes.extend(add_to_bib(key, ctx));
        }
        Some(out)
    }
}

fn add_to_bib(key: &str, ctx: &FixContext) -> Option<QuickFix> {
    let (path, text) = ctx.bib_file.clone().unwrap_or_else(|| ("refs.bib".into(), String::new()));
    // A library-managed refs.bib (Issue 3): add the paper through the Add Paper sheet, key kept.
    if text.contains(library::bib::MARKER) {
        return Some(QuickFix {
            title: format!("Add to {}…", path.rsplit('/').next().unwrap_or(&path)),
            edits: Vec::new(),
            action: Some(FixAction::AddReference { key: key.to_string() }),
        });
    }
    let sep = if text.is_empty() || text.ends_with("\n\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let stub = format!("{sep}@misc{{{key},\n  title = {{}},\n  author = {{}},\n  year = {{}},\n}}\n");
    let end = str_byte_to_utf16(&text, text.len());
    // Cursor inside `title = {|}`.
    let title_at = stub.find("title = {").map(|i| i + "title = {".len()).unwrap_or(0);
    Some(QuickFix {
        title: format!("Add to {}…", path.rsplit('/').next().unwrap_or(&path)),
        edits: vec![FileEdit { path: path.clone(), from: end, to: end, insert: stub.clone() }],
        action: Some(FixAction::OpenFile { path, offset: Some(end + str_byte_to_utf16(&stub, title_at)) }),
    })
}

/// Unknown label → nearest labels.
pub struct LabelFix;

impl QuickFixProvider for LabelFix {
    fn fixes(&self, t: &FixTarget<'_>, ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::UnknownLabel { label } = t.kind else { return None };
        let near = nearest(label, &ctx.labels, 3);
        let mut out = FixOutput::default();
        let (Some(first), Some(path), Some(text)) = (near.first(), t.path, t.text) else { return Some(out) };
        (out.body, out.suggestion) = did_you_mean(first, "@");
        for (i, l) in near.iter().enumerate() {
            if let Some(edit) = replace_in_span(path, text, &t.range, label, l) {
                let title = if i == 0 { "Fix".to_string() } else { format!("Use @{l}") };
                out.fixes.push(QuickFix { title, edits: vec![edit], action: None });
            }
        }
        Some(out)
    }
}

/// Unknown TeX command → nearest command name from `latex-host`'s list.
pub struct UnknownCommandFix;

impl QuickFixProvider for UnknownCommandFix {
    fn fixes(&self, t: &FixTarget<'_>, _ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::UnknownCommand { command } = t.kind else { return None };
        let near = latex_host::log::nearest_command(command)?;
        let mut out = FixOutput {
            body: Some("Did you mean".into()),
            suggestion: Some(format!("\\{near}")),
            fixes: Vec::new(),
            ..Default::default()
        };
        if let (Some(path), Some(text)) = (t.path, t.text)
            && let Some(edit) = replace_in_span(path, text, &t.range, &format!("\\{command}"), &format!("\\{near}"))
        {
            out.fixes.push(QuickFix { title: "Fix".into(), edits: vec![edit], action: None });
        }
        Some(out)
    }
}

/// Unknown font → installed fonts (nearest first, else the first few).
pub struct FontFix;

impl QuickFixProvider for FontFix {
    fn fixes(&self, t: &FixTarget<'_>, ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::UnknownFont { family } = t.kind else { return None };
        let mut picks: Vec<&str> = nearest(family, &ctx.fonts, 3);
        if picks.is_empty() {
            picks = ctx.fonts.iter().take(3).map(String::as_str).collect();
        }
        let mut out = FixOutput::default();
        if let (Some(path), Some(text)) = (t.path, t.text) {
            for f in &picks {
                // The span covers the font argument (string or array); replace the quoted name.
                let edit = replace_in_span(path, text, &t.range, &format!("\"{family}\""), &format!("\"{f}\""))
                    .or_else(|| replace_in_span(path, text, &t.range, family, f));
                if let Some(edit) = edit {
                    out.fixes.push(QuickFix { title: format!("Use {f}"), edits: vec![edit], action: None });
                }
            }
        }
        if let Some(first) = picks.first() {
            out.body = Some("Installed fonts include".into());
            out.suggestion = Some((*first).to_string());
        }
        Some(out)
    }
}

/// Missing letters (Issue 12 §4): "Use System Fonts" when system fonts are off,
/// "Switch to LuaLaTeX" for pdfLaTeX, and the letters + line for the problem list.
pub struct MissingLettersFix;

impl QuickFixProvider for MissingLettersFix {
    fn fixes(&self, t: &FixTarget<'_>, _ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::MissingLetters { letters, system_fonts, pdftex, latex, .. } = t.kind else { return None };
        let line = t.text.map(|text| {
            let at = t.range.start.min(text.len());
            text[..at].matches('\n').count() as u32 + 1
        });
        let mut out = FixOutput::default();
        if *latex {
            out.meta = line.map(|l| format!("Line {l}"));
            if *pdftex {
                out.fixes.push(QuickFix {
                    title: "Switch to LuaLaTeX".into(),
                    edits: Vec::new(),
                    action: Some(FixAction::SwitchToLuaLatex),
                });
            }
        } else if *system_fonts {
            out.meta = line.map(|l| format!("Line {l}"));
        } else {
            out.meta = Some(match line {
                Some(l) => format!("{letters} · line {l}"),
                None => letters.clone(),
            });
            out.note = Some("The document may look different on another computer.".into());
            out.fixes.push(QuickFix {
                title: "Use System Fonts".into(),
                edits: Vec::new(),
                action: Some(FixAction::UseSystemFonts),
            });
        }
        Some(out)
    }
}

/// File not found only because the include/image/bibliography wrote a different
/// capitalization than the file on disk (projects moved from macOS/Windows to a
/// case-sensitive Linux folder). Only runs for a real compiler "file not found"
/// diagnostic, so a case-insensitive Mac/Windows build never reports it falsely.
pub struct CaseFix;

impl QuickFixProvider for CaseFix {
    fn fixes(&self, t: &FixTarget<'_>, ctx: &FixContext) -> Option<FixOutput> {
        let root = ctx.root.as_deref()?;
        let path = match t.kind {
            DiagKind::FileNotFound { path } => path.clone(),
            // LaTeX reports missing .tex files as a package-style "File `…' not found".
            DiagKind::MissingPackage { file } if file.ends_with(".tex") => rel_to(Some(root), file),
            _ => return None,
        };
        let (file_path, text) = (t.path?, t.text?);
        let actual = tw_core::fsutil::actual_case_path(root, &path)?;
        let rel_wrong = rel_from(file_path, &path);
        let rel_actual = rel_from(file_path, &actual);
        let mut pairs: Vec<(String, String)> = vec![(rel_wrong, rel_actual)];
        if let Some(stem) = path.strip_suffix(".tex") {
            let actual_stem = actual.strip_suffix(".tex").unwrap_or(&actual);
            pairs.push((rel_from(file_path, stem), rel_from(file_path, actual_stem)));
        }
        pairs.push((path.clone(), actual.clone()));
        pairs.retain(|(old, new)| old != new && !old.is_empty());
        pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        let (at, old_len, new) = replacement(text, &t.range, &pairs)?;
        let edit = FileEdit {
            path: file_path.to_string(),
            from: str_byte_to_utf16(text, at),
            to: str_byte_to_utf16(text, at + old_len),
            insert: new,
        };
        Some(FixOutput {
            body: Some("The file exists with a different capitalization.".into()),
            suggestion: None,
            fixes: vec![QuickFix { title: "Fix capitalization".into(), edits: vec![edit], action: None }],
            ..Default::default()
        })
    }
}

/// Project-relative target as seen from the directory of `from_file` (`../figures/a.png`).
fn rel_from(from_file: &str, target: &str) -> String {
    let base: Vec<&str> = from_file.split('/').collect();
    let base = &base[..base.len().saturating_sub(1)];
    let parts: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    let common = base.iter().zip(parts.iter()).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; base.len() - common];
    out.extend_from_slice(&parts[common..]);
    out.join("/")
}

/// Find `old` inside the diagnostic range first, else a unique occurrence in the file.
fn replacement(text: &str, range: &Range<usize>, pairs: &[(String, String)]) -> Option<(usize, usize, String)> {
    let end = range.end.min(text.len());
    let start = range.start.min(end);
    if let Some(span) = text.get(start..end) {
        for (old, new) in pairs {
            if let Some(i) = span.find(old.as_str()) {
                return Some((start + i, old.len(), new.clone()));
            }
        }
    }
    for (old, new) in pairs {
        let mut at = None;
        let mut hits = 0;
        for (i, _) in text.match_indices(old.as_str()) {
            hits += 1;
            at = Some(i);
        }
        if hits == 1 {
            return Some((at?, old.len(), new.clone()));
        }
    }
    None
}

/// Missing biblatex style package → "Install biblatex-apa".
pub struct MissingPackageFix;

impl QuickFixProvider for MissingPackageFix {
    fn fixes(&self, t: &FixTarget<'_>, _ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::MissingPackage { file } = t.kind else { return None };
        if !file.starts_with("biblatex-") {
            return None;
        }
        Some(FixOutput {
            fixes: vec![QuickFix {
                title: format!("Install {file}"),
                edits: vec![],
                action: Some(FixAction::InstallPackage { package: file.clone() }),
            }],
            ..Default::default()
        })
    }
}

/// Missing file → "Create file" / "Choose file…".
pub struct MissingFileFix;

impl QuickFixProvider for MissingFileFix {
    fn fixes(&self, t: &FixTarget<'_>, _ctx: &FixContext) -> Option<FixOutput> {
        let DiagKind::FileNotFound { path } = t.kind else { return None };
        if path.is_empty() || path.starts_with('/') {
            return Some(FixOutput::default());
        }
        let mut fixes = Vec::new();
        let creatable = doc_tools::Lang::of_path(path).is_some() || path.ends_with(".bib") || path.ends_with(".yml");
        if creatable {
            fixes.push(QuickFix {
                title: "Create file".into(),
                edits: vec![],
                action: Some(FixAction::CreateFile { path: path.clone() }),
            });
        }
        fixes.push(QuickFix {
            title: "Choose file…".into(),
            edits: vec![],
            action: Some(FixAction::ChooseFile { path: path.clone() }),
        });
        Some(FixOutput { body: None, suggestion: None, fixes, ..Default::default() })
    }
}

/// Keys of a `.bib` file (`@type{key,`), in file order.
pub fn bib_keys(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in text.lines() {
        let l = line.trim_start();
        let Some(rest) = l.strip_prefix('@') else { continue };
        let Some(open) = rest.find(['{', '(']) else { continue };
        let kind = rest[..open].trim().to_ascii_lowercase();
        if matches!(kind.as_str(), "comment" | "string" | "preamble") {
            continue;
        }
        let key = rest[open + 1..].split(',').next().unwrap_or("").trim();
        if !key.is_empty() {
            keys.push(key.to_string());
        }
    }
    keys
}

/// Does an unknown `@x` look like a citation key rather than a label?
/// Labels in this app are namespaced (`ch:`, `tab:`, `fig:`, `sec:`, `eq:`).
pub fn looks_like_cite(label: &str, ctx: &FixContext) -> bool {
    if label.contains(':') {
        return false;
    }
    if !ctx.bib_keys.is_empty() && !nearest(label, &ctx.bib_keys, 1).is_empty() {
        return true;
    }
    nearest(label, &ctx.labels, 1).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hz(m: &str) -> Humanized {
        humanize(m, &[], Some(std::path::Path::new("/p")), &|l| !l.contains(':'))
    }

    #[test]
    fn humanize_table() {
        let cases: &[(&str, &str)] = &[
            ("key `foo2020` does not exist in the bibliography", "Unknown citation key foo2020"),
            (
                "label `<corrigan2024segmentleve>` does not exist in the document",
                "Unknown citation key corrigan2024segmentleve",
            ),
            ("label `<tab:eval-main>` does not exist in the document", "Unknown reference @tab:eval-main"),
            ("label `<ch:intro>` occurs multiple times in the document", "Label <ch:intro> is used more than once"),
            ("the document does not contain a bibliography", "No bibliography in the document"),
            ("file not found (searched at /p/chapters/07-x.typ)", "File not found: chapters/07-x.typ"),
            ("file not found, searched at /p/figures/a.png", "File not found: figures/a.png"),
            ("unknown font family: comic neue", "Font \u{201c}comic neue\u{201d} is not installed"),
            ("unclosed delimiter", "Missing closing bracket"),
            ("unclosed string", "Missing closing quote"),
            ("expected expression", "Something is missing after #"),
            ("unknown variable: foo", "Unknown name \u{201c}foo\u{201d}"),
            ("expected length, found string", "Wrong kind of value: expected length, got string"),
            ("package not found (searched for @preview/cetz:9.9.9)", "Package @preview/cetz:9.9.9 not found"),
            ("failed to download package (network error)", "Package download failed"),
            ("unknown image format", "This image can't be read"),
            ("failed to decode image (bad png)", "This image can't be read"),
            ("unknown symbol modifier", "Unknown symbol variant in math"),
            ("cyclic import", "Files import each other in a loop"),
            ("maximum show rule depth exceeded", "A rule or function calls itself endlessly"),
            ("the character `!` is not valid in code", "\u{201c}!\u{201d} can't be used in code"),
            ("missing argument: body", "Missing argument \u{201c}body\u{201d}"),
            ("something new", "Something new"),
        ];
        assert!(cases.len() >= 15);
        for (msg, title) in cases {
            assert_eq!(hz(msg).title, *title, "{msg}");
        }
        let math = humanize(
            "unknown variable: alpah",
            &["if you meant to display multiple letters as is, try adding spaces between each letter: `a l p a h`"
                .into()],
            None,
            &|_| true,
        );
        assert_eq!(math.title, "Unknown symbol \u{201c}alpah\u{201d} in math");
    }

    fn ctx() -> FixContext {
        let bib =
            "@inproceedings{corrigan2024segmentlevel,\n  title = {Tessera},\n}\n@article{abernathy2020selecting,\n}\n";
        FixContext {
            root: None,
            bib_keys: bib_keys(bib),
            bib_file: Some(("refs.bib".into(), bib.into())),
            labels: vec!["tab:granularity".into(), "ch:retrieval".into()],
            fonts: vec!["Libertinus Serif".into(), "New Computer Modern".into(), "Source Sans 3".into()],
        }
    }

    #[test]
    fn bib_key_scan() {
        assert_eq!(bib_keys("@comment{x}\n @Article{ a1 ,\n}\n@misc(b2,\n)"), ["a1", "b2"]);
    }

    #[test]
    fn unknown_cite_suggests_nearest_key_like_03e() {
        let text = "While Lattice-Sequence commits\nthe whole output @abernathy2020selecting, Tessera @corrigan2024segmentleve\n";
        let start = text.find("@corrigan2024segmentleve").unwrap();
        let c = ctx();
        let hmz = humanize("label `<corrigan2024segmentleve>` does not exist in the document", &[], None, &|l| {
            looks_like_cite(l, &c)
        });
        assert_eq!(hmz.title, "Unknown citation key corrigan2024segmentleve");
        let t = FixTarget {
            kind: &hmz.kind,
            path: Some("chapters/03-retrieval.typ"),
            text: Some(text),
            range: start..start + "@corrigan2024segmentleve".len(),
        };
        let out = quick_fixes(&t, &c);
        assert_eq!(out.body.as_deref(), Some("Did you mean"));
        assert_eq!(out.suggestion.as_deref(), Some("@corrigan2024segmentlevel"));
        let titles: Vec<_> = out.fixes.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Fix", "Add to refs.bib…"]);
        let fix = &out.fixes[0].edits[0];
        let u = |b: usize| str_byte_to_utf16(text, b);
        assert_eq!(
            (fix.from, fix.to, fix.insert.as_str()),
            (u(start + 1), u(start + 1 + "corrigan2024segmentleve".len()), "corrigan2024segmentlevel")
        );
        let add = &out.fixes[1];
        assert!(add.edits[0].insert.contains("@misc{corrigan2024segmentleve,"));
        assert_eq!(add.edits[0].path, "refs.bib");
        assert!(matches!(add.action, Some(FixAction::OpenFile { ref path, offset: Some(_) }) if path == "refs.bib"));
    }

    #[test]
    fn unknown_label_and_font_and_file() {
        let c = ctx();
        let text = "see @tab:granulrity and #set text(font: \"Libertinus Serf\")";
        let k = DiagKind::UnknownLabel { label: "tab:granulrity".into() };
        let out = quick_fixes(&FixTarget { kind: &k, path: Some("a.typ"), text: Some(text), range: 4..19 }, &c);
        assert_eq!(out.suggestion.as_deref(), Some("@tab:granularity"));
        assert_eq!(out.fixes[0].edits[0].insert, "tab:granularity");

        let at = text.find("\"Libertinus").unwrap();
        let k = DiagKind::UnknownFont { family: "Libertinus Serf".into() };
        let out =
            quick_fixes(&FixTarget { kind: &k, path: Some("a.typ"), text: Some(text), range: at..text.len() - 1 }, &c);
        assert_eq!(out.fixes[0].title, "Use Libertinus Serif");
        assert_eq!(out.fixes[0].edits[0].insert, "\"Libertinus Serif\"");

        let k = DiagKind::FileNotFound { path: "chapters/07-outlook.typ".into() };
        let out = quick_fixes(&FixTarget { kind: &k, path: Some("main.typ"), text: Some(""), range: 0..0 }, &c);
        let titles: Vec<_> = out.fixes.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["Create file", "Choose file…"]);
    }

    #[test]
    fn nearest_is_damerau() {
        let keys = vec![
            "corrigan2024segmentlevel".to_string(),
            "hollister2023tutorial".to_string(),
            "abernathy2020selecting".to_string(),
        ];
        assert_eq!(nearest("corrigan2024segmentleve", &keys, 3), ["corrigan2024segmentlevel"], "transposition = 1");
        assert!(nearest("zzz", &keys, 3).is_empty());
    }

    fn tex(m: &str) -> Humanized {
        humanize_latex(m, &[], Some(std::path::Path::new("/p")))
    }

    #[test]
    fn humanize_latex_table_covers_the_common_errors() {
        let cases: &[(&str, &str)] = &[
            ("Undefined control sequence: \\autocitee", "\\autocitee is not a known command. Did you mean \\autocite?"),
            ("Missing $ inserted.", "Missing $ — math needs an opening and closing $"),
            ("Runaway argument?", "A command's argument is not closed"),
            ("File `siunitx.sty' not found.", "File not found: siunitx.sty"),
            ("I can't find file `chapters/07.tex'.", "File not found: chapters/07.tex"),
            ("Missing \\begin{document}", "Missing \\begin{document}"),
            ("Environment tabel undefined.", "Environment tabel is not defined"),
            ("Extra }, or forgotten \\endgroup.", "Extra closing brace }"),
            ("Missing } inserted.", "Missing closing brace }"),
            ("Misplaced alignment tab character &.", "Can't use & here"),
            ("Citation 'corrigan2024segmentleve' undefined", "Unknown citation key corrigan2024segmentleve"),
            ("Reference 'fig:arch' undefined", "Unknown reference fig:arch"),
            ("LaTeX Error: Something's wrong--perhaps a missing \\item.", "A list item is missing \\item"),
            ("TeX capacity exceeded, sorry [input stack size=5000].", "TeX ran out of memory"),
            ("Illegal parameter number in definition of \\foo.", "Parameter # is not allowed outside a definition"),
            ("Double superscript.", "Two superscripts in a row"),
            ("Double subscript.", "Two subscripts in a row"),
            ("Missing number, treated as zero.", "A number is missing"),
            ("Argument of \\foo has an extra }.", "An argument has an extra }"),
            ("Use of \\foo doesn't match its definition.", "A command is used in a way it does not allow"),
            ("Command \\foo already defined.", "\\foo is already defined"),
            (
                "Package inputenc Error: Unicode character (U+2013) not set up for use with LaTeX.",
                "This character needs a Unicode font",
            ),
            ("Package babel Error: Unknown option `french'.", "Unknown option “french”"),
            ("Package fontspec Error: The font \"Comic Sans\" cannot be found.", "Font “Comic Sans” is not installed"),
            ("Missing \\right. inserted.", "Missing \\right. in math"),
            ("Bad math environment delimiter.", "Math delimiters do not match"),
            ("There's no line here to end.", "\\newline has nothing to break"),
            ("LaTeX Error: No \\title given.", "No title given"),
            ("! Emergency stop.", "TeX stopped at a fatal error"),
            ("Overfull \\hbox (12.0pt too wide) in paragraph at lines 4--5", "Content is wider than the page"),
            (
                "Underfull \\vbox (badness 10000) has occurred while \\output is active",
                "A line or page is stretched too much",
            ),
            ("Missing character: There is no – in font Libertinus.", "A character is missing from the font"),
        ];
        assert!(cases.len() >= 20);
        for (msg, title) in cases {
            assert_eq!(tex(msg).title, *title, "{msg}");
        }
    }

    #[test]
    fn missing_biblatex_style_names_the_package_and_offers_install() {
        let hz = tex("Package biblatex Error: Style 'apa' not found.");
        assert_eq!(hz.title, "Citation style APA 7th is not installed");
        assert!(hz.body.as_deref().unwrap().contains("biblatex-apa"));
        assert!(matches!(&hz.kind, DiagKind::MissingPackage { file } if file == "biblatex-apa"));
        let out = quick_fixes(
            &FixTarget { kind: &hz.kind, path: Some("main.tex"), text: Some(""), range: 0..0 },
            &FixContext::default(),
        );
        assert_eq!(out.fixes[0].title, "Install biblatex-apa");
        assert!(
            matches!(&out.fixes[0].action, Some(FixAction::InstallPackage { package }) if package == "biblatex-apa")
        );

        let unknown = tex("Package biblatex Error: Style 'nope' not found.");
        assert!(unknown.title.contains("nope"));
        assert!(unknown.body.is_some());
    }

    #[test]
    fn latex_humanizer_keeps_fix_kinds() {
        let command = tex("Undefined control sequence: \\autocitee");
        assert!(matches!(&command.kind, DiagKind::UnknownCommand { command } if command == "autocitee"));
        assert_eq!(command.body.as_deref(), Some("Did you mean"));

        let cite = tex("Citation 'corrigan2024segmentleve' undefined");
        assert!(matches!(&cite.kind, DiagKind::UnknownCitation { key } if key == "corrigan2024segmentleve"));
        let package = tex("File `siunitx.sty' not found.");
        assert!(matches!(&package.kind, DiagKind::MissingPackage { file } if file == "siunitx.sty"));
        let env = tex("Environment tabel undefined.");
        assert!(matches!(&env.kind, DiagKind::EnvironmentNotFound { name } if name == "tabel"));
    }

    #[test]
    fn missing_letters_speak_plain_words_and_offer_the_fix() {
        let msg = "Missing letters: 3 letters (王小明)";
        let off = humanize(msg, &["System fonts are off.".into()], None, &|_| false);
        assert_eq!(off.title, "3 letters can't be printed with the installed fonts");
        assert_eq!(off.body, None);
        let text = "= Certificate\n\nThis is to certify that 王小明 served.\n";
        let at = text.find('王').unwrap();
        let yes = quick_fixes(
            &FixTarget { kind: &off.kind, path: Some("main.typ"), text: Some(text), range: at..at + 3 },
            &FixContext::default(),
        );
        assert_eq!(yes.meta.as_deref(), Some("王小明 · line 3"));
        assert_eq!(yes.note.as_deref(), Some("The document may look different on another computer."));
        assert_eq!(yes.fixes[0].title, "Use System Fonts");
        assert!(yes.fixes[0].edits.is_empty());
        assert_eq!(yes.fixes[0].action, Some(FixAction::UseSystemFonts));

        let on = humanize(msg, &["System fonts are on.".into()], None, &|_| false);
        assert_eq!(on.title, "3 letters can't be printed: 王小明");
        assert_eq!(on.body.as_deref(), Some("No font on this computer has them. Install a font that has them."));
        let no = quick_fixes(
            &FixTarget { kind: &on.kind, path: Some("main.typ"), text: Some(text), range: at..at + 3 },
            &FixContext::default(),
        );
        assert!(no.fixes.is_empty(), "no button when system fonts are already on");
        assert_eq!(no.meta.as_deref(), Some("Line 3"));
    }

    #[test]
    fn missing_letters_latex_offers_lualatex_for_pdflatex() {
        let pdf = tex("Missing letters (pdfLaTeX): 3 letters (王小明)");
        assert_eq!(pdf.title, "3 letters can't be printed: 王小明");
        assert_eq!(pdf.body.as_deref(), Some("pdfLaTeX can't print these letters. LuaLaTeX can use more fonts."));
        let text = "\\begin{document}\n王小明\n\\end{document}\n";
        let at = text.find('王').unwrap();
        let out = quick_fixes(
            &FixTarget { kind: &pdf.kind, path: Some("main.tex"), text: Some(text), range: at..at + 9 },
            &FixContext::default(),
        );
        assert_eq!(out.meta.as_deref(), Some("Line 2"));
        assert_eq!(out.fixes[0].title, "Switch to LuaLaTeX");
        assert_eq!(out.fixes[0].action, Some(FixAction::SwitchToLuaLatex));

        let lua = tex("Missing letters: 3 letters (王小明)");
        assert_eq!(lua.title, "3 letters can't be printed: 王小明");
        assert_eq!(
            lua.body.as_deref(),
            Some("No font on this computer has them. Choose or install a font that has them.")
        );
        let out = quick_fixes(
            &FixTarget { kind: &lua.kind, path: Some("main.tex"), text: Some(text), range: 0..0 },
            &FixContext::default(),
        );
        assert!(out.fixes.is_empty(), "LuaLaTeX says to choose or install a font");
    }

    #[test]
    fn unknown_command_suggests_and_fixes() {
        let text = "See \\autocitee{corrigan2024segmentlevel}.";
        let start = text.find("\\autocitee").unwrap();
        let hz = tex("Undefined control sequence: \\autocitee");
        let out = quick_fixes(
            &FixTarget { kind: &hz.kind, path: Some("chapters/01.tex"), text: Some(text), range: start..start + 10 },
            &FixContext::default(),
        );
        assert_eq!(out.suggestion.as_deref(), Some("\\autocite"));
        assert_eq!(out.fixes[0].title, "Fix");
        assert_eq!(out.fixes[0].edits[0].insert, "\\autocite");
    }

    #[test]
    fn case_fix_repairs_include_image_and_bib_capitalization() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::create_dir_all(root.join("figures")).unwrap();
        std::fs::write(root.join("chapters/chapter1.typ"), "= Intro\n").unwrap();
        std::fs::write(root.join("figures/plot.png"), "x").unwrap();
        std::fs::write(root.join("refs.bib"), "x").unwrap();
        let mut c = FixContext { root: Some(root.to_path_buf()), ..FixContext::default() };

        let typst = "#include \"chapters/Chapter1.typ\"\n#image(\"figures/Plot.png\")\n#bibliography(\"Refs.bib\")";
        for (wrong, right, file) in [
            ("chapters/Chapter1.typ", "chapters/chapter1.typ", "chapters/chapter1.typ"),
            ("figures/Plot.png", "figures/plot.png", "figures/plot.png"),
            ("Refs.bib", "refs.bib", "refs.bib"),
        ] {
            let at = typst.find(wrong).unwrap();
            let k = DiagKind::FileNotFound {
                path: right.replace("chapter1", "Chapter1").replace("plot", "Plot").replace("refs", "Refs"),
            };
            let out = quick_fixes(
                &FixTarget { kind: &k, path: Some("main.typ"), text: Some(typst), range: at..at + wrong.len() },
                &c,
            );
            assert_eq!(out.fixes[0].title, "Fix capitalization");
            let e = &out.fixes[0].edits[0];
            assert_eq!(e.path, "main.typ");
            assert_eq!(e.insert, right);
            assert_eq!((e.from, e.to), (str_byte_to_utf16(typst, at), str_byte_to_utf16(typst, at + wrong.len())));
            let _ = file;
        }

        // LaTeX writes `\include{Chapter1}` without `.tex`; the diagnostic names `Chapter1.tex`.
        std::fs::write(root.join("chapters/chapter1.tex"), "x").unwrap();
        let latex = "\\include{chapters/Chapter1}\n";
        let k = DiagKind::MissingPackage { file: "chapters/Chapter1.tex".into() };
        let out =
            quick_fixes(&FixTarget { kind: &k, path: Some("main.tex"), text: Some(latex), range: 0..latex.len() }, &c);
        assert_eq!(out.fixes[0].title, "Fix capitalization");
        assert_eq!(out.fixes[0].edits[0].insert, "chapters/chapter1");

        // Exact case already on disk: no capitalization fix, the regular missing-file fixes show.
        let k = DiagKind::FileNotFound { path: "chapters/chapter1.tex".into() };
        let out = quick_fixes(
            &FixTarget { kind: &k, path: Some("main.tex"), text: Some(latex), range: 0..latex.len() },
            &FixContext { root: Some(root.to_path_buf()), ..FixContext::default() },
        );
        let _ = &mut c;
        assert!(out.fixes.iter().all(|f| f.title != "Fix capitalization"), "no false case fix");
    }

    /// Test provider for the project-warning seam (slice `unfilled` will replace it).
    struct TestUnfilledProvider;

    impl ProjectWarningProvider for TestUnfilledProvider {
        fn warnings(&self, ctx: &ProjectWarningContext) -> Vec<ProjectWarning> {
            let Some(text) = ctx.texts.get("main.typ") else { return Vec::new() };
            text.match_indices("⟦Service period⟧")
                .map(|(at, m)| {
                    ProjectWarning::new("Fill in: Service period", "main.typ", at..at + m.len())
                        .body("Nobody has typed this yet. It would be printed as it is.")
                        .note("Used in the certificate.")
                })
                .collect()
        }
    }

    #[test]
    fn project_warning_provider_joins_the_list_with_select_range_action() {
        let text = "= Certificate\n\nThis is to certify that 王小明 served from ⟦Service period⟧.\n";
        let at = text.find("⟦Service period⟧").unwrap();
        let mut texts = BTreeMap::new();
        texts.insert("main.typ".to_string(), text.to_string());
        let ctx = ProjectWarningContext {
            root: PathBuf::from("/p"),
            files: vec!["main.typ".into()],
            document_files: vec!["main.typ".into()],
            texts,
            latex: false,
        };
        let providers: Vec<&dyn ProjectWarningProvider> = vec![&TestUnfilledProvider];
        let out = project_warning_dtos(&providers, &ctx, 7, 0);
        assert_eq!(out.len(), 1);
        let d = &out[0];
        assert_eq!(d.id, "7-w0");
        assert_eq!(d.severity, DiagSeverity::Warning);
        assert_eq!(d.title, "Fill in: Service period");
        assert_eq!(d.body.as_deref(), Some("Nobody has typed this yet. It would be printed as it is."));
        assert_eq!(d.note.as_deref(), Some("Used in the certificate."));
        assert_eq!(d.path.as_deref(), Some("main.typ"));
        assert_eq!(d.line, 3);
        assert_eq!(d.meta.as_deref(), Some("Line 3"));
        // UTF-16 offsets: the CJK name and the two markers are one UTF-16 unit each.
        let from = text[..at].encode_utf16().count() as u32;
        let to = from + "⟦Service period⟧".encode_utf16().count() as u32;
        assert_eq!((d.from, d.to), (from, to));
        assert_eq!(d.fixes.len(), 1);
        assert_eq!(d.fixes[0].title, "Select Field");
        assert!(d.fixes[0].edits.is_empty());
        assert_eq!(d.fixes[0].action, Some(FixAction::SelectRange { path: "main.typ".into(), from, to }));
    }
}
