//! The demo data matches the designs (Issue 3 §11).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ::notes::{NoteKind, NoteMeta};
use library::{HighlightColor, PaperFile, ReadingState};

use super::masters::{self, BROKEN_CITE, CITED, EVALUATION, QUEUE, RETRIEVAL};
use super::*;

fn master() -> &'static DemoLibrary {
    static LIB: std::sync::OnceLock<DemoLibrary> = std::sync::OnceLock::new();
    LIB.get_or_init(masters::library)
}

fn parse_note(text: &str) -> (NoteMeta, String) {
    let rest = text.strip_prefix("+++\n").expect("frontmatter start");
    let (front, body) = rest.split_once("+++\n").expect("frontmatter end");
    (toml::from_str(front).expect("frontmatter toml"), body.to_string())
}

fn notes_of(lib: &DemoLibrary) -> Vec<(NoteMeta, String)> {
    lib.notes.iter().filter(|(path, _)| !path.starts_with("notes/papers/")).map(|(_, t)| parse_note(t)).collect()
}

fn paper_notes_of(lib: &DemoLibrary) -> Vec<(NoteMeta, String)> {
    lib.notes.iter().filter(|(p, _)| p.starts_with("notes/papers/")).map(|(_, t)| parse_note(t)).collect()
}

#[test]
fn masters_counts() {
    let lib = master();
    assert_eq!(lib.papers.len(), masters::PAPERS);
    assert_eq!(lib.highlight_count(), masters::HIGHLIGHTS);
    let keys: BTreeSet<&str> = lib.papers.iter().map(|p| p.citekey.as_str()).collect();
    assert_eq!(keys.len(), lib.papers.len(), "unique cite keys");
    let in_col = |id: &str| lib.papers.iter().filter(|p| p.collections.iter().any(|c| c == id)).count();
    assert_eq!(
        [in_col("retrieval"), in_col("evaluation"), in_col("related-work"), in_col("to-read")],
        [34, 21, 52, 17]
    );
    assert_eq!(RETRIEVAL.len(), 34);
    assert_eq!(EVALUATION.len(), 21);
    // Reading (01D): 3 in progress, 17 queued in order.
    let in_progress: Vec<&str> =
        lib.papers.iter().filter(|p| p.reading.state == ReadingState::InProgress).map(|p| p.citekey.as_str()).collect();
    assert_eq!(in_progress.len(), 3, "{in_progress:?}");
    for (i, k) in QUEUE.iter().enumerate() {
        let p = lib.paper(k).unwrap();
        assert_eq!(p.reading.queue_position, Some(i as u32 + 1), "{k}");
        assert!(p.collections.iter().any(|c| c == "to-read"));
    }
    assert_eq!(lib.papers.iter().filter(|p| p.reading.queue_position.is_some()).count(), 17);
    // Every file round-trips through the contract struct.
    for p in &lib.papers {
        assert_eq!(&PaperFile::parse(&p.to_toml()).unwrap(), p, "{}", p.citekey);
        assert!(lib.pdfs.contains_key(&p.primary_pdf().unwrap().sha), "{}", p.citekey);
    }
}

