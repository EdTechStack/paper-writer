use super::*;
use chrono::{Duration, TimeZone};
use library::model::{Attachment, Author, Highlight, HighlightColor};
use std::time::Instant;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 3, 10, 0, 0).unwrap()
}

fn store() -> (tempfile::TempDir, Store, ProjectId) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(&dir.path().join("app.db")).unwrap();
    let id = ProjectId::new();
    add_project(&s, id, "Master's Thesis");
    (dir, s, id)
}

fn add_project(s: &Store, id: ProjectId, title: &str) {
    let (id, title) = (id.to_string(), title.to_string());
    s.write(move |c| {
        c.execute(
            "INSERT INTO projects (id, path, title, kind, added) VALUES (?1, ?2, ?3, 'masters-thesis', '2026-10-01T00:00:00Z')",
            params![id, format!("/tmp/{id}"), title],
        )
        .db()
    })
    .unwrap();
}

fn paper(key: &str, title: &str, families: &[&str], year: i32, minutes: i64) -> PaperFile {
    let mut p = PaperFile::new(key, t0() + Duration::minutes(minutes));
    p.title = title.into();
    p.authors = families.iter().map(|f| Author { family: (*f).into(), given: Some("A.".into()) }).collect();
    p.year = Some(year);
    p.entry_type = "inproceedings".into();
    p.venue = Some("NeurIPS".into());
    p
}

fn hl(id: &str, page: u32, text: &str, note: Option<&str>) -> Highlight {
    Highlight {
        id: id.into(),
        color: HighlightColor::Green,
        kind: Default::default(),
        page,
        created: t0(),
        edited: None,
        text: text.into(),
        rects: vec![],
        anchor: None,
        section: None,
        note: note.map(str::to_string),
        used_in: vec![],
        not_found: false,
    }
}

fn entry(p: PaperFile) -> IndexEntry {
    IndexEntry { file_hash: format!("h-{}", p.citekey), paper: p }
}

fn demo(s: &Store, id: ProjectId) {
    let mut lewis = paper(
        "abernathy2020selecting",
        "Selecting Evidence before Writing Grounded Answers",
        &["Abernathy", "Ferraro", "Hargrove", "Jessup"],
        2020,
        3,
    );
    lewis.highlights.push(hl(
        "h1",
        3,
        "a retriever over a document index of Wikipedia",
        Some("cf. @ballard2020twotower"),
    ));
    lewis.collections = vec!["retrieval".into(), "to-read".into()];
    lewis.reading.state = ReadingState::InProgress;
    lewis.reading.percent = 21;
    lewis.attachments.push(Attachment {
        sha: "3f9a1c00000000e2".into(),
        pages: 19,
        primary: true,
        ..Default::default()
    });
    let mut guu = paper(
        "bellweather2020hidden",
        "Hidden Index Lookup during Language Model Pre-Training",
        &["Bellweather"],
        2020,
        2,
    );
    guu.collections = vec!["retrieval".into()];
    guu.reading.state = ReadingState::Done;
    guu.reading.percent = 100;
    let mut vas = paper(
        "ashcombe2017layered",
        "Layered Query-Key Networks for Sequence Transduction",
        &["Ashcombe", "Larkspur"],
        2017,
        1,
    );
    vas.highlights.push(hl("h2", 1, "The Transformer uses dense retrieval of nothing", None));
    vas.abstract_text = Some("We propose the Transformer, based solely on attention mechanisms.".into());
    let brown =
        paper("ferraro2020selecting", "Selecting coverage signals under tight latency budgets", &["Ferraro"], 2020, 0);
    s.library_upsert(id, vec![entry(lewis), entry(guu), entry(vas), entry(brown)]).unwrap();
}

fn keys(p: &LibraryPage) -> Vec<&str> {
    p.rows.iter().map(|r| r.citekey.as_str()).collect()
}

