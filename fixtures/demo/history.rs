//! The Master's thesis git history shown on 05A/05F/05G/05H (Issue 4 §16): v1
//! "Create thesis" on 1 Oct, writing autosaves while chapters 1–2 grow, milestones
//! v19 "Drafted §2.5" (22 Oct 15:50), v20 "Chapter 2 complete" (28 Oct 19:03),
//! v21 "Organised reading notes" (2 Nov 19:40), v22 "Sent to supervisor" (4 Nov
//! 17:45, PDF · 38 pp), v23 "Compared Lattice-Seq with Tessera" (5 Nov 11:02) and v24
//! "Drafted Table 3.1 and §3.1" (5 Nov 14:32). Every commit touches exactly one
//! area: Writing, Notes or Papers. Times are Europe/Berlin; `SEED_NOW` is 14:36.
//!
//! The working tree stays exactly the 03A fixture (older screens must not change), so
//! it is *ahead* of v24: chapter 3 (the 03A draft) and refs.bib + Gadget (added
//! today) are uncommitted, which is what 05C's "Save Milestone" offers to save.
//!
//! Commits are built from in-memory trees (git2), never from the working tree, so every
//! version is a consistent snapshot. `library/pdf/` is never committed (Issue 4 §8);
//! the demo's PDFs live on disk, untracked.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use git2::{IndexEntry, IndexTime, Oid, Repository, Signature, Time};
use library::PaperFile;
use sha2::{Digest, Sha256};
use store::Store;
use tw_core::{AppError, AppResult, ProjectId};
use vcs::Area;

use crate::research::{DemoLibrary, at_utc as utc, bib};

/// Files of one snapshot: relative path → contents.
type Files = BTreeMap<String, Vec<u8>>;

pub const CHAPTER3: &str = "chapters/03-retrieval.typ";
/// v24's chapter 3 (the history fixture). The 03A working copy is the shorter
/// v25 draft, so history versions are built from this committed source instead.
const CHAPTER3_V24: &str = include_str!("v24/03-retrieval-v24.typ");
/// Added today, after v24: part of the uncommitted changes (05C "refs.bib").
pub const UNCOMMITTED_PAPER: &str = "dunsmore2023external";
pub const ANNOTATED_PAPER: &str = "abernathy2020selecting";
/// Highlights / notes the "Annotated Abernathy et al. 2020" commit adds (05A meta).
pub const ANNOTATED_HIGHLIGHTS: usize = 14;
pub const ANNOTATED_NOTES: usize = 3;
pub const IMPORTED_PAPERS: usize = 12;
/// Highest milestone: "24 milestones" in the 05A subtitle.
pub const VERSIONS: u32 = 24;
/// Bare repository next to the demo data (`$TW_DEMO_DIR/remote.git`), set as `origin`.
pub const REMOTE_DIR: &str = "remote.git";

/// v24 (14:32 Berlin): the last backup; 05A says "backed up to GitHub 4 min ago".
pub fn last_push_at() -> DateTime<Utc> {
    utc(2026, 11, 5, 13, 32)
}

