//! Sample text of the New Project pages (Issue 11 §8): the same chapters for
//! Typst and LaTeX, long enough to show headings, citations, a table and a
//! figure in the chosen template, font and size.

use std::path::Path;

use templates::Scaffold;
use tw_core::project::{EngineKind, Language};

/// `*bold*` and `_italic_` in the texts; `{cite}` is one page citation.
enum Block {
    Heading(&'static str),
    Text(&'static str),
    Table {
        caption: &'static str,
        rows: [[&'static str; 3]; 4],
    },
    /// Five outlined bars (no picture file needed).
    Chart {
        caption: &'static str,
    },
}
use Block::{Chart, Heading, Table, Text};

const FIRST_EN: &[Block] = &[
    Text(
        "An office letter is never only a message. It is also a record of who was allowed to speak, in which order the facts were to be given, and what a clerk could promise without asking. Letters follow a *fixed* pattern across many offices {cite}, and that pattern outlives the people who use it.",
    ),
    Text(
        "This sample shows how your own text will look: the body font and its size, the space between lines, _emphasis_ and *strong words*, and the way a source is named in a sentence.",
    ),
    Heading("Question"),
    Text(
        "Which parts of a letter stay the same when the office changes, and which parts depend on the writer? The question sounds small. It decides whether a collection of letters can be read as one source or only as many single voices.",
    ),
    Heading("Structure"),
    Text(
        "The next chapter describes the letters and how they were counted. The chapters after it report the results and discuss what they mean for the reading of office archives.",
    ),
];
const SECOND_EN: &[Block] = &[
    Text(
        "The collection holds letters from three offices. Each letter was read twice, and every opening, request and closing was marked by hand. Disagreements were settled by a third reader {cite}.",
    ),
    Table {
        caption: "Letters by office",
        rows: [
            ["Office", "Letters", "Years"],
            ["Harbour", "412", "1891–1904"],
            ["Railway", "286", "1888–1910"],
            ["Post", "175", "1895–1902"],
        ],
    },
    Heading("Counting"),
    Text(
        "Openings vary least: nine of ten letters begin with one of four phrases. Requests vary most, because here the writer had to name a person, a sum or a date.",
    ),
    Chart { caption: "Share of fixed phrases in each part of a letter" },
    Text(
        "The closing formula returns to the pattern of the opening. It is shorter in later years, but its order does not change.",
    ),
];
const OTHER_EN: &[Block] = &[
    Text(
        "This chapter is sample text. In your project it is empty and waits for your own words; headings, numbers and the table of contents follow from what you write.",
    ),
    Text(
        "A second paragraph shows the space between two paragraphs, or the indent of the first line, as this template sets it.",
    ),
];

const FIRST_DE: &[Block] = &[
    Text(
        "Ein Bürobrief ist nie nur eine Nachricht. Er hält auch fest, wer sprechen durfte, in welcher Reihenfolge die Tatsachen zu nennen waren und was ein Angestellter ohne Rückfrage versprechen konnte. Briefe folgen einem *festen* Muster in vielen Büros {cite}, und dieses Muster überlebt die Menschen, die es benutzen.",
    ),
    Text(
        "Dieser Beispieltext zeigt, wie Ihr eigener Text aussehen wird: die Schrift und ihre Größe, der Abstand der Zeilen, _Betonung_ und *starke Wörter* und die Art, wie eine Quelle im Satz genannt wird.",
    ),
    Heading("Fragestellung"),
    Text(
        "Welche Teile eines Briefes bleiben gleich, wenn das Büro wechselt, und welche hängen von der schreibenden Person ab? Die Frage klingt klein. Sie entscheidet, ob sich eine Briefsammlung als eine Quelle lesen lässt oder nur als viele einzelne Stimmen.",
    ),
    Heading("Aufbau"),
    Text(
        "Das nächste Kapitel beschreibt die Briefe und wie sie gezählt wurden. Die Kapitel danach berichten die Ergebnisse und zeigen, was sie für das Lesen von Büroarchiven bedeuten.",
    ),
];
const SECOND_DE: &[Block] = &[
    Text(
        "Die Sammlung enthält Briefe aus drei Büros. Jeder Brief wurde zweimal gelesen, und jede Eröffnung, jede Bitte und jeder Schluss wurde von Hand markiert. Bei Abweichungen entschied eine dritte Person {cite}.",
    ),
    Table {
        caption: "Briefe nach Büro",
        rows: [
            ["Büro", "Briefe", "Jahre"],
            ["Hafen", "412", "1891–1904"],
            ["Eisenbahn", "286", "1888–1910"],
            ["Post", "175", "1895–1902"],
        ],
    },
    Heading("Zählung"),
    Text(
        "Eröffnungen schwanken am wenigsten: Neun von zehn Briefen beginnen mit einer von vier Wendungen. Bitten schwanken am meisten, denn hier waren eine Person, eine Summe oder ein Datum zu nennen.",
    ),
    Chart { caption: "Anteil fester Wendungen in jedem Teil eines Briefes" },
    Text(
        "Die Schlussformel kehrt zum Muster der Eröffnung zurück. Sie wird mit den Jahren kürzer, ihre Reihenfolge bleibt.",
    ),
];
const OTHER_DE: &[Block] = &[
    Text(
        "Dieses Kapitel ist Beispieltext. In Ihrem Projekt ist es leer und wartet auf Ihre Worte; Überschriften, Nummern und das Inhaltsverzeichnis entstehen aus dem, was Sie schreiben.",
    ),
    Text(
        "Ein zweiter Absatz zeigt den Abstand zwischen zwei Absätzen oder den Einzug der ersten Zeile, wie diese Vorlage ihn setzt.",
    ),
];

const ABSTRACT_EN: &str = "This is sample text. It shows how the abstract looks in your project: one short paragraph that names the question, the material, the method and the result, so that a reader can decide whether to read on.";
const ABSTRACT_DE: &str = "Dies ist ein Beispieltext. Er zeigt, wie die Zusammenfassung in Ihrem Projekt aussieht: ein kurzer Absatz, der Frage, Material, Methode und Ergebnis nennt, damit Lesende entscheiden können, ob sie weiterlesen.";

const BARS: [u32; 5] = [88, 46, 30, 52, 80];

fn chapter(index: usize, german: bool) -> &'static [Block] {
    match (index, german) {
        (0, false) => FIRST_EN,
        (1, false) => SECOND_EN,
        (_, false) => OTHER_EN,
        (0, true) => FIRST_DE,
        (1, true) => SECOND_DE,
        (_, true) => OTHER_DE,
    }
}

/// Replace the chapters and abstracts of a fresh scaffold with the sample text.
pub fn apply(scaffold: &mut Scaffold, engine: EngineKind, language: Language, style: &str) {
    let german = language == Language::De;
    let cite = match engine {
        EngineKind::Typst => typst_cite(style, german),
        EngineKind::Latex => latex_cite(scaffold),
    };
    for (i, (file, title)) in scaffold.chapters.iter().enumerate() {
        let Some(entry) = scaffold.files.iter_mut().find(|f| f.path == Path::new(file)) else { continue };
        let blocks = chapter(i, german);
        entry.contents = match engine {
            // A blank page starts without a heading, and so does its sample.
            EngineKind::Typst => {
                let heading = entry.contents.starts_with(b"=").then_some(title.as_str());
                typst(heading, blocks, &cite)
            }
            EngineKind::Latex => latex(&String::from_utf8_lossy(&entry.contents), blocks, &cite),
        }
        .into_bytes();
    }
    if engine == EngineKind::Latex {
        let text = if german { ABSTRACT_DE } else { ABSTRACT_EN };
        for entry in &mut scaffold.files {
            if entry.path == Path::new("abstract.tex") {
                entry.contents = format!("{text}\n").into_bytes();
            } else if entry.path == Path::new(&scaffold.main) {
                // The papers carry a one-line abstract in the main file.
                let main = String::from_utf8_lossy(&entry.contents);
                if let Some((before, rest)) = main.split_once("\\begin{abstract}")
                    && let Some((_, after)) = rest.split_once("\\end{abstract}")
                {
                    entry.contents =
                        format!("{before}\\begin{{abstract}}\n{text}\n\\end{{abstract}}{after}").into_bytes();
                }
            }
        }
        return;
    }
    for entry in &mut scaffold.files {
        let Some(name) = entry.path.to_str() else { continue };
        let german = match name {
            "abstract.typ" => german,
            _ => match name.strip_prefix("abstract-").and_then(|s| s.strip_suffix(".typ")) {
                Some(code) => code == "de",
                None => continue,
            },
        };
        let (title, text) = if german { ("Zusammenfassung", ABSTRACT_DE) } else { ("Abstract", ABSTRACT_EN) };
        entry.contents = format!("== {title}\n\n{text}\n").into_bytes();
    }
}

fn typst_cite(style: &str, german: bool) -> String {
    let page = match tw_core::citation::page_wording(style) {
        tw_core::citation::PageWording::Bare => "4",
        tw_core::citation::PageWording::Labelled if german => "S. 4",
        tw_core::citation::PageWording::Labelled => "p. 4",
    };
    format!("@harrow2015thesis[{page}]")
}

/// The template's own citation command with the first source of its list (none = no citation).
fn latex_cite(scaffold: &Scaffold) -> String {
    let text = |name: &str| {
        scaffold
            .files
            .iter()
            .find(|f| f.path == Path::new(name))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
    };
    let key = text("refs.bib").and_then(|bib| {
        let at = bib.lines().find(|l| l.starts_with('@') && l.contains('{'))?;
        Some(at.split_once('{')?.1.trim().trim_end_matches(',').to_string())
    });
    let Some(key) = key else { return String::new() };
    let main = text(&scaffold.main).unwrap_or_default();
    if main.contains("{plainnat}") {
        format!("\\citep[p.~4]{{{key}}}")
    } else if main.contains("\\bibliographystyle") {
        format!("\\cite[p.~4]{{{key}}}")
    } else {
        format!("\\autocite[4]{{{key}}}")
    }
}

fn typst(title: Option<&str>, blocks: &[Block], cite: &str) -> String {
    let mut out = title.map(|t| format!("= {t}\n")).unwrap_or_default();
    for block in blocks {
        out.push('\n');
        match block {
            Heading(text) => out.push_str(&format!("== {text}\n")),
            Text(text) => out.push_str(&format!("{}\n", text.replace("{cite}", cite))),
            Table { caption, rows } => {
                let cells: Vec<String> = rows
                    .iter()
                    .enumerate()
                    .flat_map(|(i, row)| {
                        row.iter().map(move |c| if i == 0 { format!("[*{c}*]") } else { format!("[{c}]") })
                    })
                    .collect();
                out.push_str(&format!("#figure(table(columns: 3, {}), caption: [{caption}])\n", cells.join(", ")));
            }
            Chart { caption } => {
                let bars = BARS.map(|h| format!("rect(width: 24pt, height: {h}pt, stroke: 0.6pt)")).join(", ");
                out.push_str(&format!(
                    "#figure(grid(columns: 5, column-gutter: 10pt, align: bottom, {bars}), kind: image, caption: [{caption}])\n"
                ));
            }
        }
    }
    out
}

/// `heading` is the scaffold's chapter file: its heading command and label stay.
fn latex(heading: &str, blocks: &[Block], cite: &str) -> String {
    let section = if heading.contains("\\chapter{") { "section" } else { "subsection" };
    let mut out = heading.trim_end().to_string();
    out.push('\n');
    for block in blocks {
        out.push('\n');
        match block {
            Heading(text) => out.push_str(&format!("\\{section}{{{text}}}\n")),
            Text(text) => {
                let cite = if cite.is_empty() { String::new() } else { format!("~{cite}") };
                let text = mark(&mark(text, '*', "textbf"), '_', "emph");
                out.push_str(&format!("{}\n", text.replace(" {cite}", &cite)));
            }
            Table { caption, rows } => {
                let line = |row: &[&str; 3]| format!("{} \\\\", row.map(|c| c.replace('–', "--")).join(" & "));
                let body = rows[1..].iter().map(line).collect::<Vec<_>>().join("\n");
                out.push_str(&format!(
                    "\\begin{{table}}[h]\n\\centering\n\\caption{{{caption}}}\n\\begin{{tabular}}{{lrr}}\n\\hline\n{}\n\\hline\n{body}\n\\hline\n\\end{{tabular}}\n\\end{{table}}\n",
                    line(&rows[0])
                ));
            }
            Chart { caption } => {
                let bars = BARS.map(|h| format!("\\framebox[24pt]{{\\rule{{0pt}}{{{h}pt}}}}")).join("\\hspace{8pt}");
                out.push_str(&format!(
                    "\\begin{{figure}}[h]\n\\centering\n{bars}\n\\caption{{{caption}}}\n\\end{{figure}}\n"
                ));
            }
        }
    }
    out
}

/// `*word*` → `\textbf{word}`.
fn mark(text: &str, sign: char, command: &str) -> String {
    text.split(sign)
        .enumerate()
        .map(|(i, s)| if i % 2 == 1 { format!("\\{command}{{{s}}}") } else { s.to_string() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_engines_write_the_same_words() {
        let t = typst(Some("Introduction"), FIRST_EN, "@k[p. 4]");
        assert!(
            t.starts_with("= Introduction\n")
                && t.contains("== Question")
                && t.contains("*fixed* pattern across many offices @k[p. 4],")
        );
        assert!(typst(None, FIRST_EN, "@k").trim_start().starts_with("An office letter"));
        let l = latex("\\chapter{Introduction}\n\\label{chap:introduction}\n\n", FIRST_EN, "\\autocite[4]{k}");
        assert!(l.contains("\\label{chap:introduction}\n") && l.contains("\\section{Question}"));
        assert!(
            l.contains("\\textbf{fixed} pattern across many offices~\\autocite[4]{k},")
                && l.contains("\\emph{emphasis}")
        );
        let s = latex("\\section{Introduction}\n", SECOND_EN, "");
        assert!(s.contains("\\subsection{Counting}") && s.contains("a third reader.") && s.contains("1891--1904"));
    }
}