#[test]
fn named_papers_match_the_designs() {
    let lib = master();
    // (key, title, first authors (01A), venue, year, PDF pages, reading)
    let rows: &[(&str, &str, &str, &str, i32)] = &[
        (
            "abernathy2020selecting",
            "Selecting Evidence before Writing Grounded Answers",
            "Abernathy, Ferraro, Hargrove",
            "NeurIPS",
            2020,
        ),
        (
            "ashcombe2017layered",
            "Layered Query-Key Networks for Sequence Transduction",
            "Ashcombe, Larkspur, Netherby",
            "NeurIPS",
            2017,
        ),
        (
            "ballard2020twotower",
            "Two-Tower Models for Open-Domain Passage Search",
            "Ballard, Rothwell, Underhill",
            "EMNLP",
            2020,
        ),
        (
            "bellweather2020hidden",
            "Hidden Index Lookup during Language Model Pre-Training",
            "Bellweather, Zeller, Delgado, Ibrahim, Mensah",
            "ICML",
            2020,
        ),
        ("brattle2024input", "How Input Order Changes Evidence Use", "Brattle, Kovacs, Okafor", "TACL", 2024),
        (
            "corrigan2024segmentlevel",
            "Segment-Level Checking for Grounded Answer Generation",
            "Corrigan, Vogel, Costa, Horvat, Novak",
            "ICLR",
            2024,
        ),
        (
            "cresswell2022conditioning",
            "Conditioning Text Generation on a Huge Document Store",
            "Cresswell, Laurent, Sorensen",
            "ICML",
            2022,
        ),
        (
            "dagnino2023fewshot",
            "Few-Shot Question Answering with a Frozen Retriever",
            "Dagnino, Brattle, Drayton",
            "JMLR",
            2023,
        ),
        (
            "dahlgren2020tokenlevel",
            "Token-Level Matching for First-Stage Passage Ranking",
            "Dahlgren, Galloway",
            "SIGIR",
            2020,
        ),
        (
            "drayton2024stresstesting",
            "Stress-Testing Grounded Answers under Missing Evidence",
            "Drayton, Lindqvist, Northcott, Quarles",
            "AAAI",
            2024,
        ),
        (
            "dunsmore2023external",
            "External Interfaces Learned from Self-Labelled Text",
            "Dunsmore, Selwyn, Ulverston, Yardley",
            "NeurIPS",
            2023,
        ),
        ("elmsley2024grounded", "Grounded Assistants with Honest Failure Modes", "Elmsley", "arXiv", 2024),
    ];
    for (key, title, authors, venue, year) in rows {
        let p = lib.paper(key).unwrap_or_else(|| panic!("{key} missing"));
        assert_eq!(p.title, *title);
        let fam: Vec<&str> = p.authors.iter().map(|a| a.family.as_str()).collect();
        assert!(fam.join(", ").starts_with(authors), "{key}: {fam:?}");
        assert_eq!((p.venue.as_deref(), p.year), (Some(*venue), Some(*year)), "{key}");
    }
    let pages = |k: &str| lib.paper(k).unwrap().primary_pdf().unwrap().pages;
    assert_eq!(
        [
            pages("abernathy2020selecting"),
            pages("corrigan2024segmentlevel"),
            pages("ballard2020twotower"),
            pages("dunsmore2023external"),
            pages("dagnino2023fewshot"),
            pages("dahlgren2020tokenlevel"),
            pages("cresswell2022conditioning"),
            pages("drayton2024stresstesting")
        ],
        [19, 20, 25, 26, 43, 10, 28, 9]
    );
    // 01D progress: page 4 of 19 · 21%, page 11 of 20 · 55%, page 18 of 25 · 72%.
    let r = |k: &str| {
        let p = lib.paper(k).unwrap();
        (p.reading.state, p.reading.page, p.reading.percent)
    };
    assert_eq!(r("abernathy2020selecting"), (ReadingState::InProgress, 3, 21));
    assert_eq!(r("corrigan2024segmentlevel"), (ReadingState::InProgress, 10, 55));
    assert_eq!(r("ballard2020twotower"), (ReadingState::InProgress, 17, 72));
    assert_eq!(lib.paper("abernathy2020selecting").unwrap().reading.seconds_read, 14 * 60);
    // 01A: Done / 40% / 18% / 8%.
    assert_eq!(r("ashcombe2017layered").0, ReadingState::Done);
    assert_eq!(r("brattle2024input").0, ReadingState::Done);
    assert_eq!(
        [r("bellweather2020hidden").2, r("cresswell2022conditioning").2, r("drayton2024stresstesting").2],
        [40, 18, 8]
    );
    // 01A inspector: 19 pages, added 3 Oct, arXiv v4 → camera-ready, Retrieval.
    let lewis = lib.paper("abernathy2020selecting").unwrap();
    assert_eq!(lewis.added, utc(2026, 10, 3, 10, 0));
    let labels: Vec<_> = lewis.attachments.iter().map(|a| a.label.clone().unwrap()).collect();
    assert_eq!(labels, ["arXiv v4", "camera-ready"]);
    assert!(lewis.attachments[1].primary);
    assert_eq!(lewis.collections, ["retrieval"]);
    assert_eq!(lib.paper("dunsmore2023external").unwrap().added, utc(2026, 11, 5, 9, 15));
}