#[test]
fn list_filters_sorts_and_counts() {
    let (_d, s, id) = store();
    demo(&s, id);
    let page = s.library_list(Some(id), &LibraryQuery::default()).unwrap();
    assert_eq!(
        keys(&page),
        ["abernathy2020selecting", "bellweather2020hidden", "ashcombe2017layered", "ferraro2020selecting"]
    );
    assert_eq!(page.total, 4);
    assert_eq!(page.highlight_count, 2);
    assert_eq!(page.counts, FilterCounts { all: 4, unread: 2, annotated: 2, cited: 0 });
    let lewis = &page.rows[0];
    assert_eq!(lewis.authors_short, "Abernathy, Ferraro, Hargrove, et al.");
    assert_eq!(lewis.thumb_url.as_deref(), Some(format!("twthumb://paper/{id}/3f9a1c00000000e2").as_str()));
    assert_eq!(lewis.note_count, 1);
    assert_eq!(lewis.project_title.as_deref(), Some("Master's Thesis"));

    let q = |filter, sort, reverse, collection: Option<&str>| LibraryQuery {
        filter,
        sort,
        reverse,
        collection: collection.map(str::to_string),
        ..Default::default()
    };
    let p = s.library_list(Some(id), &q(LibraryFilter::Unread, LibrarySort::Title, false, None)).unwrap();
    assert_eq!(keys(&p), ["ashcombe2017layered", "ferraro2020selecting"]);
    let p = s.library_list(Some(id), &q(LibraryFilter::Annotated, LibrarySort::Year, false, None)).unwrap();
    assert_eq!(keys(&p), ["abernathy2020selecting", "ashcombe2017layered"]);
    let p = s.library_list(Some(id), &q(LibraryFilter::All, LibrarySort::Read, false, None)).unwrap();
    assert_eq!(keys(&p)[..2], ["bellweather2020hidden", "abernathy2020selecting"]);
    let p = s.library_list(Some(id), &q(LibraryFilter::All, LibrarySort::Added, true, Some("retrieval"))).unwrap();
    assert_eq!(keys(&p), ["bellweather2020hidden", "abernathy2020selecting"]);
    assert_eq!(p.counts.all, 2);
    assert_eq!(p.total, 2);

    let counts = s.library_collection_counts(id).unwrap();
    assert_eq!(counts.get("retrieval"), Some(&2));
    assert_eq!(counts.get("to-read"), Some(&1));
}

#[test]
fn cited_in_and_cited_filter() {
    let (_d, s, id) = store();
    demo(&s, id);
    let chip = CitedChip { label: "Ch 3".into(), file: "chapters/03-retrieval.typ".into(), lines: vec![12, 40] };
    s.library_set_cited(id, HashMap::from([("bellweather2020hidden".to_string(), vec![chip.clone()])])).unwrap();
    let p = s.library_list(Some(id), &LibraryQuery { filter: LibraryFilter::Cited, ..Default::default() }).unwrap();
    assert_eq!(keys(&p), ["bellweather2020hidden"]);
    assert_eq!(p.rows[0].cited_in, [chip]);
    assert_eq!(p.counts.cited, 1);
    // Re-upserting the paper keeps the chips (they come from the manuscript scan).
    let guu = paper("bellweather2020hidden", "Quarry", &["Bellweather"], 2020, 2);
    s.library_upsert(id, vec![entry(guu)]).unwrap();
    assert_eq!(s.library_rows(id, &["bellweather2020hidden".into()]).unwrap()[0].cited_in.len(), 1);
}

