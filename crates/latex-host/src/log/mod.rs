//! TeX log parser → diagnostics (Issue 6 §3.5).
//!
//! TeX is line-oriented but not structured: `-file-line-error` gives
//! `file:line: message` for many errors, other errors start with `!` and carry
//! the location on a following `l.<line>` line, and warnings use
//! `LaTeX Warning:` / `Package <name> Warning:`. The parser keeps everything it
//! does not recognise out of the way and never fails on a broken log.

use engine_host::Severity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogDiagnostic {
    pub severity: Severity,
    /// Project-relative when the log names a project file (`./chapters/01.tex`).
    pub file: Option<String>,
    /// 1-based.
    pub line: Option<u32>,
    /// Raw TeX message, enriched with the offending token where TeX hides it.
    pub message: String,
    /// Continuation lines (`l.12 \foo`, package detail) shown under "Details".
    pub detail: Vec<String>,
    /// Overfull/Underfull boxes: hidden unless "Show layout warnings" is on.
    pub layout: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedLog {
    pub diagnostics: Vec<LogDiagnostic>,
    /// The log asks for another pass ("Rerun to get cross-references right").
    pub rerun: bool,
    /// At least one error.
    pub fatal: bool,
    /// `.sty`/`.cls` files TeX could not find (`siunitx.sty`).
    pub missing_files: Vec<String>,
    /// biblatex styles TeX could not find (`apa` in `Style 'apa' not found`).
    pub missing_styles: Vec<String>,
}

impl ParsedLog {
    pub fn errors(&self) -> usize {
        self.diagnostics.iter().filter(|d| d.severity == Severity::Error).count()
    }

    pub fn warnings(&self) -> usize {
        self.diagnostics.iter().filter(|d| d.severity == Severity::Warning).count()
    }
}

#[derive(Default)]
struct Pending {
    file: Option<String>,
    line: Option<u32>,
    message: String,
    detail: Vec<String>,
}

/// Parse a complete TeX `.log`.
pub fn parse(log: &str) -> ParsedLog {
    let mut out = ParsedLog::default();
    let mut current_file: Option<String> = None;
    let mut pending: Option<Pending> = None;
    let mut in_warning = false;
    // Diagnostics seen from `file:line: message` lines, to drop the duplicate
    // that `!` errors produce in the same file/line.
    let mut seen: Vec<(Option<String>, Option<u32>, String)> = Vec::new();

    let lines: Vec<&str> = log.lines().collect();
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim_end();

        // TeX opens a file as `(./chapters/01.tex` (possibly with a page number).
        if let Some(file) = opened_file(line) {
            current_file = Some(file);
        }

        if line.starts_with('!') {
            finish(&mut pending, &mut out, &mut seen);
            in_warning = false;
            let mut message = line.trim_start_matches('!').trim().to_string();
            let mut detail = Vec::new();
            let mut line_no = None;
            let mut token = None;
            for next in lines.iter().skip(i + 1).take(12) {
                let n = next.trim();
                if n.starts_with('!') {
                    break;
                }
                if let Some((_, ln, _)) = file_line(n) {
                    line_no.get_or_insert(ln);
                    break;
                }
                if let Some((ln, rest)) = l_line(n) {
                    line_no.get_or_insert(ln);
                    if token.is_none() {
                        token = control_sequence(rest).or_else(|| first_token(rest));
                    }
                    detail.push(n.to_string());
                    continue;
                }
                if n.is_empty() {
                    if !detail.is_empty() {
                        break;
                    }
                    continue;
                }
                if n.starts_with("LaTeX Warning:")
                    || n.starts_with("Package ")
                    || n.starts_with("Overfull")
                    || n.starts_with("Underfull")
                {
                    break;
                }
                if detail.len() < 3 {
                    detail.push(n.to_string());
                }
            }
            if let Some(tok) = token
                && message.starts_with("Undefined control sequence")
            {
                message = format!("Undefined control sequence: {tok}");
            }
            if message.starts_with("Missing \\begin{document}") {
                // Common when `\begin{document}` is misspelled; keep the message short.
                message = "Missing \\begin{document}".into();
            }
            if let Some(missing) = missing_file_in(&message) {
                push_unique(&mut out.missing_files, missing);
            }
            if let Some(style) = missing_style_in(&message) {
                push_unique(&mut out.missing_styles, style);
            }
            pending = Some(Pending { file: current_file.clone(), line: line_no, message, detail });
            continue;
        }

        // `file:line: message` (from `-file-line-error`).
        if let Some((file, line_no, message)) = file_line(line) {
            finish(&mut pending, &mut out, &mut seen);
            in_warning = false;
            let mut message = message.to_string();
            let mut detail = Vec::new();
            let head = message.trim_end();
            if head.is_empty() || head.ends_with("Error:") || head.ends_with("Warning:") {
                // `Package fontspec Error:` puts the reason on `(fontspec)` lines.
                for next in lines.iter().skip(i + 1).take(8) {
                    let n = next.trim();
                    if n.is_empty() || n.starts_with('!') || file_line(n).is_some() {
                        break;
                    }
                    let n = if let Some(rest) = n.strip_prefix('(') {
                        rest.split_once(')').map(|(_, tail)| tail.trim()).unwrap_or(rest)
                    } else {
                        n
                    };
                    if !n.is_empty() {
                        detail.push(n.to_string());
                    }
                }
                message = format!("{head} {}", detail.join(" ")).trim().to_string();
            }
            if let Some(missing) = missing_file_in(&message) {
                push_unique(&mut out.missing_files, missing);
            }
            if let Some(style) = missing_style_in(&message) {
                if out.missing_styles.contains(&style) {
                    continue;
                }
                push_unique(&mut out.missing_styles, style);
            }
            let file = Some(file);
            let key = dedup_key(&file, Some(line_no), &message);
            if seen.iter().any(|s| dedup_key(&s.0, s.1, &s.2) == key) {
                continue;
            }
            if message.starts_with("Undefined control sequence") {
                // The `!` form above already carries the token; without it, look around.
                if let Some(tok) = following_l_line(&lines, i).or_else(|| previous_control_sequence(&lines, i)) {
                    message = format!("Undefined control sequence: {tok}");
                }
            }
            seen.push((file.clone(), Some(line_no), message.clone()));
            out.diagnostics.push(LogDiagnostic {
                severity: Severity::Error,
                file,
                line: Some(line_no),
                message,
                detail,
                layout: false,
            });
            out.fatal = true;
            continue;
        }

        // Warnings (LaTeX, package, font) and box warnings.
        if let Some(rest) = line.strip_prefix("LaTeX Warning: ") {
            finish(&mut pending, &mut out, &mut seen);
            in_warning = true;
            let message = rest.trim().to_string();
            if rerun_hint(&message) {
                out.rerun = true;
                continue;
            }
            let line_no = input_line(&message);
            out.diagnostics.push(LogDiagnostic {
                severity: Severity::Warning,
                file: current_file.clone(),
                line: line_no,
                message: clean_warning(&message),
                detail: Vec::new(),
                layout: false,
            });
            continue;
        }
        if let Some((package, rest)) = package_warning(line) {
            // We always run with `-no-shell-escape`; epstopdf's notice is not a document problem.
            if package == "epstopdf" && rest.contains("Shell escape feature is not enabled") {
                continue;
            }
            finish(&mut pending, &mut out, &mut seen);
            in_warning = true;
            let message = format!("Package {package} Warning: {}", clean_warning(rest.trim()));
            if rerun_hint(rest) {
                out.rerun = true;
                continue;
            }
            out.diagnostics.push(LogDiagnostic {
                severity: Severity::Warning,
                file: current_file.clone(),
                line: input_line(rest),
                message,
                detail: Vec::new(),
                layout: false,
            });
            continue;
        }
        if line.starts_with("Overfull ") || line.starts_with("Underfull ") {
            finish(&mut pending, &mut out, &mut seen);
            in_warning = false;
            out.diagnostics.push(LogDiagnostic {
                severity: Severity::Warning,
                file: current_file.clone(),
                line: box_line(line),
                message: line.trim().to_string(),
                detail: Vec::new(),
                layout: true,
            });
            continue;
        }
        if line.starts_with("Missing character:") {
            finish(&mut pending, &mut out, &mut seen);
            in_warning = false;
            out.diagnostics.push(LogDiagnostic {
                severity: Severity::Warning,
                file: current_file.clone(),
                line: None,
                message: line.trim().to_string(),
                detail: Vec::new(),
                layout: false,
            });
            continue;
        }
        if rerun_hint(line) {
            out.rerun = true;
        }
        if in_warning && !line.trim().is_empty() {
            // Continuation of the last warning (`(hyperref) ...`).
            if let Some(last) = out.diagnostics.last_mut()
                && last.severity == Severity::Warning
                && !last.layout
                && last.detail.len() < 4
            {
                last.detail.push(line.trim().to_string());
            }
        }
    }
    finish(&mut pending, &mut out, &mut seen);
    merge_missing_letters(&mut out);
    out
}

