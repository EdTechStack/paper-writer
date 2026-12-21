use super::*;
use chrono::TimeZone;

const DEMO_BIB: &str = include_str!("../../tests/fixtures/refs18.bib");

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 3, 10, 0, 0).unwrap()
}

fn lewis() -> PaperFile {
    let mut p = PaperFile::new("abernathy2020selecting", t0());
    p.title = "Selecting Evidence before Writing Grounded Answers".into();
    p.authors = vec![
        Author { family: "Abernathy".into(), given: Some("Dario".into()) },
        Author { family: "Ferraro".into(), given: Some("Sven".into()) },
        Author { family: "Hargrove".into(), given: Some("Dilip".into()) },
    ];
    p.year = Some(2020);
    p.venue = Some("Advances in Neural Information Processing Systems".into());
    p.entry_type = "inproceedings".into();
    p.doi = Some("10.5555/2020.5557".into());
    p.arxiv = Some("9912.10000".into());
    p.pages = Some("4452--4467".into());
    p.abstract_text = Some("We study evidence selection.".into());
    p.bibtex_extra.insert("volume".into(), "57".into());
    p.bibtex_extra.insert("publisher".into(), "Curran Associates, Inc.".into());
    p
}

type BibView = (String, String, Vec<Author>, Option<i32>, Option<String>, BTreeMap<String, String>);

fn bib_view(p: &PaperFile) -> BibView {
    (p.entry_type.clone(), p.title.clone(), p.authors.clone(), p.year, p.venue.clone(), fields_of(p))
}

fn reparse(p: &PaperFile) -> PaperFile {
    let (papers, failed) = papers_from_bibtex(&entry_bibtex(p), t0());
    assert!(failed.is_empty(), "{}", entry_bibtex(p));
    papers.into_iter().next().unwrap()
}

#[test]
fn entry_format_is_deterministic() {
    assert_eq!(
        entry_bibtex(&lewis()),
        "@inproceedings{abernathy2020selecting,
  author        = {Abernathy, Dario and Ferraro, Sven and Hargrove, Dilip},
  title         = {Selecting Evidence before Writing Grounded Answers},
  booktitle     = {Advances in Neural Information Processing Systems},
  publisher     = {Curran Associates, Inc.},
  year          = {2020},
  volume        = {57},
  pages         = {4452--4467},
  doi           = {10.5555/2020.5557},
  eprint        = {9912.10000},
  archiveprefix = {arXiv},
  url           = {}
}"
        .replace("  url           = {}\n", "")
        .replace(",\n}", "\n}")
    );
}

#[test]
fn model_round_trips_through_bibtex() {
    let p = lewis();
    let back = reparse(&p);
    assert_eq!(bib_view(&back), bib_view(&p));
    // abstract is not written to refs.bib.
    assert_eq!(back.abstract_text, None);

    let mut odd = PaperFile::new("x:odd-key.1", t0());
    odd.title = "Q&A over 100% of the_data: {Cedar} vs. GPT-3 (with $\\alpha$)".into();
    odd.authors = vec![
        Author { family: "OpenAI".into(), given: None },
        Author { family: "World Health Organization".into(), given: None },
        Author { family: "van der Berg".into(), given: Some("Jan".into()) },
        Author { family: "De Cao".into(), given: Some("Nicola".into()) },
    ];
    odd.entry_type = "misc".into();
    odd.venue = Some("arXiv preprint".into());
    odd.url = Some("https://example.org/a%20b?x=1&y=_2".into());
    odd.bibtex_extra.insert("note".into(), "Accepted at #1 venue".into());
    let back = reparse(&odd);
    assert_eq!(back.authors, odd.authors);
    assert_eq!(back.url, odd.url);
    assert_eq!(back.venue, odd.venue);
    assert_eq!(back.bibtex_extra, odd.bibtex_extra);
    assert_eq!(back.title, "Q&A over 100% of the_data: Cedar vs. GPT-3 (with $\\alpha$)");
    // Stable after the first normalization.
    assert_eq!(entry_bibtex(&reparse(&back)), entry_bibtex(&back));
}

