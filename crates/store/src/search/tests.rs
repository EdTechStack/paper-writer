use super::*;
use crate::library::IndexEntry;
use crate::notes::NoteRow;
use chrono::TimeZone;
use library::model::{Author, Highlight, HighlightColor, PaperFile};
use tw_core::ProjectId;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 3, 10, 0, 0).unwrap()
}

fn store() -> (tempfile::TempDir, Store, ProjectId) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(&dir.path().join("app.db")).unwrap();
    let id = ProjectId::new();
    let pid = id.to_string();
    s.write(move |c| {
        c.execute(
            "INSERT INTO projects (id, path, title, kind, added)
             VALUES (?1, ?2, 'Thesis', 'masters-thesis', '2026-10-01T00:00:00Z')",
            params![pid, format!("/tmp/{pid}")],
        )
        .db()
    })
    .unwrap();
    (dir, s, id)
}

fn hl(id: &str, page: u32, text: &str) -> Highlight {
    Highlight {
        id: id.into(),
        color: HighlightColor::Yellow,
        kind: Default::default(),
        page,
        created: t0(),
        edited: None,
        text: text.into(),
        rects: vec![],
        anchor: None,
        section: None,
        note: None,
        used_in: vec![],
        not_found: false,
    }
}

fn paper(key: &str, title: &str, families: &[&str]) -> PaperFile {
    let mut p = PaperFile::new(key, t0());
    p.title = title.into();
    p.authors = families.iter().map(|f| Author { family: (*f).into(), given: None }).collect();
    p.year = Some(2020);
    p
}

fn seed(s: &Store, id: ProjectId) {
    let mut lewis = paper(
        "abernathy2020selecting",
        "Selecting Evidence before Writing Grounded Answers",
        &["Abernathy", "Ferraro", "Hargrove", "Jessup"],
    );
    lewis.highlights = vec![
        hl("h3", 5, "Sequence granularity is cheaper at decoding time."),
        hl(
            "h1",
            3,
            "We compare two granularity settings: one passage fixed for the whole answer, or a fresh passage for each token.",
        ),
        hl("h2", 4, "At token granularity the generator can draw on several passages within a single answer."),
        hl("h0", 1, "Nothing to see here."),
    ];
    let mut asai = paper(
        "corrigan2024segmentlevel",
        "Tessera: Learning to Retrieve, Generate, and Critique",
        &["Corrigan", "Vogel"],
    );
    asai.abstract_text = Some("Tessera decides at segment granularity whether evidence is needed.".into());
    let gran = paper("granular2021", "Something Else Entirely", &["Doe"]);
    let entries =
        [lewis, asai, gran].into_iter().map(|p| IndexEntry { file_hash: p.citekey.clone(), paper: p }).collect();
    s.library_upsert(id, entries).unwrap();
    let note = |nid: &str, title: &str, body: &str| NoteRow {
        project_id: id.to_string(),
        id: nid.into(),
        path: format!("notes/{nid}.md"),
        title: title.into(),
        kind: "idea".into(),
        created: t0(),
        updated: t0(),
        body: body.into(),
        plain: body.into(),
        links_json: "[]".into(),
        ..Default::default()
    };
    s.notes_apply(
        vec![
            note(
                "n1",
                "Sequence vs. token retrieval",
                "Lattice-Sequence commits to one passage for the whole output; which granularity works better depends on how often the topic shifts.",
            ),
            note("n2", "Unrelated", "Nothing here."),
        ],
        vec![],
    )
    .unwrap();
    s.manuscript_apply(
        &id.to_string(),
        vec![ManuscriptSource {
            file: "chapters/03-retrieval.typ".into(),
            hash: "a".into(),
            text: "= Retrieval\n\n  [*Model*], [*Granularity*], [*Critique*],\n) <tab:granularity>\nGranularity matters for two reasons, says the long prose line here.\n".into(),
        }],
        vec![],
    )
    .unwrap();
}

fn run<T>(s: &Store, f: impl FnOnce(&Connection, &Ticket) -> AppResult<T>) -> T {
    let latest = Latest::default();
    s.read_latest(&latest, 0, f).unwrap()
}

fn hit_text(text: &str, m: &[u32]) -> String {
    m.iter().map(|&i| text.chars().nth(i as usize).unwrap()).collect()
}

#[test]
fn text_helpers() {
    let toks = vec!["gran".to_string()];
    assert_eq!(word_matches("[*Granularity*]", &toks), vec![2, 3, 4, 5]);
    assert!(word_matches("ingranular", &toks).is_empty());
    assert_eq!(word_matches("Über gran", &["uber".to_string()]), vec![0, 1, 2, 3]);
    assert_eq!(substring_matches("Granularity", "ULAR"), vec![4, 5, 6, 7]);
    let (s, m) = excerpt(
        "Lattice-Sequence commits to one passage for the whole output; which granularity works better depends.",
        |s| word_matches(s, &["granularity".to_string()]),
        8,
        40,
    );
    assert_eq!(s, "…which granularity works better depends.");
    assert_eq!(hit_text(&s, &m), "granularity");
    assert_eq!(matched_word("At token granularity the", &toks).as_deref(), Some("granularity"));
    assert!(SearchQuery::parse("  @ ").is_none());
    assert_eq!(SearchQuery::parse("@abernathy2020selecting").unwrap().text, "abernathy2020selecting");
}