/// Merge every "Missing character" line and pdfLaTeX "Unicode character … not
/// set up" error into one warning (Issue 12 §4), like the Typst engine does.
fn merge_missing_letters(out: &mut ParsedLog) {
    let mut count: u32 = 0;
    let mut letters: Vec<char> = Vec::new();
    let mut first: Option<(Option<String>, Option<u32>)> = None;
    let mut pdftex = false;
    let mut detail = Vec::new();
    let mut kept = Vec::with_capacity(out.diagnostics.len());
    for d in out.diagnostics.drain(..) {
        if let Some((c, is_pdftex)) = missing_letter_in(&d.message) {
            // Spaces, control characters and joiners are not letters.
            if c.is_whitespace() || c.is_control() || is_joiner(c) {
                continue;
            }
            pdftex |= is_pdftex;
            count += 1;
            if letters.len() < 11 && !letters.contains(&c) {
                letters.push(c);
            }
            if first.is_none() {
                first = Some((d.file.clone(), d.line));
            }
            if detail.len() < 4 && !detail.contains(&d.message) {
                detail.push(d.message.clone());
            }
            continue;
        }
        kept.push(d);
    }
    out.diagnostics = kept;
    if count > 0 {
        let more = letters.len() > 10;
        let list: String = letters.iter().take(10).collect();
        let list = if more { format!("{list}…") } else { list };
        let word = if count == 1 { "letter" } else { "letters" };
        let prefix = if pdftex { "Missing letters (pdfLaTeX)" } else { "Missing letters" };
        let (file, line) = first.unwrap_or((None, None));
        out.diagnostics.push(LogDiagnostic {
            severity: Severity::Warning,
            file,
            line,
            message: format!("{prefix}: {count} {word} ({list})"),
            detail,
            layout: false,
        });
    }
    // A pdfLaTeX "Unicode character not set up" error becomes this warning; it
    // is fatal only when another real error remains.
    out.fatal = out.errors() > 0;
}

