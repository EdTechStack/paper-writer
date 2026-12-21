//! ⌘K on the seeded demo world (Master's thesis): "granularity" across papers,
//! highlights, notes and manuscript (00F), cite-key ranking, live manuscript updates,
//! and the per-keystroke budget (≤ 16 ms, issue §12).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::TimeZone;
use tw_core::{Paths, ProjectId};

use super::*;
use crate::cli::Cli;

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    id: ProjectId,
    root: PathBuf,
}

async fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    Demo { _tmp: tmp, state, id, root }
}

fn section(r: &PaletteResults, s: PaletteSection) -> Vec<&PaletteItem> {
    r.items.iter().filter(|i| i.section == s).collect()
}

fn bold(text: &str, m: &[u32]) -> String {
    m.iter().map(|&i| text.chars().nth(i as usize).unwrap()).collect()
}

#[tokio::test]
async fn granularity_across_papers_highlights_notes_and_manuscript() {
    let d = demo().await;
    let r = palette(&d.state, "granularity", Some(d.id), None).await.unwrap();
    for i in &r.items {
        eprintln!("{:?} {} | {:?} | {:?}", i.section, i.title, i.subtitle, i.extra);
    }
    eprintln!("total = {}", r.total);

    let papers = section(&r, PaletteSection::Papers);
    assert_eq!(papers[0].id, format!("paper:{}/abernathy2020selecting", d.id));
    let Some(PaletteExtra::Paper { citekey, text, matches }) = &papers[0].extra else { panic!() };
    assert_eq!(citekey, "abernathy2020selecting");
    assert_eq!(text, "Abernathy et al. 2020 · granularity in 4 highlights");
    assert_eq!(bold(text, matches), "granularity");
    assert!(papers.iter().any(|p| matches!(&p.extra,
        Some(PaletteExtra::Paper { citekey, text, .. }) if citekey == "corrigan2024segmentlevel" && text.ends_with("granularity in abstract"))));

    let highlights = section(&r, PaletteSection::Highlights);
    assert_eq!(highlights.len(), 3);
    let Some(PaletteExtra::Quote { text, color, matches, .. }) = &highlights[0].extra else { panic!() };
    assert!(text.starts_with("We compare two granularity settings"), "{text}");
    assert_eq!(color, "yellow");
    assert_eq!(bold(text, matches), "granularity");
    assert!(highlights[0].subtitle.as_deref().unwrap().ends_with("· Abernathy et al. 2020"));

    let notes = section(&r, PaletteSection::Notes);
    assert_eq!(notes.len(), 3);
    assert!(notes.iter().any(|n| n.title == "Sequence vs. token retrieval"));
    assert!(notes.iter().all(|n| n.subtitle.as_deref().unwrap().starts_with("edited ")));

    let ms = section(&r, PaletteSection::Manuscript);
    assert_eq!(ms[0].title, "03-retrieval.typ");
    assert_eq!(ms[0].subtitle.as_deref(), Some("line 16 · Chapter 3"));
    assert_eq!(ms[0].id, format!("manuscript:{}/chapters/03-retrieval.typ:16", d.id));
    let Some(PaletteExtra::Code { text, matches }) = &ms[0].extra else { panic!() };
    assert_eq!(text, "[*Model*], [*Granularity*], [*Critique*],");
    assert_eq!(bold(text, matches), "Granularity");

    // Sections in 00F order; total counts every match, not just the shown rows.
    let order: Vec<PaletteSection> = r.items.iter().map(|i| i.section).fold(Vec::new(), |mut v, s| {
        if v.last() != Some(&s) {
            v.push(s);
        }
        v
    });
    assert_eq!(
        order,
        [PaletteSection::Papers, PaletteSection::Highlights, PaletteSection::Notes, PaletteSection::Manuscript]
    );
    assert!(r.total as usize > r.items.len());

    // Tab scope: one section, more rows.
    let r = palette(&d.state, "granularity", Some(d.id), Some(PaletteSection::Manuscript)).await.unwrap();
    assert_eq!(r.scope, Some(PaletteSection::Manuscript));
    assert!(r.items.len() > 3 && r.items.iter().all(|i| i.section == PaletteSection::Manuscript));
    assert_eq!(r.total as usize, r.items.len());
    let r = palette(&d.state, "export", Some(d.id), Some(PaletteSection::Actions)).await.unwrap();
    assert!(r.items.iter().all(|i| i.section == PaletteSection::Actions) && !r.items.is_empty());

    // Home: every project; the empty query keeps Issue 1's lists.
    let r = palette(&d.state, "granularity", None, None).await.unwrap();
    assert!(!section(&r, PaletteSection::Papers).is_empty());
    let r = palette(&d.state, "", Some(d.id), None).await.unwrap();
    assert!(r.items.iter().all(|i| matches!(i.section, PaletteSection::Actions | PaletteSection::Projects)));
}