#[test]
fn venue_follows_entry_type() {
    for (ty, field) in [
        ("article", "journal"),
        ("inproceedings", "booktitle"),
        ("phdthesis", "school"),
        ("techreport", "institution"),
        ("book", "publisher"),
        ("misc", "howpublished"),
    ] {
        let mut p = PaperFile::new("k", t0());
        p.title = "T".into();
        p.entry_type = ty.into();
        p.venue = Some("Venue".into());
        assert!(entry_bibtex(&p).contains(&format!("{field} = {{Venue}}")), "{ty}");
        assert_eq!(reparse(&p).venue.as_deref(), Some("Venue"));
    }
    // Reading: journaltitle (biblatex) is accepted as a venue too.
    let (ps, _) = papers_from_bibtex("@article{k, title={T}, journaltitle={J. Foo}, date={2021-03}}", t0());
    assert_eq!(ps[0].venue.as_deref(), Some("J. Foo"));
    assert_eq!(ps[0].year, Some(2021));
    assert_eq!(ps[0].bibtex_extra.get("date").map(String::as_str), Some("2021-03"));
}

#[test]
fn protects_capitals() {
    assert_eq!(
        protect_capitals("Quarry: Retrieval-Augmented Pre-Training"),
        "Quarry: Retrieval-Augmented Pre-Training"
    );
    assert_eq!(protect_capitals("Tessera: Learning"), "Tessera: Learning");
    assert_eq!(protect_capitals("Mosaic over Cedar (Dune)"), "Mosaic over Cedar ({Dune})");
    assert_eq!(protect_capitals("Already {NLP}"), "Already {NLP}");
}

fn library_of(keys: &[&str]) -> Vec<PaperFile> {
    let (all, failed) = papers_from_bibtex(DEMO_BIB, t0());
    assert!(failed.is_empty(), "{failed:?}");
    all.into_iter().filter(|p| keys.contains(&p.citekey.as_str())).collect()
}

#[test]
fn demo_bib_parses_completely() {
    let (all, failed) = papers_from_bibtex(DEMO_BIB, t0());
    assert!(failed.is_empty());
    assert_eq!(all.len(), 18);
    let guu = all.iter().find(|p| p.citekey == "bellweather2020hidden").unwrap();
    assert_eq!(guu.title, "Hidden Index Lookup during Language Model Pre-Training");
    let lewis = all.iter().find(|p| p.citekey == "abernathy2020selecting").unwrap();
    assert_eq!(lewis.authors[6].family, "Ravenscroft");
    assert_eq!(lewis.pages.as_deref(), Some("4452--4467"));
}

#[test]
fn legacy_header_is_not_kept_as_foreign_text() {
    let legacy = format!("{LEGACY_HEADER}\n\n@article{{foreign2021,\n  title = {{Kept as written}},\n}}\n");
    let mut papers = Vec::new();
    let m = merge_refs_bib(&legacy, None, &mut papers);
    let out = render_refs_bib(&papers, &m.foreign);
    assert!(out.starts_with(HEADER));
    assert!(!out.contains(LEGACY_HEADER), "{out}");
}