/// The missing letter in a LuaTeX `Missing character: There is no 王 in font …`
/// line or a pdfLaTeX `Unicode character 王 (U+738B) not set up …` error.
/// Returns `(letter, is_pdftex)`.
fn missing_letter_in(message: &str) -> Option<(char, bool)> {
    if message.starts_with("Missing character:") {
        let rest = message.strip_prefix("Missing character: There is no ")?;
        let end = rest.find(" in font").unwrap_or(rest.len());
        let text = rest[..end].trim();
        // TikZ sets stray characters in `nullfont`, and pdfTeX writes bytes as
        // `^^e4`: neither names a letter of the document.
        if text.starts_with("^^") || rest[end..].contains("font nullfont") {
            return None;
        }
        let c = text.chars().next()?;
        return Some((c, false));
    }
    if message.contains("Unicode character")
        && (message.contains("not set up for use with LaTeX")
            || message.contains("LaTeX Error")
            || message.contains("inputenc"))
    {
        let at = message.find("Unicode character ")? + "Unicode character ".len();
        let rest = &message[at..];
        let end = rest.find(" (U+").unwrap_or(rest.len());
        let c = rest[..end].trim().chars().next()?;
        return Some((c, true));
    }
    None
}

/// The letters listed in a merged "Missing letters: 3 letters (王小明)" warning.
pub fn missing_letters(message: &str) -> Option<&str> {
    if !message.starts_with("Missing letters") {
        return None;
    }
    let (_, list) = message.strip_suffix(')')?.rsplit_once(" (")?;
    Some(list.trim_end_matches('…'))
}

fn is_joiner(c: char) -> bool {
    matches!(c, '\u{00AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}')
}