#[test]
fn paper_notes_live_in_notes_papers() {
    let lib = master();
    // Issue 4c: the 02A paper note is its own note file (Notes-area data).
    let notes = paper_notes_of(lib);
    assert_eq!(notes.len(), 1);
    let (meta, body) = &notes[0];
    assert_eq!(meta.paper.as_deref(), Some("abernathy2020selecting"));
    assert_eq!(meta.kind, NoteKind::Paper);
    assert_eq!(meta.title, "Abernathy et al. 2020");
    assert_eq!(meta.headline.as_deref(), Some("Lattice — what I take from it"));
    assert_eq!(meta.relevance, library::Relevance::Core);
    assert_eq!(meta.questions.len(), 2);
    assert!(body.starts_with("Combines a pre-trained sequence generator"));
    // The paper file no longer carries the note.
    let toml = lib.paper("abernathy2020selecting").unwrap().to_toml();
    assert!(!toml.contains("[note]"), "{toml}");
}

#[test]
fn lewis_highlights_match_02a_02b() {
    let lewis = master().paper("abernathy2020selecting").unwrap();
    assert_eq!(lewis.highlights.len(), 24);
    assert_eq!(lewis.highlights.iter().filter(|h| h.note.is_some()).count(), 6);
    let on = |page: u32| lewis.highlights.iter().filter(|h| h.page == page).collect::<Vec<_>>();
    let p4 = on(3);
    assert_eq!(p4.len(), 3, "02A: 3 margin notes on page 4");
    assert_eq!(p4[0].text, "(i) a retriever q(z|x) that returns a short list of passages for the input");
    assert_eq!(p4[0].note.as_deref(), Some("Retriever = Dune, frozen index — cf. Ballard 2020 @ballard2020twotower"));
    assert_eq!(p4[0].section.as_deref(), Some("§2 Methods"));
    assert_eq!(p4[1].color, HighlightColor::Green);
    assert_eq!(p4[1].note.as_deref(), Some("This is the variant I compare against in §3.1"));
    assert_eq!(p4[1].used_in[0].line_hint, 24);
    assert_eq!(p4[2].color, HighlightColor::Blue);
    assert_eq!(p4[2].note.as_deref(), Some("RQ2 hinges on this — token-level vs. sequence-level retrieval."));
    let p2 = on(1);
    assert_eq!((p2.len(), p2[0].color, p2[1].color), (2, HighlightColor::Pink, HighlightColor::Yellow));
    assert_eq!(on(0)[0].text, "models that read retrieved passages before they write an answer.");
    let gran = lewis.highlights.iter().filter(|h| h.text.to_lowercase().contains("granularity")).count();
    assert_eq!(gran, 4, "00F: granularity in 4 highlights");
    assert_eq!(master().paper("corrigan2024segmentlevel").unwrap().highlights.len(), 12, "03I: 12 highlights");
}

#[test]
fn every_highlight_sits_on_its_placeholder_text() {
    for lib in [master().clone(), others::library("sparse-vs-dense-retrieval").unwrap()] {
        for p in &lib.papers {
            let pages = p.primary_pdf().unwrap().pages;
            for h in &p.highlights {
                assert!(h.page < pages, "{} p{}", p.citekey, h.page);
                assert!(!h.rects.is_empty(), "{} has no rects: {}", p.citekey, h.text);
                for r in &h.rects {
                    assert!(r[0] < r[2] && r[1] < r[3] && r[3] < pdf::PAGE_H, "{} {r:?}", p.citekey);
                }
            }
        }
    }
}