/// 05D deep-link scenario: a real conflict state. Another device's commit branches
/// from v23 and rewrites the same §3.1 sentence; HEAD (v24) rewrote it differently.
/// Nothing is merged or checked out; `.thesis/sync.json` holds the state and the blobs.
pub fn seed_sync_conflict(paths: &tw_core::Paths) -> AppResult<()> {
    use git2::Time;
    let root = crate::masters_thesis_root(paths);
    let repo = Repository::open(&root).map_err(git_err("Could not open the demo project"))?;
    let head = repo.head().and_then(|h| h.peel_to_commit()).map_err(git_err("Could not read HEAD"))?;
    let v23 = repo
        .find_reference(&format!("refs/tags/{}", vcs::milestone::milestone_tag(23)))
        .and_then(|r| r.peel_to_commit())
        .map_err(git_err("v23 missing from the demo history"))?;
    let ours_tree = head.tree().map_err(git_err("Could not read HEAD"))?;
    let ours_blob = ours_tree.get_path(Path::new(CHAPTER3)).map_err(git_err("Chapter 3 missing at HEAD"))?.id();
    let ours = repo.find_blob(ours_blob).map_err(git_err("Could not read HEAD chapter 3"))?;
    let ours_text = String::from_utf8_lossy(ours.content()).into_owned();
    let common_text = replace_once(&ours_text, SEQ_SENTENCE_V24, SEQ_SENTENCE_V23);
    let common_blob = repo.blob(common_text.as_bytes()).map_err(git_err("Could not write the common base"))?;
    // The other device has the same §3.1 revision but kept a different sentence.
    let theirs_text = replace_once(
        &ours_text,
        SEQ_SENTENCE_V24,
        "the whole output @abernathy2020selecting, Tessera retrieves\non demand, segment by segment, and critiques what it\nretrieves.\n",
    );
    let their_blob = repo.blob(theirs_text.as_bytes()).map_err(git_err("Could not write the other device's file"))?;
    let chapters = ours_tree.get_name("chapters").ok_or_else(|| AppError::internal("chapters/ missing at HEAD"))?;
    let chapters_tree = repo.find_tree(chapters.id()).map_err(git_err("Could not read HEAD chapters"))?;
    let mut builder =
        repo.treebuilder(Some(&chapters_tree)).map_err(git_err("Could not build the other device's tree"))?;
    builder
        .insert("03-retrieval.typ", their_blob, 0o100644)
        .map_err(git_err("Could not build the other device's tree"))?;
    let chapters_id = builder.write().map_err(git_err("Could not build the other device's tree"))?;
    let mut root_builder =
        repo.treebuilder(Some(&ours_tree)).map_err(git_err("Could not build the other device's tree"))?;
    root_builder
        .insert("chapters", chapters_id, 0o040000)
        .map_err(git_err("Could not build the other device's tree"))?;
    let tree_id = root_builder.write().map_err(git_err("Could not build the other device's tree"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the other device's tree"))?;
    let sig = Signature::new("Lena Hoffmann", &author_email(), &Time::new(utc(2026, 11, 5, 12, 52).timestamp(), 60))
        .map_err(git_err("Invalid conflict author"))?;
    let theirs = repo
        .commit(None, &sig, &sig, "Autosave\n\nThesis-Kind: autosave\n", &tree, &[&v23])
        .map_err(git_err("Could not write the other device's commit"))?;
    let state = vcs::sync::ConflictState {
        theirs: theirs.to_string(),
        ours: head.id().to_string(),
        files: vec![vcs::sync::ConflictEntry {
            path: CHAPTER3.into(),
            base: Some(common_blob.to_string()),
            ours: Some(ours_blob.to_string()),
            theirs: Some(their_blob.to_string()),
            hunks: 1,
            structured: false,
        }],
        choices: std::collections::BTreeMap::new(),
        ours_time: utc(2026, 11, 5, 13, 10),
        theirs_time: utc(2026, 11, 5, 12, 52),
    };
    let path = root.join(vcs::sync::STATE_FILE);
    std::fs::create_dir_all(path.parent().unwrap_or(&root))?;
    let bytes = serde_json::to_vec_pretty(&state).map_err(|e| AppError::internal(e.to_string()))?;
    tw_core::fsutil::write_atomic(&path, &bytes)?;
    Ok(())
}

/// `.thesis/backup.json`: the fake remote accepted v24 at 14:32, so `backup_status`
/// says "backed up to GitHub 4 min ago" (the shape `services::sync::backup::Persisted`).
fn write_backup_memory(root: &Path) -> AppResult<()> {
    let path = root.join(".thesis/backup.json");
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let repo = Repository::open(root).map_err(git_err("Could not open the demo project"))?;
    let tags = repo
        .tag_names(Some(&format!("{}*", vcs::milestone::TAG_PREFIX)))
        .map_err(git_err("Could not read milestones"))?;
    let mut pushed: Vec<String> = tags.iter().flatten().map(str::to_string).collect();
    pushed.sort();
    let at = last_push_at().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let tags = pushed.iter().map(|t| format!("    \"{t}\"")).collect::<Vec<_>>().join(",\n");
    let json = format!(
        "{{\n  \"last_push_at\": \"{at}\",\n  \"pushed_tags\": [\n{tags}\n  ],\n  \"needs_access\": null,\n  \"repo_private\": null\n}}\n"
    );
    tw_core::fsutil::write_atomic(&path, json.as_bytes())?;
    Ok(())
}

/// Commit identity: profile name + GitHub noreply address (no user id in the demo
/// account, so the `<login>@users.noreply.github.com` fallback from the brief).
pub fn author_email() -> String {
    format!("{}@users.noreply.github.com", crate::GITHUB_LOGIN)
}

// --- chapter 3 at v22 / planning autosaves / 13:10 autosave / v23 / v24 --------------

const HEADING_31: &str = "== Sequence- vs. token-level retrieval\n\n";
/// 05A, first paragraph of §3.1 (v24): "how often" → "the granularity at which",
/// "+ and condition the whole generation on that evidence".
pub const GRANULARITY_V24: &str = "Retrieval-augmented models differ in the granularity at which\nthey consult the retriever. Early systems retrieve once per query\nand condition the whole generation on that evidence, while later\nwork interleaves retrieval with decoding.\n\n";
pub const GRANULARITY_V23: &str = "Retrieval-augmented models differ in how often\nthey consult the retriever. Early systems retrieve once per query,\nwhile later work interleaves retrieval with decoding.\n\n";
const SEQ_SENTENCE_03A: &str = "the whole output @abernathy2020selecting, Tessera @corrigan2024segmentlevel\n";
/// 05A, after Table 3.1 (v24): "+ Tessera [2] decides … receives." "− This is discussed further below."
pub const SEQ_SENTENCE_V24: &str = "the whole output @abernathy2020selecting, Tessera @corrigan2024segmentlevel\ndecides per segment whether to retrieve at all and critiques\nthe passages it receives.\n";
pub const SEQ_SENTENCE_V23: &str = "the whole output @abernathy2020selecting, This is discussed further below.\n";
const TABLE_START: &str = "#figure(\n  table(\n    columns: 3,";
const TABLE_END: &str = ") <tab:granularity>\n\n";
/// v24's long §3.2 paragraph (the working copy, below 03A's fold). v23 has only
/// [`BOTH_METHODS_V23`]; v24 replaces it and adds the Sentinel citation (change 4).
const BOTH_METHODS_V24_START: &str = "Both methods still depend";
const BOTH_METHODS_V23: &str = "Both methods still depend on what the retriever returns: a critic can reject a weak passage but cannot find a better one @ballard2020twotower, and irrelevant context distracts even strong models. A useful way to separate these concerns is to score every candidate passage on two independent axes before it reaches the generator. The first axis asks whether the passage is about the right entity, event or relation; the second asks whether it actually supports the claim that is being written. Entity-level relevance is cheap to estimate with a lexical or dense retriever, while support depends on the sentence under construction and has to be judged late, after the draft hypothesis is known. A separate checklist recorded the page, the working hypothesis and the reviewer who first raised the objection. Marginalia and folio numbers really mattered too during every old flood repair. Obscure marginalia survived quietly in the departmental archive itself still.\n";
/// The 13:10 autosave appends these 88 words to v23's §3.2 paragraph.
const AUTOSAVE_WORDS: &str = "The annotation pass also records why a passage was kept, not only that it was kept, so the writer can later see whether a sentence rests on a definition, a result or an assumption. That record is short, but it makes the provenance panel genuinely useful during revision. It also lets a second reader check the same decision without reopening every paper, which matters when a supervisor reviews a chapter and wants to know why a particular source was trusted, and whether evidence would survive a second reading.\n";
/// v22's shorter planning section (replaced by the 640-word draft in v23).
const PLANNING_V22: &str = "Retrieval planning was still an open question when this chapter was written. The outline named the sections, but the queries were chosen ad hoc while drafting, and the evidence budget was a fixed number of passages per section. The approach worked well enough for background material, yet it could not explain why a particular passage had been selected, and it offered no way to notice that a section needed more evidence than the library could provide. Editors of the period preferred manual card catalogs, because a printed index went stale as soon as the next journal issue arrived. Librarians described the trade-off in strikingly modern terms: recall suffered when the catalogue was narrow, precision suffered when it was broad, and the reader had no way to tell which failure they were seeing. Their solution was to maintain both a subject index and an author index, with yearly supplements. The cabinet was rebuilt twice after floods, and each reconstruction reused the older cards.\n";
const PLANNING_V22_MARK: &str = "A retrieval plan is the part of the system";

/// The five v22.1–v22.5 writing autosaves (+240 words in total, Issue 4 §16).
/// Each chunk is 48 words; [`planning_extra`] appends the first `n` chunks.
const PLANNING_EXTRA: [&str; 5] = [
    "The first writing pass kept the planning section close to the outline, naming each subsection explicitly without committing to an argument. A second pass added the retrieval budget and the evidence threshold, because both still decide how much context a section needs before it can make a claim.",
    "A later pass connected the planning section to the reading notes: every query in the outline now points at one annotated paper and one recorded decision. That link makes the chapter easier to review, since a reader can follow each claim back to the page that motivated it.",
    "The next revision tightened the comparison between manual catalogues and retrieval systems. Both depend on an index that ages, both hide their recall failures, and both improve when a second, independent index covers the gaps. The analogy runs through the whole section instead of appearing in one sentence.",
    "Revision four moved the cost discussion forward. A retrieval plan is only useful if it names the number of calls, the size of the prompt and the latency budget, so the subsection now states all three before describing the experiments. The numbers stay provisional until the evaluation chapter.",
    "Finally, the planning section names the two failure modes that the rest of the chapter will test in detail: retrieving too little for a multi-hop question and retrieving so much that the generator ignores the middle of the prompt. Both failures are measurable with the same annotation protocol.",
];

fn planning_extra(n: usize) -> String {
    let mut out = String::new();
    for chunk in PLANNING_EXTRA.iter().take(n.min(PLANNING_EXTRA.len())) {
        out.push_str(chunk);
        out.push(' ');
    }
    out
}

fn replace_once(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "chapter 3 fixture changed: {from:?}");
    text.replacen(from, to, 1)
}

/// Chapter 3 as committed in v24 (the history fixture; the working copy is the
/// shorter v25 draft that 03A shows).
pub fn chapter3_v24(_working: &str) -> String {
    let working = CHAPTER3_V24;
    let t = replace_once(working, HEADING_31, &format!("{HEADING_31}{GRANULARITY_V24}"));
    replace_once(&t, SEQ_SENTENCE_03A, SEQ_SENTENCE_V24)
}

/// Chapter 3 at the 13:10 autosave: 88 words appended to v23's §3.2 paragraph.
fn chapter3_autosave(working: &str) -> String {
    let t = chapter3_v23(working);
    replace_once(&t, BOTH_METHODS_V23, &format!("{BOTH_METHODS_V23}{AUTOSAVE_WORDS}"))
}

/// Chapter 3 at v23: no Table 3.1, the older first paragraph and closing sentence.
pub fn chapter3_v23(working: &str) -> String {
    let t = chapter3_v24(working);
    let t = replace_once(&t, GRANULARITY_V24, GRANULARITY_V23);
    let start = t.find(TABLE_START).expect("Table 3.1");
    let end = t[start..].find(TABLE_END).expect("Table 3.1 label") + start + TABLE_END.len();
    let t = format!("{}{}", &t[..start], &t[end..]);
    let t = replace_once(&t, SEQ_SENTENCE_V24, SEQ_SENTENCE_V23);
    let start = t.find(BOTH_METHODS_V24_START).expect("§3.2 paragraph");
    let end = t[start..].find("\n\n// Parked").expect("end of §3.2 paragraph") + start;
    format!("{}{}\n\n{}", &t[..start], BOTH_METHODS_V23.trim_end(), &t[end + 2..])
}

/// Chapter 3 at v22 ("Sent to supervisor"): before the retrieval-planning draft.
fn chapter3_v22(working: &str) -> String {
    let t = chapter3_v23(working);
    let start = t.find(PLANNING_V22_MARK).expect("planning section");
    format!("{}{}", &t[..start], PLANNING_V22)
}

/// Chapter 3 after `n` of the five planning autosaves.
fn chapter3_planning(working: &str, n: usize) -> String {
    format!("{}{}\n", chapter3_v22(working), planning_extra(n))
}

// --- staged notes (05F) -------------------------------------------------------------

const NOTE_BUDGET: &str = "Idea: retrieval budget per query";
const NOTE_MEETING: &str = "Meeting w/ Prof. Weber — 31 Oct";
const NOTE_CRITIQUE: &str = "Tessera critique";
const NOTE_SEQUENCE: &str = "Sequence vs. token retrieval";
const NOTE_REFLECTION: &str = "Tessera reflection tokens";
const NOTE_FIRST_OUTLINE: &str = "First outline for Chapter 3";

/// Notes that grow in v21 ("Organised reading notes", +1,240 words).
const V21_NOTES: [&str; 9] = [
    "Transformer basics for Ch 2",
    "Few-shot prompting as a baseline",
    "LAMA probes",
    "PopQA: when not to retrieve",
    "Archive chunked cross-attention",
    "Fusion-in-Decoder reads 100 passages",
    "In-context RALM",
    "Tundra zero-shot results",
    "BM25 parameters",
];

/// Which note snapshot a commit holds (notes only arrive/change at ★ events).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotesMode {
    /// The bulk of the research notes (before the first ★ note).
    Base,
    /// + "Retrieval budget per query" (v19.1, 28 Oct 11:20).
    Budget,
    /// + the v21 edits to nine notes.
    V21,
    /// + "Meeting with Prof. Weber" (v21.1, 4 Nov 16:10).
    Meeting,
    /// + "Tessera critique" (v23.1, 5 Nov 13:48).
    Critique,
    /// + "Tessera reflection tokens", three edits (v23.2, 5 Nov 14:12).
    Edited,
}