fn finish(pending: &mut Option<Pending>, out: &mut ParsedLog, seen: &mut Vec<(Option<String>, Option<u32>, String)>) {
    let Some(p) = pending.take() else { return };
    if p.message.trim().is_empty() {
        return;
    }
    let key = dedup_key(&p.file, p.line, &p.message);
    if seen.iter().any(|s| dedup_key(&s.0, s.1, &s.2) == key) {
        return;
    }
    seen.push((p.file.clone(), p.line, p.message.clone()));
    out.fatal = true;
    out.diagnostics.push(LogDiagnostic {
        severity: Severity::Error,
        file: p.file,
        line: p.line,
        message: p.message,
        detail: p.detail,
        layout: false,
    });
}

fn dedup_key(_file: &Option<String>, line: Option<u32>, message: &str) -> String {
    let m = message.trim().trim_end_matches('.').to_ascii_lowercase();
    let m: String = m.chars().take(48).collect();
    format!("{}:{m}", line.unwrap_or(0))
}

/// `(./chapters/01.tex` → `chapters/01.tex`; an absolute `.tex` path (LuaLaTeX
/// opens included files through `TEXINPUTS`, e.g. the shadow tree) is kept
/// absolute and mapped back by the host. System `.cls`/`.sty` files are ignored
/// so they never steal the location of document diagnostics.
fn opened_file(line: &str) -> Option<String> {
    let mut from = 0usize;
    while let Some(rel) = line[from..].find('(') {
        let at = from + rel;
        let mut start = at + 1;
        let quoted = line[start..].starts_with('"');
        if quoted {
            start += 1;
        }
        let tail = &line[start..];
        let end = if quoted {
            tail.find('"').unwrap_or(tail.len())
        } else {
            tail.find(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == '[').unwrap_or(tail.len())
        };
        let path = &tail[..end];
        let is_tex = path.ends_with(".tex");
        let project = path.starts_with("./") || (std::path::Path::new(path).is_absolute() && is_tex);
        if project && (is_tex || path.ends_with(".sty") || path.ends_with(".cls")) {
            return Some(clean_path(path));
        }
        from = at + 1;
        if from >= line.len() {
            break;
        }
    }
    None
}

fn clean_path(path: &str) -> String {
    path.trim_start_matches("./").replace('\\', "/")
}

/// `./main.tex:12: message` → (`main.tex`, 12, "message").
fn file_line(line: &str) -> Option<(String, u32, &str)> {
    let bytes = line.as_bytes();
    let mut from = 0;
    while let Some(rel) = line[from..].find(':') {
        let at = from + rel;
        let start = at + 1;
        let digits = line[start..].chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && line.as_bytes().get(start + digits) == Some(&b':') {
            let file = line[..at].trim();
            if file.contains('.') && !file.contains(' ') {
                let number: u32 = line[start..start + digits].parse().ok()?;
                let message = line[start + digits + 1..].trim_start();
                return Some((clean_path(file), number, message));
            }
        }
        from = at + 1;
        if from >= bytes.len() {
            break;
        }
    }
    None
}

/// `l.12 \autocitee` → (12, "\autocitee").
fn l_line(line: &str) -> Option<(u32, &str)> {
    let rest = line.strip_prefix("l.")?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let n = rest[..digits].parse().ok()?;
    Some((n, rest[digits..].trim_start()))
}

fn first_token(text: &str) -> Option<String> {
    let token: String =
        text.chars().take_while(|c| !c.is_whitespace() && *c != '{' && *c != '}' && *c != '[').collect();
    (!token.is_empty()).then_some(token)
}

/// Last `\command` in a `l.N …` line (`l.3 See \autocitee` → `\autocitee`).
fn control_sequence(text: &str) -> Option<String> {
    let at = text.rfind('\\')?;
    let rest = &text[at + 1..];
    let end = rest.find(|c: char| !(c.is_ascii_alphabetic() || c == '@')).unwrap_or(rest.len());
    (end > 0).then(|| text[at..at + 1 + end].to_string())
}

/// `! Undefined control sequence.` is often followed only by `l.12 \foo`.
/// `! Undefined control sequence.` is often followed only by `l.12 \foo`.
fn following_l_line(lines: &[&str], at: usize) -> Option<String> {
    for line in lines.iter().skip(at + 1).take(8) {
        let n = line.trim();
        if n.starts_with('!') || file_line(n).is_some() {
            break;
        }
        if let Some((_, rest)) = l_line(n) {
            return control_sequence(rest).or_else(|| first_token(rest));
        }
    }
    None
}