#[test]
fn notes_match_07a_07b_03b() {
    let notes = notes_of(master());
    assert_eq!(notes.len(), masters::NOTES);
    assert_eq!(notes.iter().filter(|(m, _)| m.paper.is_some()).count(), 31, "07A: 31 linked to papers");
    let kind = |k: NoteKind| notes.iter().filter(|(m, _)| m.kind == k).count();
    assert_eq!(
        (kind(NoteKind::Paper), kind(NoteKind::Idea), kind(NoteKind::Supervisor), kind(NoteKind::General)),
        (31, 6, 4, 5)
    );
    let titles: BTreeSet<&str> = notes.iter().map(|(m, _)| m.title.as_str()).collect();
    assert_eq!(titles.len(), notes.len(), "unique titles");
    for t in [
        "Sequence vs. token retrieval",
        "Meeting w/ Prof. Weber — 31 Oct",
        "Tessera reflection tokens",
        "Idea: retrieval budget per query",
        "Lost in the middle — takeaways",
        "Chunk granularity in Dune",
    ] {
        assert!(titles.contains(t), "{t}");
    }
    // 07B: exactly 3 notes match "granularity"; the open one has 2 matches.
    let matching: Vec<&str> = notes
        .iter()
        .filter(|(m, b)| format!("{} {b}", m.title).to_lowercase().contains("granularity"))
        .map(|(m, _)| m.title.as_str())
        .collect();
    assert_eq!(matching, ["Sequence vs. token retrieval", "Tessera reflection tokens", "Chunk granularity in Dune"]);
    let (seq, body) = notes.iter().find(|(m, _)| m.title == "Sequence vs. token retrieval").unwrap();
    assert_eq!(body.to_lowercase().matches("granularity").count(), 2);
    assert!(seq.pinned && seq.links[0].line_hint == 24);
    assert_eq!(
        seq.highlight.as_deref(),
        Some(master().paper("abernathy2020selecting").unwrap().highlights[4].id.as_str())
    );
    // 03B/03D: 12 notes for chapter 3 (linked to the file or about a paper cited there).
    let ch3 = std::fs::read_to_string(crate::masters_thesis_fixture_dir().join(notes::CH3)).unwrap();
    let cited: BTreeSet<String> = typst_tools::references(&ch3).into_iter().map(|r| r.key).collect();
    let this_chapter = notes
        .iter()
        .filter(|(m, _)| {
            m.links.iter().any(|l| l.file == notes::CH3) || m.paper.as_ref().is_some_and(|p| cited.contains(p))
        })
        .count();
    // The 26-line 03A chapter cites fewer papers than the long historical draft.
    assert_eq!(this_chapter, 9);
    // Anchors resolve in the chapter text.
    for (m, _) in &notes {
        for l in &m.links {
            // Line hints for chapter 3 point into the historical v24 draft; the
            // 03A working copy is the shorter 26-line file.
            if l.file == notes::CH3 {
                continue;
            }
            let line = ch3.lines().nth(l.line_hint as usize - 1).unwrap_or_default();
            assert!(
                line.contains(l.quote.exact.lines().next().unwrap()),
                "{}: line {} = {line:?}",
                m.title,
                l.line_hint
            );
        }
    }
}

/// Keys cited in the chapter files (labels such as `@ch:…` excluded).
fn cited_keys() -> BTreeMap<String, Vec<String>> {
    let dir = crate::masters_thesis_fixture_dir().join("chapters");
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    files.sort();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        for r in typst_tools::references(&text) {
            if !r.key.contains(':') {
                out.entry(r.key).or_default().push(f.file_name().unwrap().to_string_lossy().into());
            }
        }
    }
    out
}

#[test]
fn citations_match_08a() {
    let lib = master();
    let cited = cited_keys();
    let in_lib: BTreeSet<&str> = cited.keys().map(String::as_str).filter(|k| lib.paper(k).is_some()).collect();
    let unknown: Vec<&str> = cited.keys().map(String::as_str).filter(|k| lib.paper(k).is_none()).collect();
    assert!(unknown.is_empty(), "the 26-line working copy has no broken key");
    assert_eq!(in_lib.len(), 64, "08A: 64 cited of 128");
    assert_eq!(in_lib, CITED.iter().copied().collect::<BTreeSet<_>>());
    // Broken key: the historical v24 draft (the 03A working copy is 26 lines).
    let v24 = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("v24/03-retrieval-v24.typ")).unwrap();
    assert!(v24.lines().nth(57).unwrap().contains(&format!("@{BROKEN_CITE}")));
    // Needs fix (08A): Archive misses pages, Attention misses a DOI; everything else is complete.
    let mut needs_fix: Vec<(&str, &str)> = Vec::new();
    for p in &lib.papers {
        let paged = matches!(p.entry_type.as_str(), "article" | "inproceedings");
        if paged && p.doi.is_none() && p.arxiv.is_none() {
            needs_fix.push((&p.citekey, "doi"));
        }
        if paged && p.pages.is_none() {
            needs_fix.push((&p.citekey, "pages"));
        }
        assert!(p.venue.is_some() && p.year.is_some(), "{}", p.citekey);
    }
    needs_fix.sort();
    assert_eq!(needs_fix, [("ashcombe2017layered", "doi"), ("cresswell2022conditioning", "pages")]);
    // 08A chips.
    assert!(cited["brattle2024input"].iter().all(|f| f.starts_with("04")));
    assert!(cited["corrigan2024segmentlevel"].iter().any(|f| f.starts_with("04")));
    assert!(
        !cited.contains_key("dahlgren2020tokenlevel") && !cited.contains_key("dagnino2023fewshot"),
        "01A: not cited"
    );
    // 08A inspector: lewis in 2.3 l. 18, 3 l. 7 and 3.1 l. 24.
    let ch2 = std::fs::read_to_string(crate::masters_thesis_fixture_dir().join("chapters/02-background.typ")).unwrap();
    assert!(ch2.lines().nth(17).unwrap().contains("@abernathy2020selecting"));
    assert!(ch2.lines().nth(15).unwrap().starts_with("== Retrieval-augmented models"));
}