fn note_of(bytes: &[u8]) -> Option<notes::NoteFile> {
    notes::NoteFile::parse(std::str::from_utf8(bytes).ok()?).ok()
}

/// The v23.2 base of "Sequence vs. token retrieval" (before the critique paragraph).
fn sequence_before(target: &str) -> String {
    let t = replace_once(
        target,
        "That difference is the cleanest way to motivate adaptive retrieval in Chapter 3.",
        "This is the cleanest way to motivate adaptive retrieval.",
    );
    t.replace(
        "\n\nThe critique tokens are the missing piece for §3.2: retrieval can be gated per segment, not just per query.\n",
        "",
    )
    .trim_end()
    .to_string()
}

/// The deleted note from 05F: the first chapter 3 outline, replaced by the manuscript.
fn first_outline_note() -> (String, String) {
    let at = utc(2026, 10, 14, 9, 0);
    let meta = notes::NoteMeta {
        id: crate::research::ulid_at(at, "note/First outline for Chapter 3"),
        title: NOTE_FIRST_OUTLINE.into(),
        kind: notes::NoteKind::General,
        paper: None,
        page: None,
        highlight: None,
        pinned: false,
        tags: Vec::new(),
        created: at,
        updated: utc(2026, 10, 30, 17, 0),
        links: Vec::new(),
        headline: None,
        relevance: library::Relevance::None,
        questions: Vec::new(),
        extra: Default::default(),
    };
    let path = notes::NoteFile::rel_path(&meta.id, &crate::research::notes::slug(&meta.title));
    let body = "3.1 Granularity · 3.2 Critique · 3.3 Cost. Replaced by the outline in the manuscript.\n";
    (path, notes::NoteFile { meta, body: body.into() }.to_text())
}

/// The `notes/` files of one commit.
pub fn notes_snapshot(working: &Files, mode: NotesMode) -> Files {
    let mut out = Files::new();
    let edited = mode == NotesMode::Edited;
    for (path, bytes) in working.iter().filter(|(p, _)| p.starts_with("notes/")) {
        // Paper notes (`notes/papers/`, 02A) are copied as written: their body is the
        // summary, not a note body that the demo grows.
        if path.starts_with("notes/papers/") {
            out.insert(path.clone(), bytes.clone());
            continue;
        }
        let Some(note) = note_of(bytes) else { continue };
        let title = note.meta.title.as_str();
        if [NOTE_BUDGET, NOTE_MEETING, NOTE_CRITIQUE, NOTE_REFLECTION].contains(&title) {
            continue;
        }
        if title == NOTE_FIRST_OUTLINE {
            continue;
        }
        let mut body = note.body.clone();
        if V21_NOTES.contains(&title)
            && (mode as u8) < NotesMode::V21 as u8
            && let Some(cut) = body.find("\n\nEdited while organising the reading notes")
        {
            body.truncate(cut);
        }
        if title == NOTE_SEQUENCE && !edited {
            body = sequence_before(&body);
        }
        out.insert(path.clone(), note_with_body(&note, &body).into_bytes());
    }
    let include = |from: NotesMode| -> bool { mode as u8 >= from as u8 };
    for (title, threshold) in [
        (NOTE_BUDGET, NotesMode::Budget),
        (NOTE_MEETING, NotesMode::Meeting),
        (NOTE_CRITIQUE, NotesMode::Critique),
        (NOTE_REFLECTION, NotesMode::Edited),
    ] {
        if include(threshold)
            && let Some((path, bytes)) = working
                .iter()
                .find(|(p, b)| p.starts_with("notes/") && note_of(b).is_some_and(|n| n.meta.title == title))
            && let Some(note) = note_of(bytes)
        {
            out.insert(path.clone(), note_with_body(&note, &note.body).into_bytes());
        }
    }
    if !edited {
        let (path, text) = first_outline_note();
        out.insert(path, text.into_bytes());
    }
    out
}

fn note_with_body(note: &notes::NoteFile, body: &str) -> String {
    let mut n = note.clone();
    n.body = format!("{}\n", body.trim_end());
    n.to_text()
}

// --- the timeline -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Initial,
    Autosave,
    Import,
}

/// Which library papers a commit holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PapersMode {
    /// Everything except the Zotero import, Dune/Chen (added later) and Gadget.
    Base,
    /// + the 12 papers imported from Zotero (v19.1).
    Imported,
    /// + the Abernathy et al. 2020 annotations (v21.1).
    Abernathy,
    /// The historical RAG survey copy leaves the library (v22.1).
    NoHalloran,
    /// + Dune and Drayton 2024 (v22.2).
    AddedTwo,
    /// + the Tessera, Lost in the Middle and Sentinel annotations (v22.3).
    Annotated,
}

impl PapersMode {
    fn imported(self) -> bool {
        self >= PapersMode::Imported
    }
    fn annotated(self) -> bool {
        self == PapersMode::Annotated
    }
    fn gao(self) -> bool {
        self < PapersMode::NoHalloran
    }
    fn added_two(self) -> bool {
        self >= PapersMode::AddedTwo
    }
}

/// Papers whose introduction is a ★ event (held back before v22.2).
const FUTURE_PAPERS: [&str; 2] = ["ballard2020twotower", "drayton2024stresstesting"];
/// The one of them the chapters cite from the start.
const CITED_EARLY: &str = "ballard2020twotower";
const REMOVED_PAPER: &str = "halloran2023budgeted";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ch3 {
    /// Truncated v22 planning, grown with the chapter progress.
    Progress,
    /// Full v22 planning section.
    V22,
    /// v22 + the first `n` of the five planning autosaves.
    Planning(usize),
    /// 13:10 autosave (+88 words in §3.2).
    Autosave,
    /// v23 draft.
    V23,
    /// v24 working copy (05A).
    V24,
}

#[derive(Debug, Clone, Copy)]
pub enum Change {
    Writing { progress: [f32; 6], ch3: Ch3, chapters: bool },
    Notes(NotesMode),
    Papers(PapersMode),
}

/// Extra commit trailers for Papers/Notes batches.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub papers: Vec<&'static str>,
    pub count: Option<u32>,
    pub highlights: Option<u32>,
    pub margin_notes: Option<u32>,
    pub notes: Option<u32>,
    pub source: Option<&'static str>,
    pub collections: Option<&'static str>,
}

/// One commit of the seeded history (newest last).
#[derive(Debug, Clone)]
pub struct Step {
    pub area: Area,
    pub kind: StepKind,
    pub title: &'static str,
    pub at: DateTime<Utc>,
    /// Fixed `Thesis-Words` (05A/05F numbers); `None` = computed from the snapshot.
    pub words: Option<(u32, u32)>,
    /// `milestone/vN` tag number.
    pub milestone: Option<u32>,
    /// Index into `PRIOR_EXPORTS` for the tag's `Thesis-Export*` trailers.
    pub export: Option<usize>,
    pub meta: Meta,
    pub change: Change,
}

const FULL: [f32; 6] = [1.0; 6];

fn writing(title: &'static str, at: DateTime<Utc>, progress: [f32; 6], ch3: Ch3) -> Step {
    Step {
        area: Area::Writing,
        kind: StepKind::Autosave,
        title,
        at,
        words: None,
        milestone: None,
        export: None,
        meta: Meta::default(),
        change: Change::Writing { progress, ch3, chapters: true },
    }
}

fn notes(title: &'static str, at: DateTime<Utc>, mode: NotesMode) -> Step {
    Step {
        area: Area::Notes,
        kind: StepKind::Autosave,
        title,
        at,
        words: None,
        milestone: None,
        export: None,
        meta: Meta::default(),
        change: Change::Notes(mode),
    }
}

fn papers(title: &'static str, at: DateTime<Utc>, mode: PapersMode, meta: Meta) -> Step {
    Step {
        area: Area::Papers,
        kind: StepKind::Autosave,
        title,
        at,
        words: None,
        milestone: None,
        export: None,
        meta,
        change: Change::Papers(mode),
    }
}

fn with_milestone(mut step: Step, n: u32) -> Step {
    step.milestone = Some(n);
    step
}