fn previous_control_sequence(lines: &[&str], at: usize) -> Option<String> {
    for line in lines.iter().take(at).rev().take(6) {
        if let Some((_, rest)) = l_line(line.trim())
            && let Some(tok) = first_token(rest)
        {
            return Some(tok);
        }
    }
    None
}

fn missing_file_in(message: &str) -> Option<String> {
    // `File `siunitx.sty' not found.` and `I can't find file `foo'.`
    let (start, end) = if let Some(at) = message.find("File `") {
        (at + 6, at + 6 + message[at + 6..].find('\'')?)
    } else {
        let at = message.find("I can't find file `")?;
        (at + 19, at + 19 + message[at + 19..].find('\'')?)
    };
    let file = message[start..end].trim();
    (file.ends_with(".sty") || file.ends_with(".cls")).then(|| file.to_string())
}

/// `Package biblatex Error: Style 'apa' not found.` → `apa`.
fn missing_style_in(message: &str) -> Option<String> {
    let rest = message.split("Package biblatex Error: Style '").nth(1)?;
    let end = rest.find('\'')?;
    let style = &rest[..end];
    rest[end..].contains("not found").then(|| style.trim().to_string())
}

fn package_warning(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("Package ")?;
    let at = rest.find(" Warning: ")?;
    Some((&rest[..at], &rest[at + 10..]))
}

fn rerun_hint(text: &str) -> bool {
    let l = text.to_ascii_lowercase();
    l.contains("rerun to get cross-references right")
        || l.contains("please rerun latex")
        || l.contains("please rerun")
        || l.contains("please (re)run biber")
        || l.contains("please (re)run bibtex")
        || l.contains("rerun latex")
        || l.contains("label(s) may have changed")
        || l.contains("there were undefined references")
        || l.contains("there were undefined citations")
}

fn input_line(message: &str) -> Option<u32> {
    let at = message.find("on input line ")? + "on input line ".len();
    let digits = message[at..].chars().take_while(char::is_ascii_digit).count();
    message[at..at + digits].parse().ok()
}

fn box_line(line: &str) -> Option<u32> {
    let at = line.find("at lines ").map(|a| a + 9).or_else(|| line.find("at line ").map(|a| a + 8))?;
    let digits = line[at..].chars().take_while(char::is_ascii_digit).count();
    line[at..at + digits].parse().ok()
}

/// Remove the location tail TeX appends, which the diagnostic already carries.
fn clean_warning(message: &str) -> String {
    let cutoff = message.find(" on input line ").or_else(|| message.find(" on page "));
    match cutoff {
        Some(at) => format!("{}.", message[..at].trim_end_matches('.')),
        None => message.trim_end_matches(' ').to_string(),
    }
}