#[test]
fn first_adoption_keeps_foreign_entries_verbatim() {
    let mut papers = library_of(&["abernathy2020selecting", "bellweather2020hidden"]);
    let m = merge_refs_bib(DEMO_BIB, None, &mut papers);
    assert!(m.changed.is_empty(), "{:?}", m.changed);
    assert_eq!(m.foreign_keys.len(), 16);
    let out = render_refs_bib(&papers, &m.foreign);
    assert!(out.starts_with(HEADER));
    // Every foreign entry byte-for-byte.
    for raw in scan_entries(DEMO_BIB) {
        let key = raw.key.unwrap();
        let src = &DEMO_BIB[raw.range];
        if key == "abernathy2020selecting" || key == "bellweather2020hidden" {
            let (_, after) = out.split_once(MARKER).unwrap();
            assert!(!after.contains(&format!("{{{key},")));
        } else {
            let (_, after) = out.split_once(MARKER).unwrap();
            assert!(after.contains(src), "{key} not preserved");
        }
    }
    // Managed part sorted by key.
    let (managed, _) = split_refs_bib(&out);
    let keys: Vec<_> = scan_entries(managed).into_iter().filter_map(|r| r.key).collect();
    assert_eq!(keys, ["abernathy2020selecting", "bellweather2020hidden"]);

    // Idempotent: syncing the rendered file changes nothing.
    let m2 = merge_refs_bib(&out, Some(&out), &mut papers);
    assert!(m2.changed.is_empty());
    assert_eq!(render_refs_bib(&papers, &m2.foreign), out);
    // …even without a base.
    let m3 = merge_refs_bib(&out, None, &mut papers);
    assert!(m3.changed.is_empty());
    assert_eq!(render_refs_bib(&papers, &m3.foreign), out);
}

#[test]
fn foreign_part_survives_byte_for_byte() {
    let foreign = "\n% my own stuff\n@string{ jmlr = \"JMLR\" }\n@ARTICLE{ weird ,\n   title = \"Odd {Formatting}\" # jmlr,\n\tyear=1999}\n\n\n@misc(paren, title = {Parens})\n";
    let mut papers = vec![lewis()];
    let text = render_refs_bib(&papers, foreign);
    let m = merge_refs_bib(&text, Some(&text), &mut papers);
    assert_eq!(m.foreign, foreign);
    assert_eq!(m.foreign_keys, ["weird", "paren"]);
    assert_eq!(render_refs_bib(&papers, &m.foreign), text);
}

#[test]
fn manual_edit_flows_into_library() {
    let mut papers = library_of(&["bellweather2020hidden", "abernathy2020selecting"]);
    let m = merge_refs_bib(DEMO_BIB, None, &mut papers);
    let written = render_refs_bib(&papers, &m.foreign);
    // The user adds `volume` and changes the pages of bellweather2020hidden in refs.bib.
    let edited =
        written.replace("  pages         = {6001--6010},", "  volume        = {119},\n  pages         = {6001--6020},");
    assert_ne!(edited, written);
    let m = merge_refs_bib(&edited, Some(&written), &mut papers);
    assert_eq!(m.changed, ["bellweather2020hidden"]);
    let guu = papers.iter().find(|p| p.citekey == "bellweather2020hidden").unwrap();
    assert_eq!(guu.pages.as_deref(), Some("6001--6020"));
    assert_eq!(guu.bibtex_extra.get("volume").map(String::as_str), Some("119"));
    // Re-normalized: aligned again, foreign untouched.
    let renorm = render_refs_bib(&papers, &m.foreign);
    assert!(renorm.contains("  volume        = {119},"));
    assert_eq!(split_refs_bib(&renorm).1, split_refs_bib(&written).1);
}