/// The approved timeline (UTC; Berlin is UTC+2 until 25 Oct, then UTC+1).
pub fn timeline() -> Vec<Step> {
    let d = |m: u32, day: u32, h: u32, min: u32| utc(2026, m, day, h, min);
    let mut s = vec![Step {
        area: Area::Writing,
        kind: StepKind::Initial,
        title: "Create thesis",
        at: d(10, 1, 9, 12),
        words: None,
        milestone: Some(1),
        export: None,
        meta: Meta::default(),
        change: Change::Writing { progress: [0.0; 6], ch3: Ch3::Progress, chapters: false },
    }];
    // The research notes and the paper library exist before the first writing autosave.
    s.push(notes("Imported 43 research notes", d(10, 1, 9, 20), NotesMode::Base));
    s.push(papers(
        "Imported papers from BibTeX",
        d(10, 1, 9, 30),
        PapersMode::Base,
        Meta { source: Some("bibtex"), ..Default::default() },
    ));
    let early: [(&str, DateTime<Utc>, [f32; 6]); 17] = [
        ("Outlined the chapters", d(10, 1, 14, 30), [0.1, 0.1, 0.1, 0.0, 0.0, 0.0]),
        ("Drafted §1.1 Motivation", d(10, 2, 8, 50), [0.35, 0.1, 0.1, 0.0, 0.0, 0.0]),
        ("Added research questions", d(10, 3, 13, 10), [0.5, 0.1, 0.1, 0.0, 0.0, 0.0]),
        ("Revised §1.1 Motivation", d(10, 4, 16, 5), [0.6, 0.1, 0.1, 0.0, 0.0, 0.0]),
        ("Started Chapter 2: Background", d(10, 6, 9, 40), [0.6, 0.2, 0.1, 0.0, 0.0, 0.0]),
        ("Drafted §2.1 Language models", d(10, 7, 15, 20), [0.65, 0.3, 0.1, 0.0, 0.0, 0.0]),
        ("Edited Chapter 1", d(10, 8, 10, 15), [0.8, 0.3, 0.1, 0.0, 0.0, 0.0]),
        ("Drafted §2.2 Dense retrieval", d(10, 9, 17, 0), [0.8, 0.4, 0.1, 0.0, 0.0, 0.0]),
        ("Added 3 citations to Chapter 2", d(10, 10, 11, 30), [0.8, 0.45, 0.1, 0.0, 0.0, 0.0]),
        ("Drafted §1.2 Contributions", d(10, 11, 14, 45), [0.9, 0.45, 0.1, 0.0, 0.0, 0.0]),
        ("Started Chapter 4: Evaluation", d(10, 12, 9, 5), [0.9, 0.5, 0.1, 0.2, 0.0, 0.0]),
        ("Drafted §2.3 Retrieval-augmented models", d(10, 13, 16, 40), [0.9, 0.6, 0.1, 0.2, 0.0, 0.0]),
        ("Edited Chapter 2", d(10, 14, 10, 25), [0.95, 0.65, 0.1, 0.2, 0.0, 0.0]),
        ("Added Table 4.1", d(10, 14, 18, 10), [0.95, 0.65, 0.1, 0.5, 0.0, 0.0]),
        ("Revised the introduction", d(10, 15, 7, 55), [1.0, 0.65, 0.1, 0.5, 0.0, 0.0]),
        ("Started Chapter 3: Retrieval Strategies", d(10, 15, 9, 20), [1.0, 0.65, 0.3, 0.5, 0.0, 0.0]),
        ("Drafted §2.4 Knowledge in parameters", d(10, 19, 15, 35), [1.0, 0.8, 0.3, 0.5, 0.0, 0.0]),
    ];
    for (title, at, progress) in early {
        s.push(writing(title, at, progress, Ch3::Progress));
    }
    s.push(with_milestone(
        writing("Drafted §2.5", d(10, 22, 13, 50), [1.0, 0.9, 0.3, 0.5, 0.2, 0.2], Ch3::Progress),
        19,
    ));
    // ★ v19.1 Papers: the 12 Zotero imports (28 Oct 09:41 Berlin).
    s.push(Step {
        kind: StepKind::Import,
        meta: Meta {
            count: Some(IMPORTED_PAPERS as u32),
            source: Some("zotero"),
            collections: Some("Retrieval, Evaluation"),
            ..Default::default()
        },
        ..papers("Imported 12 papers from Zotero", d(10, 28, 8, 41), PapersMode::Imported, Meta::default())
    });
    // ★ v19.1 Notes (28 Oct 11:20 Berlin).
    s.push(Step {
        words: Some((96, 0)),
        ..notes("New note: Retrieval budget per query", d(10, 28, 10, 20), NotesMode::Budget)
    });
    let v20 = [1.0, 1.0, 0.4, 0.6, 0.2, 0.2];
    s.push(with_milestone(writing("Chapter 2 complete", d(10, 28, 18, 3), v20, Ch3::Progress), 20));
    s.push(Step {
        words: Some((1240, 0)),
        ..with_milestone(notes("Organised reading notes", d(11, 2, 18, 40), NotesMode::V21), 21)
    });
    // ★ v21.1 Papers: Abernathy et al. 2020 annotated (4 Nov 10:20 Berlin).
    s.push(papers(
        "Annotated Abernathy et al. 2020",
        d(11, 4, 9, 20),
        PapersMode::Abernathy,
        Meta {
            papers: vec![ANNOTATED_PAPER],
            highlights: Some(ANNOTATED_HIGHLIGHTS as u32),
            margin_notes: Some(ANNOTATED_NOTES as u32),
            notes: Some(ANNOTATED_NOTES as u32),
            ..Default::default()
        },
    ));
    // ★ v21.1 Notes (4 Nov 16:10 Berlin).
    s.push(Step {
        words: Some((212, 0)),
        ..notes("New note: Meeting with Prof. Weber", d(11, 4, 15, 10), NotesMode::Meeting)
    });
    // v22 "Sent to supervisor" carries the full planning section of chapter 3.
    let mut v22 = with_milestone(writing("Sent to supervisor", d(11, 4, 16, 45), FULL, Ch3::V22), 22);
    v22.export = Some(0);
    s.push(v22);
    // ★ v22.1 Papers: the RAG survey copy leaves the library (4 Nov 18:05 Berlin).
    s.push(Step {
        meta: Meta { papers: vec!["gao2023ragsurvey"], count: Some(1), ..Default::default() },
        ..papers("Removed 1 paper", d(11, 4, 17, 5), PapersMode::NoHalloran, Meta::default())
    });
    // ★ v22.1–v22.5 Writing: five autosaves, +240 words (05A "5 autosaves").
    let planning: [(&str, DateTime<Utc>); 5] = [
        ("Extended the retrieval planning", d(11, 4, 18, 10)),
        ("Linked the plan to the reading notes", d(11, 4, 19, 5)),
        ("Tightened the catalogue comparison", d(11, 5, 7, 42)),
        ("Moved the cost discussion forward", d(11, 5, 8, 5)),
        ("Named the two failure modes", d(11, 5, 9, 45)),
    ];
    for (i, (title, at)) in planning.into_iter().enumerate() {
        s.push(writing(title, at, FULL, Ch3::Planning(i + 1)));
    }
    // ★ v22.2 Papers: Dune and Drayton 2024 arrive (5 Nov 09:35 Berlin).
    s.push(Step {
        meta: Meta {
            papers: vec!["ballard2020twotower", "drayton2024stresstesting"],
            count: Some(2),
            ..Default::default()
        },
        ..papers("Added 2 papers", d(11, 5, 8, 35), PapersMode::AddedTwo, Meta::default())
    });
    // ★ v22.3 Papers: Tessera + 2 papers annotated (5 Nov 10:20 Berlin).
    s.push(papers(
        "Annotated Tessera + 2 papers",
        d(11, 5, 9, 20),
        PapersMode::Annotated,
        Meta {
            papers: vec!["brattle2024input", "corrigan2024segmentlevel", "garrow2023document"],
            highlights: Some(6),
            margin_notes: Some(2),
            notes: Some(2),
            ..Default::default()
        },
    ));
    s.push(Step {
        words: Some((640, 120)),
        ..with_milestone(writing("Compared Lattice-Seq with Tessera", d(11, 5, 10, 2), FULL, Ch3::V23), 23)
    });
    // ★ v23.1 Writing: 13:10 autosave, +88 words.
    s.push(Step { words: Some((88, 0)), ..writing("Edited §3.1", d(11, 5, 12, 10), FULL, Ch3::Autosave) });
    // ★ v23.1 Notes: new "Tessera critique" (13:48).
    s.push(Step {
        words: Some((186, 0)),
        ..notes("New note: Tessera critique", d(11, 5, 12, 48), NotesMode::Critique)
    });
    // ★ v23.2 Notes: three notes edited (14:12).
    s.push(Step { words: Some((24, 7)), ..notes("Edited 3 notes", d(11, 5, 13, 12), NotesMode::Edited) });
    s.push(Step {
        words: Some((412, 36)),
        ..with_milestone(writing("Drafted Table 3.1 and §3.1", d(11, 5, 13, 32), FULL, Ch3::V24), 24)
    });
    s
}

/// Europe/Berlin offset in minutes (CEST until 25 Oct 2026 01:00 UTC).
fn berlin_offset(at: DateTime<Utc>) -> i32 {
    if at < utc(2026, 10, 25, 1, 0) { 120 } else { 60 }
}

fn git_err(context: &'static str) -> impl FnOnce(git2::Error) -> AppError {
    move |e| AppError::internal(context.to_string()).with_detail(e.message().to_string())
}

/// First `share` of a chapter's paragraphs (blocks between blank lines); the import
/// line and the chapter heading always stay, so cross references still resolve.
fn truncate(text: &str, share: f32) -> String {
    if share >= 1.0 {
        return text.to_string();
    }
    let blocks: Vec<&str> = text.trim_end().split("\n\n").collect();
    let keep = ((blocks.len() as f32 * share).round() as usize).clamp(2, blocks.len());
    format!("{}\n", blocks[..keep].join("\n\n"))
}