#[test]
fn search_title_authors_abstract_highlights() {
    let (_d, s, id) = store();
    demo(&s, id);
    let search = |text: &str, scopes: Vec<SearchScope>| {
        s.library_list(Some(id), &LibraryQuery { search: Some(text.into()), scopes, ..Default::default() }).unwrap()
    };
    // Title hits first, then highlight-only rows with a snippet.
    let p = search("selecting", vec![]);
    assert!(keys(&p).contains(&"abernathy2020selecting"));
    let m = p.rows.iter().find(|r| r.citekey == "abernathy2020selecting").unwrap().search_match.as_ref().unwrap();
    assert_eq!(m.title, [[0, 9]]);
    let vas = search("dense retrieval", vec![SearchScope::Highlights]);
    let h = vas.rows[0].search_match.as_ref().unwrap().highlight.as_ref().unwrap();
    assert_eq!(h.page, 1);
    assert!(h.text.contains("dense retrieval"));
    assert!(!h.ranges.is_empty());
    // Scopes.
    assert_eq!(keys(&search("retrieval", vec![SearchScope::Highlights])), ["ashcombe2017layered"]);
    assert_eq!(keys(&search("ferraro", vec![SearchScope::Title])), Vec::<&str>::new());
    let p = search("hargrove", vec![SearchScope::Authors]);
    assert_eq!(keys(&p), ["abernathy2020selecting"]);
    assert_eq!(p.rows[0].search_match.as_ref().unwrap().authors, [[20, 28]]);
    assert_eq!(keys(&search("solely attention", vec![SearchScope::Abstract])), ["ashcombe2017layered"]);
    // Multi-token AND, diacritics-insensitive, notes are searchable.
    assert_eq!(keys(&search("retriev wiki", vec![])), ["abernathy2020selecting"]);
    assert_eq!(keys(&search("hargrove", vec![])), ["abernathy2020selecting"]);
    // Cite keys are not a library search scope (⌘K finds them); punctuation-only searches return nothing.
    assert_eq!(keys(&search("ferraro2020selecting", vec![])), Vec::<&str>::new());
    assert!(search("\"*", vec![]).rows.is_empty());
    // Totals stay "in 4 papers".
    assert_eq!(search("retrieval", vec![]).total, 4);
}