fn push_unique(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// Commands used for "Did you mean" on `Undefined control sequence`.
///
/// `latex-tools` owns the canonical list; this one is the small set the error
/// card needs while only `latex-host` is available.
pub const COMMON_COMMANDS: &[&str] = &[
    "documentclass",
    "usepackage",
    "RequirePackage",
    "begin",
    "end",
    "title",
    "author",
    "date",
    "maketitle",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "part",
    "label",
    "ref",
    "eqref",
    "autoref",
    "cref",
    "Cref",
    "pageref",
    "cite",
    "citep",
    "citet",
    "citeauthor",
    "citeyear",
    "autocite",
    "parencite",
    "textcite",
    "footcite",
    "nocite",
    "bibliography",
    "addbibresource",
    "printbibliography",
    "include",
    "input",
    "includegraphics",
    "caption",
    "footnote",
    "emph",
    "textbf",
    "textit",
    "texttt",
    "underline",
    "enquote",
    "item",
    "itemize",
    "enumerate",
    "description",
    "figure",
    "table",
    "tabular",
    "centering",
    "hline",
    "toprule",
    "midrule",
    "bottomrule",
    "multicolumn",
    "newline",
    "linebreak",
    "par",
    "noindent",
    "indent",
    "vspace",
    "hspace",
    "newpage",
    "clearpage",
    "tableofcontents",
    "listoffigures",
    "listoftables",
    "appendix",
    "pagestyle",
    "thispagestyle",
    "setcounter",
    "addtocounter",
    "newcommand",
    "renewcommand",
    "providecommand",
    "def",
    "let",
    "newenvironment",
    "twset",
    "selectfont",
    "fontsize",
    "linespread",
    "setlength",
    "addtolength",
    "geometry",
    "hypersetup",
    "url",
    "href",
    "textcolor",
    "color",
    "textwidth",
    "columnwidth",
    "linewidth",
    "today",
    "LaTeX",
    "TeX",
    "ldots",
    "dots",
    "textellipsis",
    "quad",
    "qquad",
    "frac",
    "dfrac",
    "sqrt",
    "sum",
    "prod",
    "int",
    "mathrm",
    "mathbf",
    "mathit",
    "mathcal",
    "operatorname",
    "si",
    "SI",
    "num",
    "qty",
    "ang",
    "gls",
    "Gls",
    "printglossary",
    "makeglossaries",
    "index",
    "printindex",
    "makeindex",
    "zref",
    "zsavepos",
    "zref@labelbyprops",
];

/// Nearest command (without backslash) by anything close; `None` when nothing is close.
pub fn nearest_command(command: &str) -> Option<&'static str> {
    let word = command.trim_start_matches('\\').to_ascii_lowercase();
    if word.is_empty() {
        return None;
    }
    let limit = (word.chars().count() / 3).max(2);
    let mut best: Option<(usize, &'static str)> = None;
    for c in COMMON_COMMANDS {
        if c.eq_ignore_ascii_case(&word) {
            continue;
        }
        let d = damerau(&word, &c.to_ascii_lowercase());
        if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

fn damerau(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undefined_control_sequence_carries_the_token() {
        let log = "This is pdfTeX\n(./main.tex\n! Undefined control sequence.\nl.5 \\autocitee\n               {corrigan2024segmentlevel}\n";
        let p = parse(log);
        assert!(p.fatal);
        let d = &p.diagnostics[0];
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.file.as_deref(), Some("main.tex"));
        assert_eq!(d.line, Some(5));
        assert_eq!(d.message, "Undefined control sequence: \\autocitee");
        assert_eq!(nearest_command("autocitee"), Some("autocite"));
    }

    #[test]
    fn missing_package_is_reported_and_kept_out_of_duplicates() {
        let log = "! LaTeX Error: File `siunitx.sty' not found.\n\nType X to quit\nl.3 \\usepackage{siunitx}\n./main.tex:3: LaTeX Error: File `siunitx.sty' not found.\n";
        let p = parse(log);
        assert_eq!(p.missing_files, ["siunitx.sty"]);
        assert_eq!(p.errors(), 1, "the ! and file:line forms are one error");
        assert_eq!(p.diagnostics[0].line, Some(3));
    }

    #[test]
    fn warnings_rerun_and_box_warnings() {
        let log = "LaTeX Warning: Citation 'x' on page 2 undefined on input line 9.\nLaTeX Warning: There were undefined references.\nOverfull \\hbox (12.0pt too wide) in paragraph at lines 4--5\n";
        let p = parse(log);
        assert!(p.rerun);
        let citation = p.diagnostics.iter().find(|d| d.message.contains("Citation 'x'")).unwrap();
        assert_eq!(citation.severity, Severity::Warning);
        assert_eq!(citation.line, Some(9));
        let overfull = p.diagnostics.iter().find(|d| d.layout).unwrap();
        assert_eq!(overfull.line, Some(4));
    }

    #[test]
    fn package_warning_and_clean_warning() {
        let log = "Package hyperref Warning: Token not allowed in a PDF string on input line 21.\nPackage biblatex Warning: Please (re)run Biber on the file:\n";
        let p = parse(log);
        assert!(p.rerun);
        let d = p.diagnostics.iter().find(|d| d.message.starts_with("Package hyperref")).unwrap();
        assert_eq!(d.line, Some(21));
        assert!(!d.message.contains("on input line"));
    }

    #[test]
    fn epstopdf_shell_escape_notice_is_not_a_warning() {
        let p = parse("Package epstopdf Warning: Shell escape feature is not enabled.\n");
        assert!(p.diagnostics.is_empty(), "{:?}", p.diagnostics);
    }

    #[test]
    fn missing_characters_merge_into_one_warning() {
        let log = "Missing character: There is no 王 (U+738B) in font Libertinus Serif!\n\
                   Missing character: There is no 王 in font Libertinus Serif!\n\
                   Missing character: There is no 小 in font Libertinus Serif!\n\
                   Missing character: There is no 　 in font Libertinus Serif!\n";
        let p = parse(log);
        assert!(!p.fatal);
        let missing: Vec<_> = p.diagnostics.iter().filter(|d| d.message.starts_with("Missing letters")).collect();
        assert_eq!(missing.len(), 1, "{:?}", p.diagnostics);
        let d = missing[0];
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.message, "Missing letters: 3 letters (王小)");
        assert_eq!(d.detail.len(), 3, "the distinct raw lines stay in Details");
    }

    #[test]
    fn absolute_opened_files_are_tracked_for_missing_characters() {
        // A full path as the system writes it: `/tmp` is not one on Windows.
        let chapter = format!("{}/proj/.thesis/build/src/chapters/one.tex", if cfg!(windows) { "C:" } else { "/tmp" });
        let log = format!(
            "This is LuaHBTeX\n({chapter})\nMissing character: There is no 王 (U+738B) in font [lmroman10-regular]!\n"
        );
        let p = parse(&log);
        let w = p.diagnostics.iter().find(|d| d.message.starts_with("Missing letters")).expect("warning");
        assert_eq!(w.file.as_deref(), Some(chapter.as_str()));
        // System class files are absolute too and must not steal the location.
        let log = "(./main.tex\n\
                   (/usr/share/texlive/article.cls\n\
                   Missing character: There is no 王 (U+738B) in font [lmroman10-regular]!\n";
        let p = parse(log);
        let w = p.diagnostics.iter().find(|d| d.message.starts_with("Missing letters")).expect("warning");
        assert_eq!(w.file.as_deref(), Some("main.tex"));
    }

    #[test]
    fn nullfont_and_byte_notation_are_not_missing_letters() {
        let p = parse(
            "Missing character: There is no ; in font nullfont!\nMissing character: There is no ^^e4 in font cmr10!\n",
        );
        assert!(p.diagnostics.iter().all(|d| !d.message.starts_with("Missing letters")), "{:?}", p.diagnostics);
        assert_eq!(p.diagnostics.len(), 2);
    }

    #[test]
    fn pdflatex_unicode_character_error_becomes_a_missing_letters_warning() {
        let log =
            "./main.tex:12: Package inputenc Error: Unicode character 王 (U+738B) not set up for use with LaTeX.\n";
        let p = parse(log);
        assert!(!p.fatal, "the inputenc error is a warning, not a dead build");
        assert_eq!(p.errors(), 0);
        let d = &p.diagnostics[0];
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.message, "Missing letters (pdfLaTeX): 1 letter (王)");
        assert_eq!(d.file.as_deref(), Some("main.tex"));
        assert_eq!(d.line, Some(12));

        // Newer pdfLaTeX splits the sentence over two lines (file:line form):
        let split = "/tmp/x/main.tex:12: LaTeX Error: Unicode character 王 (U+738B)\n               not set up for use with LaTeX.\n/demo/main.tex:12: LaTeX Error: Unicode character 小 (U+5C0F)\n               not set up for use with LaTeX.\n";
        let p = parse(split);
        assert!(!p.fatal, "split form is still only a warning");
        assert_eq!(p.errors(), 0);
        assert_eq!(p.diagnostics.len(), 1);
        assert_eq!(p.diagnostics[0].message, "Missing letters (pdfLaTeX): 2 letters (王小)");
        assert_eq!(p.diagnostics[0].line, Some(12));
    }

    #[test]
    fn missing_biblatex_style_is_parsed_once() {
        let log = "(./main.tex:1: Package biblatex Error: Style 'apa' not found.\n(./main.tex:2: Package biblatex Error: Style 'apa' not found.\n";
        let p = parse(log);
        assert_eq!(p.missing_styles, ["apa"]);
    }

    #[test]
    fn file_line_errors_are_parsed() {
        let log = "./chapters/02.tex:14: Missing $ inserted.\n";
        let p = parse(log);
        assert!(p.fatal);
        assert_eq!(p.diagnostics[0].file.as_deref(), Some("chapters/02.tex"));
        assert_eq!(p.diagnostics[0].line, Some(14));
        assert_eq!(p.diagnostics[0].message, "Missing $ inserted.");
    }
}