/// Words added/removed between two snapshots: per changed `.typ` file, the change of
/// its prose word count.
fn word_delta(old: &Files, new: &Files) -> (u32, u32) {
    let count =
        |f: &Files, p: &str| f.get(p).map_or(0i64, |b| typst_tools::count_words(&String::from_utf8_lossy(b)) as i64);
    let paths: BTreeSet<&String> = old.keys().chain(new.keys()).filter(|p| p.ends_with(".typ")).collect();
    let (mut plus, mut minus) = (0i64, 0i64);
    for p in paths {
        if old.get(p) == new.get(p) {
            continue;
        }
        let d = count(new, p) - count(old, p);
        if d >= 0 { plus += d } else { minus -= d }
    }
    (plus as u32, minus as u32)
}

/// `Thesis-Files`: changed thesis sources (not library/notes), comma separated.
fn changed_files(old: &Files, new: &Files) -> Vec<String> {
    let paths: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    paths
        .into_iter()
        .filter(|p| Area::of(p) == Some(Area::Writing))
        .filter(|p| old.get(*p) != new.get(*p))
        .cloned()
        .collect()
}

fn read_tree(root: &Path) -> AppResult<Files> {
    let mut files = Files::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        for e in std::fs::read_dir(root.join(&rel))?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), ".git" | "exports" | ".thesis" | ".DS_Store") {
                continue;
            }
            let r = rel.join(&name);
            if e.file_type()?.is_dir() {
                stack.push(r);
            } else {
                files.insert(r.to_string_lossy().replace('\\', "/"), std::fs::read(e.path())?);
            }
        }
    }
    Ok(files)
}

/// The 12 Zotero imports: uncited Retrieval/Evaluation papers outside the design's
/// named ones, by key.
pub fn imported_keys(lib: &DemoLibrary, working: &Files) -> Vec<String> {
    let cited = cited_keys(
        working.iter().filter(|(p, _)| p.ends_with(".typ")).map(|(_, b)| std::str::from_utf8(b).unwrap_or("")),
    );
    let named = [
        "dagnino2023fewshot",
        "dahlgren2020tokenlevel",
        "cresswell2022conditioning",
        "drayton2024stresstesting",
        UNCOMMITTED_PAPER,
    ];
    let mut keys: Vec<String> = lib
        .papers
        .iter()
        .filter(|p| !cited.contains(&p.citekey) && !named.contains(&p.citekey.as_str()))
        .filter(|p| p.collections.iter().any(|c| c == "retrieval" || c == "evaluation"))
        .map(|p| p.citekey.clone())
        .collect();
    keys.sort();
    keys.truncate(IMPORTED_PAPERS);
    assert_eq!(keys.len(), IMPORTED_PAPERS, "not enough uncited papers for the import commit");
    keys
}

/// Abernathy before "Annotated Abernathy et al. 2020": without the 14 newest highlights
/// (3 of them with a note).
pub fn lewis_before(lewis: &PaperFile) -> PaperFile {
    let mut order: Vec<usize> = (0..lewis.highlights.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(lewis.highlights[i].created));
    let has_note = |i: usize| lewis.highlights[i].note.as_deref().is_some_and(|n| !n.trim().is_empty());
    let with: Vec<usize> = order.iter().copied().filter(|&i| has_note(i)).take(ANNOTATED_NOTES).collect();
    let without: Vec<usize> =
        order.iter().copied().filter(|&i| !has_note(i)).take(ANNOTATED_HIGHLIGHTS - ANNOTATED_NOTES).collect();
    let drop: BTreeSet<usize> = with.into_iter().chain(without).collect();
    assert_eq!(drop.len(), ANNOTATED_HIGHLIGHTS, "Abernathy needs 14 highlights (3 with notes) to annotate");
    let mut before = lewis.clone();
    before.highlights =
        lewis.highlights.iter().enumerate().filter(|(i, _)| !drop.contains(i)).map(|(_, h)| h.clone()).collect();
    before
}

/// `@key` references in Typst sources (labels included; only paper keys matter).
fn cited_keys<'a>(texts: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for t in texts {
        for (i, _) in t.match_indices('@') {
            let key: String = t[i + 1..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
                .collect();
            let key = key.trim_end_matches('.');
            if !key.is_empty() {
                keys.insert(key.to_string());
            }
        }
    }
    keys
}

#[derive(Debug, Clone)]
struct State {
    progress: [f32; 6],
    ch3: Ch3,
    notes: NotesMode,
    papers: PapersMode,
    chapters_present: bool,
    notes_present: bool,
    papers_present: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            progress: [0.0; 6],
            ch3: Ch3::Progress,
            notes: NotesMode::Base,
            papers: PapersMode::Base,
            chapters_present: false,
            notes_present: false,
            papers_present: false,
        }
    }
}

impl State {
    fn apply(&mut self, change: Change) {
        match change {
            Change::Writing { progress, ch3, chapters } => {
                self.progress = progress;
                self.ch3 = ch3;
                self.chapters_present |= chapters;
            }
            Change::Notes(mode) => {
                self.notes = mode;
                self.notes_present = true;
            }
            Change::Papers(mode) => {
                self.papers = mode;
                self.papers_present = true;
            }
        }
    }
}

struct Builder<'a> {
    working: &'a Files,
    lib: &'a DemoLibrary,
    imported: Vec<String>,
    lewis_before: Vec<u8>,
    gao_hist: PaperFile,
    selfrag_before: PaperFile,
    lost_before: PaperFile,
    replug_before: PaperFile,
}

impl Builder<'_> {
    fn snapshot(&self, state: &State) -> Files {
        let mut files = Files::new();
        // Thesis sources.
        for (p, b) in self.working {
            if Area::of(p) != Some(Area::Writing) {
                continue;
            }
            if !state.chapters_present && p.starts_with("chapters/") {
                continue;
            }
            let text = String::from_utf8_lossy(b);
            let contents = if p == CHAPTER3 {
                match state.ch3 {
                    Ch3::Progress => truncate(&chapter3_v22(&text), state.progress[2]),
                    Ch3::V22 => chapter3_v22(&text),
                    Ch3::Planning(n) => chapter3_planning(&text, n),
                    Ch3::Autosave => chapter3_autosave(&text),
                    Ch3::V23 => chapter3_v23(&text),
                    Ch3::V24 => chapter3_v24(&text),
                }
            } else if let Some(name) = p.strip_prefix("chapters/") {
                let n: usize = name[..2].parse().unwrap_or(1);
                truncate(&text, state.progress[n.saturating_sub(1).min(5)])
            } else {
                text.to_string()
            };
            files.insert(p.clone(), contents.into_bytes());
        }
        if state.notes_present {
            for (p, b) in notes_snapshot(self.working, state.notes) {
                files.insert(p, b);
            }
        }
        if state.papers_present {
            for (p, b) in self.papers_snapshot(state.papers) {
                files.insert(p, b);
            }
        }
        files
    }

    fn papers_snapshot(&self, mode: PapersMode) -> Files {
        let mut files = Files::new();
        let mut papers: Vec<PaperFile> = self
            .lib
            .papers
            .iter()
            .filter(|p| p.citekey != UNCOMMITTED_PAPER)
            .filter(|p| !FUTURE_PAPERS.contains(&p.citekey.as_str()) || mode.added_two())
            .filter(|p| !self.imported.contains(&p.citekey) || mode.imported())
            .cloned()
            .collect();
        if mode.gao() {
            papers.push(self.gao_hist.clone());
        }
        for p in &papers {
            let rel = PaperFile::rel_path(&p.citekey);
            let bytes = if p.citekey == ANNOTATED_PAPER && mode < PapersMode::Abernathy {
                self.lewis_before.clone()
            } else if p.citekey == "corrigan2024segmentlevel" && !mode.annotated() {
                self.selfrag_before.to_toml().into_bytes()
            } else if p.citekey == "brattle2024input" && !mode.annotated() {
                self.lost_before.to_toml().into_bytes()
            } else if p.citekey == "garrow2023document" && !mode.annotated() {
                self.replug_before.to_toml().into_bytes()
            } else {
                self.working.get(&rel).cloned().unwrap_or_else(|| p.to_toml().into_bytes())
            };
            files.insert(rel, bytes);
        }
        // The chapters cite it before it joins the library: its entry is in refs.bib from the
        // start, so every version compiles.
        if !mode.added_two() {
            papers.extend(self.lib.papers.iter().filter(|p| p.citekey == CITED_EARLY).cloned());
        }
        files.insert("refs.bib".into(), bib::render(&papers, &self.lib.foreign_bib).into_bytes());
        files
    }
}