#[tokio::test]
async fn exact_cite_key_jumps_to_the_top() {
    let d = demo().await;
    let r = palette(&d.state, "@abernathy2020selecting", Some(d.id), None).await.unwrap();
    assert_eq!(r.items[0].id, format!("paper:{}/abernathy2020selecting", d.id));
    // A key prefix finds the paper too.
    let r = palette(&d.state, "corrigan2024segment", Some(d.id), None).await.unwrap();
    assert_eq!(r.items[0].id, format!("paper:{}/corrigan2024segmentlevel", d.id));
}

#[tokio::test]
async fn manuscript_follows_saved_files() {
    let d = demo().await;
    palette(&d.state, "x", Some(d.id), None).await.unwrap(); // prepares the indexes
    let file = "chapters/03-retrieval.typ";
    let text = std::fs::read_to_string(d.root.join(file)).unwrap();
    std::fs::write(d.root.join(file), format!("{text}\nZanzibarization is a made-up word.\n")).unwrap();
    on_fs_changed(&d.state.search, &d.state.store, d.id, &d.root, &[file.to_string()]);
    let r = palette(&d.state, "zanzibar", Some(d.id), Some(PaletteSection::Manuscript)).await.unwrap();
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].title, "03-retrieval.typ");
    // Substring search via the trigram table.
    let r = palette(&d.state, "anzibariz", Some(d.id), Some(PaletteSection::Manuscript)).await.unwrap();
    assert_eq!(r.items.len(), 1);
    std::fs::remove_file(d.root.join(file)).unwrap();
    on_fs_changed(&d.state.search, &d.state.store, d.id, &d.root, &[file.to_string()]);
    let r = palette(&d.state, "zanzibar", Some(d.id), Some(PaletteSection::Manuscript)).await.unwrap();
    assert!(r.items.is_empty());
}

/// Issue §12: "⌘K finds granularity … within one frame per keystroke (≤ 16 ms)".
/// Times every prefix of "granularity" (+ a few other queries) after the palette opened,
/// both as one merged call and as the UI's per-section calls.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn keystroke_budget_on_the_demo_project() {
    let d = demo().await;
    warm(&d.state, Some(d.id)).await;
    let queries: Vec<String> = (1..="granularity".len())
        .map(|n| "granularity"[..n].to_string())
        .chain(["retrieval", "dense passage", "@abernathy", "self rag critique", "zzzz"].map(String::from))
        .collect();
    let mut merged = Duration::ZERO;
    let mut per_section = Duration::ZERO;
    for _round in 0..2 {
        for q in &queries {
            let t = Instant::now();
            palette(&d.state, q, Some(d.id), None).await.unwrap();
            merged = merged.max(t.elapsed());
            for s in [
                PaletteSection::Papers,
                PaletteSection::Highlights,
                PaletteSection::Notes,
                PaletteSection::Manuscript,
                PaletteSection::Actions,
                PaletteSection::Projects,
            ] {
                let t = Instant::now();
                palette(&d.state, q, Some(d.id), Some(s)).await.unwrap();
                per_section = per_section.max(t.elapsed());
            }
        }
    }
    eprintln!(
        "palette keystroke (128 papers, 1,412 highlights, 46 notes): worst merged = {merged:?}, worst single section = {per_section:?}"
    );
    let budget = if cfg!(debug_assertions) { Duration::from_millis(80) } else { Duration::from_millis(16) };
    assert!(merged < budget, "merged keystroke took {merged:?}");
}

#[test]
fn edited_ago_labels() {
    let now = Utc.with_ymd_and_hms(2026, 11, 16, 12, 0, 0).unwrap();
    let ago = |s: i64| edited_ago(now - chrono::Duration::seconds(s), now);
    assert_eq!(ago(5), "edited just now");
    assert_eq!(ago(300), "edited 5 min ago");
    assert_eq!(ago(3 * 3600), "edited 3 h ago");
    assert_eq!(ago(2 * 86_400 + 60), "edited 2 d ago");
    assert_eq!(ago(21 * 86_400), "edited 3 w ago");
    assert_eq!(ago(400 * 86_400), "edited 12 Oct 2025");
}

#[test]
fn manuscript_scan_includes_latex_prose_but_not_code() {
    let t = tempfile::tempdir().unwrap();
    let w = |p: &str| {
        let p = t.path().join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "text").unwrap();
    };
    w("main.tex");
    w("chapters/01-intro.tex");
    w("notes.typ");
    w("custom.sty");
    w("plain.bst");
    w("refs.bib");
    let files = source_files(t.path());
    assert!(files.contains(&"main.tex".to_string()));
    assert!(files.contains(&"chapters/01-intro.tex".to_string()));
    assert!(files.contains(&"notes.typ".to_string()));
    assert!(!files.iter().any(|f| f.ends_with(".sty") || f.ends_with(".bst") || f.ends_with(".bib")), "{files:?}");
}