#[test]
fn papers_rank_key_title_highlights_abstract() {
    let (_d, s, id) = store();
    seed(&s, id);
    let pid = id.to_string();
    let q = SearchQuery::parse("granularity").unwrap();
    let h = run(&s, |c, t| search_papers(c, Some(&pid), &q, 3, t));
    assert_eq!(h.total, 2);
    assert_eq!(h.items[0].citekey, "abernathy2020selecting");
    assert_eq!(h.items[0].authors, "Abernathy et al.");
    assert_eq!(h.items[0].reason, PaperReason::Highlights { count: 3, word: "granularity".into() });
    assert_eq!(h.items[1].reason, PaperReason::Abstract { word: "granularity".into() });

    // Exact cite key first, key prefix before other fields.
    let q = SearchQuery::parse("@corrigan2024segmentlevel").unwrap();
    let h = run(&s, |c, t| search_papers(c, Some(&pid), &q, 3, t));
    assert_eq!(h.items[0].reason, PaperReason::Key);
    let q = SearchQuery::parse("gran").unwrap();
    let h = run(&s, |c, t| search_papers(c, Some(&pid), &q, 3, t));
    assert_eq!(h.items[0].citekey, "granular2021");
    assert_eq!(h.items[0].reason, PaperReason::KeyPrefix);
    // Title hits carry char matches; all projects work too.
    let q = SearchQuery::parse("selecting").unwrap();
    let h = run(&s, |c, t| search_papers(c, None, &q, 3, t));
    assert_eq!(h.items[0].reason, PaperReason::Title);
    assert_eq!(hit_text(&h.items[0].title, &h.items[0].title_matches), "Selecting");
}

#[test]
fn highlights_by_paper_then_page() {
    let (_d, s, id) = store();
    seed(&s, id);
    let q = SearchQuery::parse("granularity").unwrap();
    let h = run(&s, |c, t| search_highlights(c, Some(&id.to_string()), &q, 3, t));
    assert_eq!(h.total, 3);
    let ids: Vec<_> = h.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["h1", "h2", "h3"]);
    assert_eq!(h.items[0].color, "yellow");
    assert_eq!(h.items[0].authors, "Abernathy et al.");
    assert_eq!(hit_text(&h.items[0].text, &h.items[0].matches), "granularity");
}

#[test]
fn notes_with_excerpt() {
    let (_d, s, id) = store();
    seed(&s, id);
    let q = SearchQuery::parse("granularity").unwrap();
    let h = run(&s, |c, t| search_notes(c, Some(&id.to_string()), &q, 3, t));
    assert_eq!(h.total, 1);
    assert_eq!(h.items[0].title, "Sequence vs. token retrieval");
    assert!(h.items[0].excerpt.starts_with("…which granularity"), "{}", h.items[0].excerpt);
    assert_eq!(h.items[0].updated, t0());
}

#[test]
fn manuscript_lines_prose_before_labels_then_substrings() {
    let (_d, s, id) = store();
    seed(&s, id);
    let pid = id.to_string();
    let q = SearchQuery::parse("granularity").unwrap();
    let h = run(&s, |c, t| search_manuscript(c, Some(&pid), &q, 5, t));
    assert_eq!(h.total, 3);
    let lines: Vec<u32> = h.items.iter().map(|i| i.line).collect();
    assert_eq!(lines, [3, 5, 4], "table line, prose, then the label");
    assert_eq!(h.items[0].text, "[*Model*], [*Granularity*], [*Critique*],");
    assert_eq!(hit_text(&h.items[0].text, &h.items[0].matches), "Granularity");

    // Substring (trigram) hits.
    let q = SearchQuery::parse("ularity").unwrap();
    let h = run(&s, |c, t| search_manuscript(c, Some(&pid), &q, 5, t));
    assert_eq!(h.total, 3);
    assert_eq!(hit_text(&h.items[0].text, &h.items[0].matches), "ularity");

    // Re-indexing replaces a file's lines; removing drops them.
    s.manuscript_apply(
        &pid,
        vec![ManuscriptSource {
            file: "chapters/03-retrieval.typ".into(),
            hash: "b".into(),
            text: "granularity\n".into(),
        }],
        vec![],
    )
    .unwrap();
    let q = SearchQuery::parse("granularity").unwrap();
    assert_eq!(run(&s, |c, t| search_manuscript(c, Some(&pid), &q, 5, t)).total, 1);
    assert_eq!(s.manuscript_hashes(&pid).unwrap()["chapters/03-retrieval.typ"], "b");
    s.manuscript_clear(&pid).unwrap();
    assert_eq!(run(&s, |c, t| search_manuscript(c, Some(&pid), &q, 5, t)).total, 0);
}

#[test]
fn newer_query_cancels_older() {
    let (_d, s, _id) = store();
    let latest = Latest::default();
    // A query that notices a newer one started on the same slot gives up.
    let r = s.read_latest(&latest, 1, |_c, t| {
        let inner = s.read_latest(&latest, 1, |_c, t2| Ok(t2.stale()));
        assert!(!inner.unwrap());
        t.check()
    });
    assert_eq!(r.unwrap_err().kind, tw_core::ErrorKind::Cancelled);
    // Other slots are independent.
    let r = s.read_latest(&latest, 2, |_c, t| {
        let _ = s.read_latest(&latest, 3, |_c, _| Ok(()));
        t.check()
    });
    assert!(r.is_ok());
}