fn message(step: &Step, words: (u32, u32), files: &[String]) -> String {
    if step.kind == StepKind::Initial {
        return vcs::INITIAL_MESSAGE.to_string();
    }
    let mut t = vcs::trailers::Trailers {
        kind: Some(if step.kind == StepKind::Import { vcs::Kind::Import } else { vcs::Kind::Autosave }),
        area: Some(step.area),
        words: Some(words),
        papers: step.meta.papers.iter().map(|p| (*p).to_string()).collect(),
        highlights: step.meta.highlights,
        margin_notes: step.meta.margin_notes,
        notes: step.meta.notes,
        count: step.meta.count,
        source: step.meta.source.map(str::to_string),
        ..Default::default()
    };
    if let Some(c) = step.meta.collections {
        t.extra.push(("Thesis-Collections".into(), c.into()));
    }
    if step.area == Area::Writing {
        t.files = files.to_vec();
    }
    let title = format!("{}: {}", step.area.label(), step.title);
    vcs::trailers::format(&title, None, &t)
}

/// Write `files` as a tree (blobs cached by content).
fn write_tree(repo: &Repository, files: &Files, blobs: &mut HashMap<[u8; 32], Oid>) -> AppResult<Oid> {
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    index.clear().map_err(git_err("Could not clear the git index"))?;
    for (path, bytes) in files {
        let key: [u8; 32] = Sha256::digest(bytes).into();
        let id = match blobs.get(&key) {
            Some(id) => *id,
            None => {
                let id = repo.blob(bytes).map_err(git_err("Could not write a git blob"))?;
                blobs.insert(key, id);
                id
            }
        };
        let t = IndexTime::new(0, 0);
        index
            .add(&IndexEntry {
                ctime: t,
                mtime: t,
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: bytes.len() as u32,
                id,
                flags: path.len().min(0xfff) as u16,
                flags_extended: 0,
                path: path.as_bytes().to_vec(),
            })
            .map_err(git_err("Could not stage a file"))?;
    }
    index.write_tree().map_err(git_err("Could not write the git tree"))
}

fn sig(at: DateTime<Utc>) -> AppResult<Signature<'static>> {
    Signature::new("Lena Hoffmann", &author_email(), &Time::new(at.timestamp(), berlin_offset(at)))
        .map_err(git_err("Invalid commit author"))
}

fn tag_milestone(repo: &Repository, id: Oid, step: &Step) -> AppResult<()> {
    let n = step.milestone.expect("milestone number");
    let mut trailers = vcs::trailers::Trailers::default();
    if let Some(i) = step.export {
        let (file, _, _, pages, ..) = crate::PRIOR_EXPORTS[i];
        let pdf = std::fs::read(repo.workdir().unwrap_or(Path::new(".")).join("exports").join(file))?;
        let sha: String = Sha256::digest(&pdf).iter().map(|b| format!("{b:02x}")).collect();
        trailers.export = Some(format!("exports/{file}"));
        trailers.export_sha = Some(sha);
        trailers.export_pages = pages;
    }
    let msg = vcs::trailers::format(step.title, None, &trailers);
    let obj = repo.find_object(id, None).map_err(git_err("Could not read a commit"))?;
    repo.tag(&vcs::milestone::milestone_tag(n), &obj, &sig(step.at)?, &msg, false)
        .map(|_| ())
        .map_err(git_err("Could not tag a milestone"))
}

/// Build the history in `root` (already holding the 03A working tree and a
/// `.gitignore`), then push it to `<demo root>/remote.git` as `origin`.
pub fn build(root: &Path, lib: &DemoLibrary, remote: Option<&Path>) -> AppResult<()> {
    let working = read_tree(root)?;
    let lewis = lib.paper(ANNOTATED_PAPER).expect("Abernathy et al. 2020 in the demo library");
    let selfrag = lib.paper("corrigan2024segmentlevel").expect("Tessera in the demo library");
    let lost = lib.paper("brattle2024input").expect("Lost in the Middle in the demo library");
    let replug = lib.paper("garrow2023document").expect("Sentinel in the demo library");
    let gao = lib.paper(REMOVED_PAPER).expect("the RAG survey in the demo library");
    let mut gao_hist = gao.clone();
    gao_hist.citekey = "gao2023ragsurvey".into();
    let builder = Builder {
        working: &working,
        lib,
        imported: imported_keys(lib, &working),
        lewis_before: lewis_before(lewis).to_toml().into_bytes(),
        gao_hist,
        selfrag_before: crate::research::masters::selfrag_before(selfrag),
        lost_before: crate::research::masters::lost_before(lost),
        replug_before: crate::research::masters::replug_before(replug),
    };
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(vcs::DEFAULT_BRANCH).map_err(git_err("Could not create the git repository"))?;
    let repo = Repository::init_opts(root, &opts).map_err(git_err("Could not create the git repository"))?;
    vcs::configure(&repo).map_err(git_err("Could not write git config"))?;
    let mut blobs = HashMap::new();
    let mut parent: Option<Oid> = None;
    let mut prev = Files::new();
    let mut state = State::default();
    let mut tree = None;
    for step in timeline() {
        state.apply(step.change);
        let files = builder.snapshot(&state);
        let words = step.words.unwrap_or_else(|| word_delta(&prev, &files));
        let msg = message(&step, words, &changed_files(&prev, &files));
        let tree_id = write_tree(&repo, &files, &mut blobs)?;
        let t = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
        let s = sig(step.at)?;
        let parents: Vec<git2::Commit> = parent
            .iter()
            .map(|p| repo.find_commit(*p))
            .collect::<Result<_, _>>()
            .map_err(git_err("Could not read a commit"))?;
        let parent_refs: Vec<&git2::Commit> = parents.iter().collect();
        let id = repo.commit(Some("HEAD"), &s, &s, &msg, &t, &parent_refs).map_err(git_err("Could not commit"))?;
        if step.milestone.is_some() {
            tag_milestone(&repo, id, &step)?;
        }
        parent = Some(id);
        prev = files;
        tree = Some(tree_id);
    }
    // The index matches v24, so the 03A working copy shows up as uncommitted changes.
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    index
        .read_tree(&repo.find_tree(tree.unwrap()).map_err(git_err("Could not read the git tree"))?)
        .map_err(git_err("Could not reset the git index"))?;
    index.write().map_err(git_err("Could not write the git index"))?;
    drop(index);
    drop(repo);
    if let Some(remote) = remote {
        if remote.exists() {
            std::fs::remove_dir_all(remote)?;
        }
        Repository::init_bare(remote).map_err(git_err("Could not create the demo remote"))?;
        vcs::set_remote(root, &remote.display().to_string())?;
        vcs::push(root, None)?;
        write_backup_memory(root)?;
    }
    Ok(())
}