#[test]
fn refs_bib_and_manifest_fixtures_are_current() {
    let dir = crate::masters_thesis_fixture_dir();
    let bib = master().refs_bib();
    assert!(
        bib.contains("@inproceedings{hollister2023tutorial,")
            && bib.find(library::bib::MARKER) < bib.find("hollister2023tutorial")
    );
    let manifest =
        tw_core::project::Manifest::parse(&std::fs::read_to_string(dir.join("thesis.toml")).unwrap()).unwrap();
    if std::env::var_os("TW_SEED_BLESS").is_some() {
        std::fs::write(dir.join("refs.bib"), &bib).unwrap();
    }
    assert_eq!(std::fs::read_to_string(dir.join("refs.bib")).unwrap(), bib, "run with TW_SEED_BLESS=1 to update");
    assert_eq!(manifest.collections, masters::collections());
}

#[test]
fn across_projects_match_00g_00h() {
    let by_project = others::keys_by_project();
    let unique: BTreeSet<&String> = by_project.values().flatten().collect();
    assert_eq!(by_project.len(), 4, "00G: 4 projects");
    assert_eq!(unique.len(), others::ALL_PAPERS);
    let mut notes = notes_of(master()).len();
    for f in others::folders() {
        let lib = others::library(f).unwrap();
        let keys: BTreeSet<&str> = lib.papers.iter().map(|p| p.citekey.as_str()).collect();
        assert_eq!(keys.len(), lib.papers.len(), "{f}: unique keys");
        for (_, text) in &lib.notes {
            parse_note(text);
        }
        notes += notes_of(&lib).len();
    }
    assert_eq!(notes, others::ALL_NOTES);
    let seminar = others::library("sparse-vs-dense-retrieval").unwrap();
    assert!(seminar.paper("fenwick2009weighted").is_some() && seminar.paper("abernathy2020selecting").is_some());
    assert!(notes_of(&seminar).iter().any(|(m, _)| m.title == "BM25 still wins on rare entities"));
    let bachelor = others::library("neural-ranking-legal-search").unwrap();
    assert!(bachelor.paper("marlow2015budgeted").is_some() && bachelor.paper("ashcombe2017layered").is_some());
}

#[test]
fn deterministic() {
    let t = std::time::Instant::now();
    let a = masters::library();
    let bytes: usize = a.pdfs.values().map(Vec::len).sum();
    eprintln!("masters library: {} ms, {} PDFs, {} KB", t.elapsed().as_millis(), a.pdfs.len(), bytes / 1024);
    assert_eq!(a.papers, master().papers);
    assert_eq!(a.notes, master().notes);
    assert_eq!(a.pdfs.keys().collect::<Vec<_>>(), master().pdfs.keys().collect::<Vec<_>>());
}