#[test]
fn fulltext_survives_upserts_and_delete_cleans_up() {
    let (_d, s, id) = store();
    demo(&s, id);
    assert_eq!(
        s.library_missing_fulltext(id).unwrap(),
        [("abernathy2020selecting".to_string(), "3f9a1c00000000e2".to_string())]
    );
    s.library_set_fulltext(id, "abernathy2020selecting".into(), "granularity of retrieval".into()).unwrap();
    assert!(s.library_missing_fulltext(id).unwrap().is_empty());
    let mut lewis = paper("abernathy2020selecting", "RAG renamed", &["Abernathy"], 2020, 3);
    lewis.attachments.push(Attachment {
        sha: "3f9a1c00000000e2".into(),
        pages: 19,
        primary: true,
        ..Default::default()
    });
    s.library_upsert(id, vec![entry(lewis)]).unwrap();
    let n: i64 = s
        .read(|c| {
            c.query_row("SELECT COUNT(*) FROM fts_papers WHERE fts_papers MATCH 'granularity'", [], |r| r.get(0)).db()
        })
        .unwrap();
    assert_eq!(n, 1);
    s.library_delete(id, vec!["abernathy2020selecting".into()]).unwrap();
    let (papers, fts, hls, fth): (i64, i64, i64, i64) = s
        .read(|c| {
            c.query_row(
                "SELECT (SELECT COUNT(*) FROM papers), (SELECT COUNT(*) FROM fts_papers),
                        (SELECT COUNT(*) FROM highlights), (SELECT COUNT(*) FROM fts_highlights)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .db()
        })
        .unwrap();
    assert_eq!((papers, fts, hls, fth), (3, 3, 1, 1));
    assert_eq!(s.library_hashes(id).unwrap().len(), 3);
    s.library_clear(id).unwrap();
    assert!(s.library_hashes(id).unwrap().is_empty());
}

#[test]
fn all_papers_across_projects() {
    let (_d, s, id) = store();
    demo(&s, id);
    let other = ProjectId::new();
    add_project(&s, other, "Seminar Report");
    s.library_upsert(other, vec![entry(paper("smith2021x", "Other Retrieval", &["Smith"], 2021, 9))]).unwrap();
    let p = s.library_list(None, &LibraryQuery::default()).unwrap();
    assert_eq!(p.total, 5);
    assert_eq!(p.rows[0].project_title.as_deref(), Some("Seminar Report"));
    assert_eq!(s.library_count_all().unwrap(), 5);
    let p = s.library_list(None, &LibraryQuery { search: Some("retrieval".into()), ..Default::default() }).unwrap();
    assert!(keys(&p).contains(&"smith2021x"));
    let c = s.library_cite_candidates(id).unwrap();
    assert_eq!(c.len(), 4);
    let lewis = c.iter().find(|c| c.citekey == "abernathy2020selecting").unwrap();
    assert_eq!(lewis.authors_short, "Abernathy et al.");
    assert_eq!(lewis.authors, ["Abernathy", "Ferraro", "Hargrove", "Jessup"]);
    assert!(lewis.has_pdf);
}

#[test]
fn helpers() {
    assert_eq!(search_tokens("Tessera: über"), ["tessera", "über"]);
    assert_eq!(fts_query(&["a\"b".into()], &["title"]), "{title} : (\"a\"\"b\"*)");
    assert_eq!(match_ranges("Über retrieval-Retrieval", &["uber".into(), "retr".into()]), [[0, 4], [5, 9], [15, 19]]);
    let text = format!("{}found retrieval here {}", "lead ".repeat(20), "tail ".repeat(40));
    let (s, r) = snippet(&text, &["retrieval".into()]);
    assert!(s.starts_with("…lead") && s.ends_with('…'), "{s}");
    assert_eq!(r.len(), 1);
    let (short, r) = snippet("A retrieval.", &["retrieval".into()]);
    assert_eq!((short.as_str(), r), ("A retrieval.", vec![[2, 11]]));
}

/// §3 budget: ≤ 16 ms per keystroke on 128 papers; must stay fast on 10k.
#[test]
fn search_performance() {
    let (_d, s, id) = store();
    let words =
        ["retrieval", "augmented", "dense", "sparse", "language", "model", "passage", "reranking", "memory", "tokens"];
    let mk = |n: usize| -> Vec<IndexEntry> {
        (0..n)
            .map(|i| {
                let t = format!("{} {} {} study {i}", words[i % 10], words[(i / 10) % 10], words[(i / 7) % 10]);
                let mut p = paper(&format!("k{i}"), &t, &["Author", "Second"], 2000 + (i % 25) as i32, i as i64);
                p.abstract_text = Some(format!("We study {} for {}.", words[(i / 3) % 10], words[(i / 5) % 10]));
                for h in 0..(i % 12) {
                    p.highlights.push(hl(
                        &format!("h{i}-{h}"),
                        h as u32,
                        &format!("{} over a {} index", words[h % 10], words[(h + i) % 10]),
                        None,
                    ));
                }
                entry(p)
            })
            .collect()
    };
    let time = |n: usize, s: &Store| {
        let mut worst = 0u128;
        for q in ["r", "re", "ret", "retr", "retri", "retrie", "retriev", "retrieva", "retrieval", "retrieval den"] {
            let t = Instant::now();
            let p = s.library_list(Some(id), &LibraryQuery { search: Some(q.into()), ..Default::default() }).unwrap();
            assert!(!p.rows.is_empty());
            let us = t.elapsed().as_micros();
            if std::env::var_os("TW_PERF_VERBOSE").is_some() {
                eprintln!("  {q:?}: {} rows, {:.2} ms", p.rows.len(), us as f64 / 1000.0);
            }
            worst = worst.max(us);
        }
        eprintln!("library search, {n} papers: worst keystroke {:.2} ms", worst as f64 / 1000.0);
        worst
    };
    s.library_upsert(id, mk(128)).unwrap();
    let w128 = time(128, &s);
    s.library_upsert(id, mk(10_000)).unwrap();
    let w10k = time(10_000, &s);
    // Debug builds are slower; release numbers are reported in the status file.
    assert!(w128 < 50_000, "{w128} µs");
    assert!(w10k < 1_500_000, "{w10k} µs");
}