/// Fill `app.db`'s `history` cache so History paints without walking git.
pub fn cache_history(root: &Path, store: &Store, project_id: ProjectId) -> AppResult<usize> {
    let repo = Repository::open(root).map_err(git_err("Could not open the demo project"))?;
    let mut milestone_by_commit: HashMap<String, u32> =
        vcs::milestones(root)?.into_iter().filter_map(|m| m.version.map(|v| (m.commit, v))).collect();
    let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
    walk.push_head().map_err(git_err("Could not read the history"))?;
    let mut rows = Vec::new();
    for id in walk.flatten() {
        let c = repo.find_commit(id).map_err(git_err("Could not read a version"))?;
        let e = vcs::history::entry(&repo, &c)?;
        let area = e.trailers.area.or_else(|| e.areas().first().copied()).unwrap_or(Area::Writing);
        let cached = serde_json::json!({
            "id": e.id,
            "parents": e.parents,
            "message": vcs::trailers::format(&e.title, Some(&e.body), &e.trailers),
            "time": e.time,
            "author": e.author,
            "files": e.files,
            "words": [e.words.added, e.words.removed],
        });
        rows.push(store::history::HistoryRow {
            project_id: project_id.to_string(),
            commit_id: e.id.clone(),
            area: area.key().into(),
            kind: e.kind.as_str().into(),
            version: milestone_by_commit.remove(&e.id).or(e.trailers.version),
            time: e.time.to_rfc3339(),
            title: e.title.clone(),
            data_json: cached.to_string(),
        });
    }
    let n = rows.len();
    store.history_put(rows)?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MASTERS_THESIS_FILES, masters_thesis_root, seed};
    use chrono::Duration;
    use git2::{Sort, StatusOptions};

    fn seeded() -> (tempfile::TempDir, tw_core::Paths, Store) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = Store::open(&paths.db()).unwrap();
        seed(&paths, &store).unwrap();
        (tmp, paths, store)
    }

    fn commit_ids(root: &Path) -> Vec<Oid> {
        let repo = Repository::open(root).unwrap();
        let mut walk = repo.revwalk().unwrap();
        walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME).unwrap();
        walk.push_head().unwrap();
        walk.flatten().collect()
    }

    fn id_with_title(repo: &Repository, title: &str) -> Oid {
        let mut walk = repo.revwalk().unwrap();
        walk.push_head().unwrap();
        walk.flatten()
            .find(|id| {
                let m = vcs::trailers::parse(repo.find_commit(*id).unwrap().message().unwrap_or_default());
                m.title == title
            })
            .unwrap_or_else(|| panic!("commit {title:?} missing"))
    }

    fn touched(repo: &Repository, c: &git2::Commit<'_>) -> Vec<String> {
        let parent = c.parent(0).ok().and_then(|p| p.tree().ok());
        let diff = repo.diff_tree_to_tree(parent.as_ref(), Some(&c.tree().unwrap()), None).unwrap();
        let mut paths: Vec<String> = diff
            .deltas()
            .filter_map(|d| {
                d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().to_string())
            })
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }

    fn label_rows(paths: &tw_core::Paths, area: Area) -> Vec<(String, String, String)> {
        let root = masters_thesis_root(paths);
        let labels = vcs::labels(&root, area).unwrap();
        let page = vcs::log(&root, &vcs::LogQuery { start: None, limit: 200, area: Some(area) }, &|_| None).unwrap();
        page.entries
            .iter()
            .filter_map(|e| {
                let label = labels.get(&e.id)?;
                let mut title = e.title.as_str();
                for prefix in ["Writing: ", "Notes: ", "Papers: "] {
                    if let Some(rest) = title.strip_prefix(prefix) {
                        title = rest;
                        break;
                    }
                }
                let t = e.time + Duration::minutes(berlin_offset(e.time) as i64);
                Some((label.clone(), title.to_string(), t.format("%d %b %H:%M").to_string()))
            })
            .filter(|(label, ..)| {
                label
                    .trim_start_matches('v')
                    .split('.')
                    .next()
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| n >= 19)
            })
            .collect()
    }

    #[test]
    fn chapter3_variants_reproduce_the_05a_diff() {
        let working = MASTERS_THESIS_FILES.iter().find(|(p, _)| *p == CHAPTER3).unwrap().1;
        let v24 = chapter3_v24(working);
        let v23 = chapter3_v23(working);
        // 05A: "how often" → "the granularity at which", "+ and condition … evidence".
        assert!(v24.contains("differ in the granularity at which\nthey consult"));
        assert!(v24.contains("once per query\nand condition the whole generation on that evidence, while later"));
        assert!(v23.contains("differ in how often\nthey consult"));
        assert!(v23.contains("once per query,\nwhile later work"));
        // Table 3.1 is new in v24.
        assert!(v24.contains("<tab:granularity>") && !v23.contains("<tab:granularity>"));
        // "+ Tessera [2] decides … receives." "− This is discussed further below."
        assert!(v24.contains(
            "@corrigan2024segmentlevel\ndecides per segment whether to retrieve at all and critiques\nthe passages it receives."
        ));
        assert!(
            v23.contains("@abernathy2020selecting, This is discussed further below.")
                && !v24.contains("discussed further")
        );
        // Two citations added (Tessera in §3.1, Sentinel in §3.2).
        let cites = |t: &str| typst_tools::scan_citations(t).len();
        assert_eq!(cites(&v24), cites(&v23) + 2);
        for t in [&v24, &v23, &chapter3_v22(working), &chapter3_autosave(working)] {
            assert!(typst_syntax::parse(t).errors_and_warnings().0.is_empty(), "{t}");
        }
    }

    #[test]
    fn chapter3_word_deltas_match_the_05a_rows() {
        let working = MASTERS_THESIS_FILES.iter().find(|(p, _)| *p == CHAPTER3).unwrap().1;
        let (v22, v23, auto, v24) =
            (chapter3_v22(working), chapter3_v23(working), chapter3_autosave(working), chapter3_v24(working));
        let delta = |a: &str, b: &str| typst_tools::summarize::word_delta(a, b);
        assert_eq!(delta(&v22, &v23), (640, 120), "v23 row");
        assert_eq!(delta(&v23, &auto), (88, 0), "13:10 autosave row");
        assert_eq!(delta(&v23, &v24), (412, 36), "v24 row / 05A compare");
        let stats = typst_tools::summarize::file_stats(CHAPTER3, Some(&v23), Some(&v24));
        assert_eq!((stats.tables_added, stats.citations_added), (1, 2));
        // 05A "Change 1 of 4": one number per changed block (the granularity
        // paragraph, the new table, the Lattice-Seq sentence, the §3.2 rewrite).
        let m = typst_tools::diffmark::mark(&v23, &v24, 1);
        assert_eq!(m.changes.len(), 4, "{:?}", m.changes);
    }

    #[test]
    fn planning_autosaves_add_240_words() {
        let working = MASTERS_THESIS_FILES.iter().find(|(p, _)| *p == CHAPTER3).unwrap().1;
        let mut total = 0;
        for n in 1..=5 {
            let (a, b) = (chapter3_planning(working, n - 1), chapter3_planning(working, n));
            total += typst_tools::summarize::word_delta(&a, &b).0;
        }
        assert_eq!(total, 240, "five v22.1–v22.5 autosaves add +240 words");
    }

    #[test]
    fn seeds_a_real_sync_conflict_for_05d() {
        let (_tmp, paths, _store) = seeded();
        seed_sync_conflict(&paths).unwrap();
        let root = masters_thesis_root(&paths);
        let state = vcs::sync::load_state(&root).expect(".thesis/sync.json");
        assert_eq!(state.open_files().len(), 1);
        assert_eq!(state.files[0].path, CHAPTER3);
        let hunks = vcs::sync::conflict_hunks(&root, CHAPTER3).unwrap();
        assert_eq!(hunks.len(), 1);
        assert!(hunks[0].ours.contains("decides per segment"));
        assert!(hunks[0].theirs.contains("retrieves"));
        assert!(!vcs::sync::load_state(&root).unwrap().ours.is_empty());
    }

    #[test]
    fn every_commit_touches_exactly_one_area_and_never_a_pdf() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let all = commit_ids(&root);
        assert!(all.len() > 40);
        for id in all {
            let c = repo.find_commit(id).unwrap();
            let files = touched(&repo, &c);
            assert!(!files.is_empty(), "empty commit {}", c.summary().ok().flatten().unwrap_or_default());
            let areas: BTreeSet<Area> = files.iter().filter_map(|p| Area::of(p)).collect();
            assert_eq!(
                areas.len(),
                1,
                "{} touches {areas:?}: {files:?}",
                c.summary().ok().flatten().unwrap_or_default()
            );
            assert!(files.iter().all(|p| !p.starts_with("library/pdf/")), "PDF committed: {files:?}");
        }
    }

    #[test]
    fn labels_match_the_approved_timelines() {
        let (_tmp, paths, _store) = seeded();
        let writing = label_rows(&paths, Area::Writing);
        let rows: Vec<(String, String, String)> = writing.iter().take(12).cloned().collect();
        assert_eq!(
            rows,
            vec![
                ("v24".into(), "Drafted Table 3.1 and §3.1".into(), "05 Nov 14:32".into()),
                ("v23.1".into(), "Edited §3.1".into(), "05 Nov 13:10".into()),
                ("v23".into(), "Compared Lattice-Seq with Tessera".into(), "05 Nov 11:02".into()),
                ("v22.5".into(), "Named the two failure modes".into(), "05 Nov 10:45".into()),
                ("v22.4".into(), "Moved the cost discussion forward".into(), "05 Nov 09:05".into()),
                ("v22.3".into(), "Tightened the catalogue comparison".into(), "05 Nov 08:42".into()),
                ("v22.2".into(), "Linked the plan to the reading notes".into(), "04 Nov 20:05".into()),
                ("v22.1".into(), "Extended the retrieval planning".into(), "04 Nov 19:10".into()),
                ("v22".into(), "Sent to supervisor".into(), "04 Nov 17:45".into()),
                ("v21".into(), "Organised reading notes".into(), "02 Nov 19:40".into()),
                ("v20".into(), "Chapter 2 complete".into(), "28 Oct 19:03".into()),
                ("v19".into(), "Drafted §2.5".into(), "22 Oct 15:50".into()),
            ]
        );
        let notes = label_rows(&paths, Area::Notes);
        assert_eq!(
            notes.iter().take(10).map(|(l, t, ..)| (l.as_str(), t.as_str())).collect::<Vec<_>>(),
            vec![
                ("v24", "Drafted Table 3.1 and §3.1"),
                ("v23.2", "Edited 3 notes"),
                ("v23.1", "New note: Tessera critique"),
                ("v23", "Compared Lattice-Seq with Tessera"),
                ("v22", "Sent to supervisor"),
                ("v21.1", "New note: Meeting with Prof. Weber"),
                ("v21", "Organised reading notes"),
                ("v20", "Chapter 2 complete"),
                ("v19.1", "New note: Retrieval budget per query"),
                ("v19", "Drafted §2.5"),
            ]
        );
        let papers = label_rows(&paths, Area::Papers);
        assert_eq!(
            papers.iter().take(11).map(|(l, t, ..)| (l.as_str(), t.as_str())).collect::<Vec<_>>(),
            vec![
                ("v24", "Drafted Table 3.1 and §3.1"),
                ("v23", "Compared Lattice-Seq with Tessera"),
                ("v22.3", "Annotated Tessera + 2 papers"),
                ("v22.2", "Added 2 papers"),
                ("v22.1", "Removed 1 paper"),
                ("v22", "Sent to supervisor"),
                ("v21.1", "Annotated Abernathy et al. 2020"),
                ("v21", "Organised reading notes"),
                ("v20", "Chapter 2 complete"),
                ("v19.1", "Imported 12 papers from Zotero"),
                ("v19", "Drafted §2.5"),
            ]
        );
    }

    #[test]
    fn milestone_tags_and_remote_match_the_approved_timeline() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let milestones = vcs::milestones(&root).unwrap();
        let mut versions: Vec<u32> = milestones.iter().filter_map(|m| m.version).collect();
        versions.sort();
        assert_eq!(versions, vec![1, 19, 20, 21, 22, 23, 24]);
        let v22 = milestones.iter().find(|m| m.version == Some(22)).unwrap();
        assert_eq!(v22.title, "Sent to supervisor");
        assert_eq!(v22.export_pages, Some(38));
        assert_eq!(v22.export.as_deref(), Some("exports/Thesis_v22_review.pdf"));
        let v20 = milestones.iter().find(|m| m.version == Some(20)).unwrap();
        assert!(v20.export.is_none(), "05A shows no PDF pill at v20");
        assert_eq!(v22.commit, id_with_title(&repo, "Writing: Sent to supervisor").to_string());
        assert_eq!(
            milestones.iter().find(|m| m.version == Some(1)).unwrap().commit,
            id_with_title(&repo, "Create thesis").to_string()
        );

        // The bare fake GitHub has main + every milestone tag.
        let remote = paths.data.parent().unwrap().join(REMOTE_DIR);
        let bare = Repository::open_bare(&remote).unwrap();
        assert_eq!(bare.refname_to_id("refs/heads/main").unwrap(), repo.refname_to_id("refs/heads/main").unwrap());
        let tags: Vec<String> =
            bare.tag_names(Some("milestone/*")).unwrap().iter().flatten().map(str::to_string).collect();
        assert_eq!(tags.len(), 7, "{tags:?}");
        assert_eq!(
            repo.refname_to_id("refs/remotes/origin/main").unwrap(),
            repo.refname_to_id("refs/heads/main").unwrap()
        );
    }

    #[test]
    fn v23_to_v24_writing_compare_is_05a() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let v23 = vcs::resolve_area(&root, Area::Writing, "v23").unwrap();
        let v24 = vcs::resolve_area(&root, Area::Writing, "v24").unwrap();
        let old = vcs::file_at(&root, &v23, CHAPTER3).unwrap().unwrap();
        let new = vcs::file_at(&root, &v24, CHAPTER3).unwrap().unwrap();
        assert_eq!(typst_tools::summarize::word_delta(&old, &new), (412, 36));
        let stats = typst_tools::summarize::file_stats(CHAPTER3, Some(&old), Some(&new));
        assert_eq!((stats.tables_added, stats.citations_added), (1, 2));
        assert_eq!(typst_tools::diffmark::mark(&old, &new, 1).changes.len(), 4);

        // The five v22.1–v22.5 autosaves add up to 240 words.
        let labels = vcs::labels(&root, Area::Writing).unwrap();
        let page =
            vcs::log(&root, &vcs::LogQuery { start: None, limit: 200, area: Some(Area::Writing) }, &|_| None).unwrap();
        let total: u32 = page
            .entries
            .iter()
            .filter(|e| labels.get(&e.id).is_some_and(|l| (1..=5).any(|k| l == &format!("v22.{k}"))))
            .map(|e| e.words.added)
            .sum();
        assert_eq!(total, 240);
    }

    #[test]
    fn notes_compare_v23_1_to_v23_2_lists_three_notes() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let base = vcs::resolve_area(&root, Area::Notes, "v23.1").unwrap();
        let target = vcs::resolve_area(&root, Area::Notes, "v23.2").unwrap();
        let (b, t) = (
            repo.find_commit(Oid::from_str(&base).unwrap()).unwrap().tree().unwrap(),
            repo.find_commit(Oid::from_str(&target).unwrap()).unwrap().tree().unwrap(),
        );
        let diff = repo.diff_tree_to_tree(Some(&b), Some(&t), None).unwrap();
        let mut changed: Vec<(String, &'static str)> = diff
            .deltas()
            .filter_map(|d| {
                d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().to_string())
            })
            .filter(|p| p.starts_with("notes/"))
            .map(|path| {
                let before = vcs::file_at(&root, &base, &path).unwrap();
                let after = vcs::file_at(&root, &target, &path).unwrap();
                let title = after
                    .as_deref()
                    .or(before.as_deref())
                    .and_then(|text| notes::NoteFile::parse(text).ok())
                    .map(|n| n.meta.title)
                    .unwrap_or_default();
                let status = match (before, after) {
                    (None, Some(_)) => "new",
                    (Some(_), None) => "deleted",
                    _ => "edited",
                };
                (title, status)
            })
            .collect();
        changed.sort();
        assert_eq!(
            changed,
            vec![
                ("First outline for Chapter 3".into(), "deleted"),
                ("Sequence vs. token retrieval".into(), "edited"),
                ("Tessera reflection tokens".into(), "new"),
            ]
        );
    }

    #[test]
    fn papers_compare_v22_2_to_v22_3_lists_self_rag_plus_two() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let base = vcs::resolve_area(&root, Area::Papers, "v22.2").unwrap();
        let target = vcs::resolve_area(&root, Area::Papers, "v22.3").unwrap();
        let (b, t) = (
            repo.find_commit(Oid::from_str(&base).unwrap()).unwrap().tree().unwrap(),
            repo.find_commit(Oid::from_str(&target).unwrap()).unwrap().tree().unwrap(),
        );
        let diff = repo.diff_tree_to_tree(Some(&b), Some(&t), None).unwrap();
        let mut keys: Vec<String> = diff
            .deltas()
            .filter_map(|d| {
                d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().to_string())
            })
            .filter(|p| p.starts_with("library/papers/") && p.ends_with(".toml"))
            .map(|p| p.rsplit('/').next().unwrap().trim_end_matches(".toml").to_string())
            .collect();
        keys.sort();
        assert_eq!(keys, vec!["brattle2024input", "corrigan2024segmentlevel", "garrow2023document"]);

        let before = vcs::file_at(&root, &base, "library/papers/corrigan2024segmentlevel.toml").unwrap().unwrap();
        let after = vcs::file_at(&root, &target, "library/papers/corrigan2024segmentlevel.toml").unwrap().unwrap();
        let (bp, tp) = (PaperFile::parse(&before).unwrap(), PaperFile::parse(&after).unwrap());
        let bh: HashMap<&str, &library::Highlight> = bp.highlights.iter().map(|h| (h.id.as_str(), h)).collect();
        let th: HashMap<&str, &library::Highlight> = tp.highlights.iter().map(|h| (h.id.as_str(), h)).collect();
        let added = th.keys().filter(|id| !bh.contains_key(*id)).count();
        let removed = bh.keys().filter(|id| !th.contains_key(*id)).count();
        let edited =
            bh.iter().filter(|(id, a)| th.get(*id).is_some_and(|b| a.text != b.text || a.note != b.note)).count();
        assert_eq!((added, removed, edited), (1, 1, 1));
        let notes_added = tp
            .highlights
            .iter()
            .filter(|h| h.note.is_some() && !bh.get(h.id.as_str()).is_some_and(|a| a.note.is_some()))
            .count();
        assert_eq!(notes_added, 2);
    }

    #[test]
    fn history_cache_paints_from_app_db() {
        let (_tmp, paths, store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let mut walk = repo.revwalk().unwrap();
        walk.push_head().unwrap();
        let count = walk.count();
        let id: ProjectId = crate::MASTERS_THESIS_ID.parse().unwrap();
        let rows = store.history_all(&id.to_string()).unwrap();
        assert_eq!(rows.len(), count);
        assert!(rows.iter().any(|r| r.area == "writing"));
        assert_eq!(store.history_max_version(&id.to_string()).unwrap(), Some(24));
        let row = rows.iter().find(|r| r.title == "Writing: Drafted Table 3.1 and §3.1").unwrap();
        assert_eq!(row.area, "writing");
        assert!(row.data_json.contains("\"message\""), "{}", row.data_json);
    }

    #[test]
    fn demo_working_tree_is_ahead_of_v24_only_in_writing_and_toolwright() {
        let (_tmp, paths, _store) = seeded();
        let root = masters_thesis_root(&paths);
        let repo = Repository::open(&root).unwrap();
        let mut opts = StatusOptions::new();
        opts.include_untracked(true).recurse_untracked_dirs(true);
        let mut changed: Vec<String> =
            repo.statuses(Some(&mut opts)).unwrap().iter().map(|s| s.path().unwrap().to_string()).collect();
        changed.sort();
        assert_eq!(
            changed.iter().filter(|p| !p.starts_with("library/pdf/")).collect::<Vec<_>>(),
            vec![CHAPTER3, "library/papers/dunsmore2023external.toml", "refs.bib"]
        );
    }
}