#[test]
fn field_level_last_writer_wins() {
    let mut papers = vec![lewis()];
    let base = render_refs_bib(&papers, "");
    // Library edit after the last write (title), refs.bib edit of another field (pages).
    papers[0].title = "RAG (camera-ready title)".into();
    let edited = base.replace("{4452--4467}", "{2846--2855}");
    let m = merge_refs_bib(&edited, Some(&base), &mut papers);
    assert_eq!(m.changed, ["abernathy2020selecting"]);
    assert_eq!(papers[0].title, "RAG (camera-ready title)");
    assert_eq!(papers[0].pages.as_deref(), Some("2846--2855"));
    assert_eq!(papers[0].abstract_text.as_deref(), Some("We study evidence selection."));
    // Removing a field in refs.bib removes it from the paper.
    let base = render_refs_bib(&papers, "");
    let edited = base.replace("  doi           = {10.5555/2020.5557},\n", "");
    merge_refs_bib(&edited, Some(&base), &mut papers);
    assert_eq!(papers[0].doi, None);
    // Changing the entry type moves the venue to the new type's field.
    let base = render_refs_bib(&papers, "");
    let edited = base.replace("@inproceedings{abernathy2020selecting", "@article{abernathy2020selecting");
    merge_refs_bib(&edited, Some(&base), &mut papers);
    assert_eq!(papers[0].entry_type, "article");
    assert!(entry_bibtex(&papers[0]).contains("journal       = {Advances"));
}

#[test]
fn unknown_entries_move_below_marker_and_library_keys_leave_it() {
    let mut papers = vec![lewis()];
    let base = render_refs_bib(&papers, "\n@misc{foreign1, title = {F}}\n");
    // User pastes a new entry into the managed part.
    let edited = base.replace(&format!("\n{MARKER}"), &format!("@book{{pasted, title = {{P}}}}\n\n{MARKER}"));
    let m = merge_refs_bib(&edited, Some(&base), &mut papers);
    assert!(m.changed.is_empty());
    assert_eq!(m.foreign_keys, ["foreign1", "pasted"]);
    assert!(m.foreign.contains("@misc{foreign1, title = {F}}"));
    assert!(m.foreign.contains("@book{pasted, title = {P}}"));

    // A foreign entry added to the library leaves the foreign part.
    let mut f1 = PaperFile::new("foreign1", t0());
    f1.title = "F".into();
    papers.push(f1);
    let text = render_refs_bib(&papers, &m.foreign);
    let m2 = merge_refs_bib(&text, Some(&text), &mut papers);
    assert_eq!(m2.foreign_keys, ["pasted"]);
    assert!(!m2.foreign.contains("foreign1"));
    let out = render_refs_bib(&papers, &m2.foreign);
    assert_eq!(scan_entries(&out).iter().filter(|r| r.key.as_deref() == Some("foreign1")).count(), 1);
}

#[test]
fn removed_or_renamed_papers_leave_refs_bib() {
    let mut papers = vec![lewis()];
    let base = render_refs_bib(&papers, "");
    papers[0].citekey = "abernathy2020".into();
    let m = merge_refs_bib(&base, Some(&base), &mut papers);
    assert!(m.foreign_keys.is_empty() && m.foreign.is_empty(), "{m:?}");
    let out = render_refs_bib(&papers, &m.foreign);
    let keys: Vec<_> = scan_entries(&out).into_iter().filter_map(|r| r.key).collect();
    assert_eq!(keys, ["abernathy2020"]);
    // Without a base file, the managed part of a managed refs.bib counts as ours too.
    let m = merge_refs_bib(&base, None, &mut papers);
    assert!(m.foreign_keys.is_empty());
}

#[test]
fn unparsable_library_entry_is_not_merged() {
    let mut papers = vec![lewis()];
    let base = render_refs_bib(&papers, "");
    let edited = base.replace("{Abernathy, Dario", "{Abernathy, Dario {");
    let m = merge_refs_bib(&edited, Some(&base), &mut papers);
    assert!(m.changed.is_empty());
    assert_eq!(m.unparsable, ["abernathy2020selecting"]);
}

#[test]
fn scanner_handles_entry_forms() {
    let text = "junk @notentry\n@comment{x}\n  @Article{ a1 ,\n title={A {b} c}}\n@misc(b2, title=\"x)\")\n";
    let es = scan_entries(text);
    let got: Vec<_> = es.iter().map(|e| (e.kind.as_str(), e.key.as_deref())).collect();
    assert_eq!(got, [("comment", None), ("article", Some("a1")), ("misc", Some("b2"))]);
}