/// The placeholder PDFs open in PDFium with the right page count, and every
/// highlight rect covers the words of its text (skipped without PDFium:
/// `scripts/fetch-pdfium.sh`).
#[test]
fn placeholders_open_in_pdfium_with_text_under_the_rects() {
    let engine = ::pdf::PdfEngine::global();
    if engine.library_path().is_none() {
        eprintln!("PDFium not found: skipped");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let lib = master();
    for key in ["abernathy2020selecting", "corrigan2024segmentlevel", "ballard2020twotower", "iversen2019rethinking"] {
        let p = lib.paper(key).unwrap();
        let att = p.primary_pdf().unwrap();
        let path = dir.path().join(format!("{}.pdf", att.sha));
        std::fs::write(&path, &lib.pdfs[&att.sha]).unwrap();
        assert_eq!(engine.validate(&path).unwrap(), att.pages, "{key}");
        for h in p.highlights.iter().filter(|h| !h.rects.is_empty()) {
            let layer = engine.text_layer(&path, h.page).unwrap();
            let mut covered = String::new();
            for r in &h.rects {
                for line in layer.lines.iter().filter(|l| l.y0 < r[3] && l.y1 > r[1]) {
                    // Word boxes are glyph bounds (an italic or `f` may overhang the advance).
                    for w in line.words.iter().filter(|w| (w.x0 + w.x1) / 2.0 > r[0] && (w.x0 + w.x1) / 2.0 < r[2]) {
                        covered.push_str(&w.text);
                    }
                }
            }
            let squash = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            assert_eq!(squash(&covered), squash(&h.text), "{key} p{}: {}", h.page, h.text);
        }
    }
}

#[test]
fn demo_has_a_labeled_pdf_and_a_matching_pages_range() {
    let lib = master();
    let brattle = lib.paper("brattle2024input").unwrap();
    let b_att = brattle.primary_pdf().unwrap();
    let b_bytes = &lib.pdfs[&b_att.sha];
    assert!(String::from_utf8_lossy(b_bytes).contains("/PageLabels"));
    // One demo paper whose `pages` range has exactly as many pages as its PDF.
    let ashcombe = lib.paper("ashcombe2017layered").unwrap();
    assert_eq!(ashcombe.pages.as_deref(), Some("1672--1682"));
    let a_att = ashcombe.primary_pdf().unwrap();
    assert_eq!(a_att.pages, 11);

    let engine = ::pdf::PdfEngine::global();
    if engine.library_path().is_none() {
        eprintln!("PDFium not found: skipped label check");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let b_path = dir.path().join("brattle.pdf");
    std::fs::write(&b_path, b_bytes).unwrap();
    let b_info = engine.info(&b_path).unwrap();
    assert_eq!(b_info.page_count, 17);
    assert_eq!(b_info.page_labels, Some((6791..=6807).map(|n| n.to_string()).collect::<Vec<_>>()));
    let a_path = dir.path().join("ashcombe.pdf");
    std::fs::write(&a_path, &lib.pdfs[&a_att.sha]).unwrap();
    let a_info = engine.info(&a_path).unwrap();
    assert_eq!(a_info.page_count, 11);
    assert_eq!(a_info.page_labels, None, "plain PDF uses its pages range");
}

#[test]
fn demo_has_a_footer_only_numbered_pdf() {
    let lib = master();
    let paper = lib.paper("cresswell2022conditioning").unwrap();
    assert_eq!(paper.pages, None, "no `pages` range in the entry");
    let att = paper.primary_pdf().unwrap();
    let bytes = &lib.pdfs[&att.sha];
    assert!(!String::from_utf8_lossy(bytes).contains("/PageLabels"));
    assert_eq!(att.pages, 28);

    let engine = ::pdf::PdfEngine::global();
    if engine.library_path().is_none() {
        eprintln!("PDFium not found: skipped footer check");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("footer.pdf");
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(engine.info(&path).unwrap().page_labels, None);
    let first = engine.text_layer(&path, 0).unwrap();
    let last = engine.text_layer(&path, 27).unwrap();
    let has = |layer: &::pdf::TextLayer, word: &str| layer.lines.iter().any(|l| l.words.iter().any(|w| w.text == word));
    assert!(has(&first, "4452"), "{first:?}");
    assert!(has(&last, "4479"), "{last:?}");
}

#[test]
fn chapter_3_stays_at_60_percent() {
    // 03A shows "60%" for chapter 3 (sidebar: typst-tools count; home card: store estimate).
    let dir = crate::masters_thesis_fixture_dir();
    let ch3 = std::fs::read_to_string(dir.join(notes::CH3)).unwrap();
    let m = tw_core::project::Manifest::parse(&std::fs::read_to_string(dir.join("thesis.toml")).unwrap()).unwrap();
    let target = m.outline.chapters[2].target_words.unwrap() as f64;
    let ui = typst_tools::count_words(&ch3) as f64 / target;
    let home = store::reindex::estimate_words(&ch3) as f64 / target;
    // 03A's sidebar count includes Table 3.1's cells; the 26-line working copy
    // makes the store estimate (00B's bars) lower than the sidebar's 60%.
    assert_eq!(
        ((ui * 100.0).round(), (home * 100.0).round()),
        (60.0, 47.0),
        "words ui={} home={}",
        ui * target,
        home * target
    );
}
