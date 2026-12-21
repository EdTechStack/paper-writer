//! The Master's thesis library: 128 papers, 1,412 highlights, collections
//! Retrieval 34 · Evaluation 21 · Related Work 52 · To Read 17 (queue), reading
//! states of 01D, citation health of 08A, the abernathy2020selecting pages of 02A/02B.

use std::collections::BTreeMap;

use chrono::Duration;
use library::{HighlightColor, PaperFile, Question, ReadingState, Relevance};
use notes::PaperNote;
use tw_core::project::{CollectionDef, CollectionSpecial};

use super::notes::{CH3, anchor};
use super::pdf::{Block, Page, Run};
use super::{
    DemoLibrary, HlSpec, PaperPlan, build_paper, catalog, default_plan, generated_highlights, reading, text, ulid_at,
    utc,
};

pub const PAPERS: usize = 128;
pub const HIGHLIGHTS: usize = 1412;
pub const NOTES: usize = 46;

pub const RETRIEVAL: &[&str] = &[
    "abernathy2020selecting",
    "dunsmore2023external",
    "ballard2020twotower",
    "bellweather2020hidden",
    "corrigan2024segmentlevel",
    "cresswell2022conditioning",
    "dagnino2023fewshot",
    "dahlgren2020tokenlevel",
    "everhart2023lookahead",
    "hargrove2021evidence",
    "grimshaw2023budgeted",
    "hollister2022selecting",
    "ingleby2020study",
    "larkspur2017passage",
    "lindqvist2019selecting",
    "northcott2023does",
    "tregarth2022rethinking",
    "thornbury2021passage",
    "underhill2021routing",
    "ulverston2021evidence",
    "delgado2024supporting",
    "duarte2024table",
    "engel2023learning",
    "eriksen2024maintaining",
    "hansen2024learning",
    "ibrahim2024learning",
    "vargas2024budgeted",
    "wagner2022does",
    "zielinski2023retrieved",
    "ashcombe2021learning",
    "abernathy2021query",
    "bellweather2021learning",
    "corrigan2022query",
    "drayton2023maintaining",
];
pub const EVALUATION: &[&str] = &[
    "drayton2024stresstesting",
    "brattle2024input",
    "fairbanks2023stored",
    "falkner2021crossdomain",
    "jessup2019maintaining",
    "kestrel2017uncertainty",
    "kirkland2018sharded",
    "marlow2021study",
    "merriweather2018supporting",
    "nakamura2022caches",
    "netherby2023does",
    "avelar2023provenance",
    "bianchi2024scoring",
    "chaudhry2024learning",
    "whitlock2023routing",
    "kovacs2023study",
    "sato2023routing",
    "halloran2022shard",
    "everhart2024study",
    "elmsley2024passage",
    "iversen2023compressing",
];
pub const RELATED_WORK_COUNT: usize = 52;

/// Reading › Up next, in order (01D shows the first five).
pub const QUEUE: &[&str] = &[
    "dunsmore2023external",
    "dagnino2023fewshot",
    "dahlgren2020tokenlevel",
    "cresswell2022conditioning",
    "drayton2024stresstesting",
    "elmsley2024grounded",
    "drayton2023maintaining",
    "eriksen2024maintaining",
    "cresswell2024shard",
    "fairbanks2024learning",
    "rossi2024rethinking",
    "dunsmore2024provenance",
    "chaudhry2024learning",
    "elmsley2024passage",
    "mensah2023learning",
    "ferraro2023budgeted",
    "engel2023learning",
];

/// Keys the manuscript cites (64; checked against the chapter files in tests).
pub const CITED: &[&str] = &[
    // chapters 1-3 (Issues 1/2) and brattle2024input (ch 4)
    "abernathy2020selecting",
    "bellweather2020hidden",
    "corrigan2024segmentlevel",
    "ballard2020twotower",
    "hargrove2021evidence",
    "cresswell2022conditioning",
    "everhart2023lookahead",
    "fairbanks2023stored",
    "falkner2021crossdomain",
    "fenwick2009weighted",
    "ashcombe2017layered",
    "ferraro2020selecting",
    "galloway2019cache",
    "garrow2023document",
    "grimshaw2023budgeted",
    "halloran2023budgeted",
    "brattle2024input",
    // chapter 2 (background)
    "iversen2019rethinking",
    "jarvis2020learning",
    "horvat2020study",
    "esposito2020indexes",
    "fontaine2022longdocument",
    "quarles2023verifying",
    "prescott2022routing",
    "jovanovic2020evidence",
    "kowalski2020multilingual",
    "novak2023study",
    "laurent2022selecting",
    "moreau2021passage",
    "larkspur2017passage",
    "lindqvist2019selecting",
    "hollister2022selecting",
    "tregarth2022rethinking",
    "thornbury2021passage",
    "underhill2021routing",
    "ulverston2021evidence",
    "yardley2019selecting",
    "yarrow2020learning",
    "ingleby2020study",
    "wagner2022does",
    "zielinski2023retrieved",
    "vargas2024budgeted",
    "ashcombe2021learning",
    "abernathy2021query",
    "northcott2023does",
    "ollerton2023distributed",
    "tanaka2022scoring",
    "larsen2023verifying",
    "nagy2021verifying",
    "bakker2023traceable",
    "dagnino2023learning",
    "falkner2021document",
    // chapter 4 (evaluation)
    "jessup2019maintaining",
    "kestrel2017uncertainty",
    "nakamura2022caches",
    "netherby2023does",
    "avelar2023provenance",
    "delgado2024supporting",
    "duarte2024table",
    "hansen2024learning",
    "ibrahim2024learning",
    "bianchi2024scoring",
    "everhart2024study",
    "keller2023learning",
];

/// The 08A broken citation (Ch 3 l. 58; "Did you mean dagnino2023fewshot?").
pub const BROKEN_CITE: &str = "dagnino2023fewshots";

pub fn collections() -> Vec<CollectionDef> {
    let c = |id: &str, name: &str, color: Option<&str>, special| CollectionDef {
        id: id.into(),
        name: name.into(),
        color: color.map(Into::into),
        special,
    };
    vec![
        c("retrieval", "Retrieval", Some("#2F6BEB"), None),
        c("evaluation", "Evaluation", Some("#7FA3F2"), None),
        c("related-work", "Related Work", Some("#B9CBF7"), None),
        c("to-read", "To Read", None, Some(CollectionSpecial::Queue)),
    ]
}

/// The refs.bib entry that is not in the library (03I "References" group).
pub const FOREIGN_BIB: &str = r#"@inproceedings{hollister2023tutorial,
  title     = {Retrieval-Grounded Language Models: A Practical Tutorial},
  author    = {Hollister, Ines and Okafor, Zara and Duarte, Ivo and Wagner, Hana},
  booktitle = {Proceedings of the 61st Annual Meeting of the Association for Computational Linguistics: Tutorial Abstracts},
  pages     = {41--46},
  year      = {2023}
}"#;

pub fn abstract_of(key: &str) -> Option<&'static str> {
    Some(match key {
        "abernathy2020selecting" => {
            "Retrieval-grounded generation pairs a language model with an external passage index so that answers can be checked against documents. We describe a simple fine-tuning scheme that conditions a sequence model on passages chosen by a learned retriever. Across open-domain question answering and long-form generation the model produces more grounded text, and the retrieved evidence can be inspected and replaced without retraining."
        }
        "ashcombe2017layered" => {
            "Sequence models usually mix recurrence, convolution and attention in ways that are hard to compare. We study a model built only from attention, with no recurrent or convolutional layers, and show that it learns long-range dependencies at lower cost. The design is simple, parallelisable and becomes the base for the experiments in the following chapters."
        }
        "ballard2020twotower" => {
            "Open-domain question answering needs a fast first-stage search over a large passage collection. Sparse term matching is cheap but brittle when the question and the passage use different words. We train a two-tower encoder on question-passage pairs and search the resulting dense vectors; on several QA benchmarks the learned representation matches or beats sparse baselines."
        }
        "bellweather2020hidden" => {
            "Pre-trained models store facts implicitly and cannot cite where an answer comes from. We add a latent retriever to pre-training, so the model learns to look up evidence while masking salient spans. The retriever is trained through the language objective and the index is refreshed during pre-training."
        }
        "brattle2024input" => {
            "Long context windows are often treated as a substitute for retrieval. We place the supporting passage at different positions in a long input and measure how often the model uses it. Accuracy is highest when evidence comes first or last and drops in the middle, which suggests that context length alone is not enough."
        }
        "corrigan2024segmentlevel" => {
            "Retrieval-grounded models usually fetch passages for every request, even when the model is confident. We train a model to decide at segment granularity whether to retrieve and to score the passages it receives before using them. The reflection tokens make the retrieval decision visible and reduce unsupported claims on knowledge-heavy tasks."
        }
        "cresswell2022conditioning" => {
            "Instead of enlarging the parameters, we give a language model access to a very large passage database. The model conditions on chunks found by similarity to the preceding text and learns to combine them with its parametric memory. This keeps the model small while giving it a much larger store of facts."
        }
        "dagnino2023fewshot" => {
            "Few-shot learning works best when the model can consult external text rather than rely on parameters alone. We jointly tune a retriever and a generator on a small number of examples and study which parts need supervision. Retrieval-grounded training closes much of the gap to larger closed-book models."
        }
        "dunsmore2023external" => {
            "Language models can follow instructions but still fail at arithmetic and lookup. We let the model annotate its own training text with calls to simple external tools, then fine-tune on the annotated data. The resulting model chooses tools when they help and otherwise answers from its parameters."
        }
        _ => return None,
    })
}

/// Added dates: the design's papers at the times 01A/01D show, the rest from the
/// initial Zotero import on 1-2 Oct.
fn added_of(key: &str, index: usize) -> chrono::DateTime<chrono::Utc> {
    match key {
        "dunsmore2023external" => utc(2026, 11, 5, 9, 15),
        "dagnino2023fewshot" => utc(2026, 10, 28, 14, 0),
        "dahlgren2020tokenlevel" => utc(2026, 10, 21, 11, 0),
        "cresswell2022conditioning" => utc(2026, 10, 14, 16, 30),
        "drayton2024stresstesting" => utc(2026, 10, 9, 10, 20),
        "abernathy2020selecting" => utc(2026, 10, 3, 10, 0),
        "ashcombe2017layered" => utc(2026, 10, 3, 9, 50),
        "ballard2020twotower" => utc(2026, 10, 3, 9, 40),
        "bellweather2020hidden" => utc(2026, 10, 3, 9, 30),
        "brattle2024input" => utc(2026, 10, 3, 9, 20),
        "corrigan2024segmentlevel" => utc(2026, 10, 3, 9, 10),
        _ => utc(2026, 10, 1, 9, 30) + Duration::minutes(index as i64 * 17),
    }
}

/// The design paper's custom pages and 24 highlights (01A, 02A, 02B, 03H, 00F).
fn lewis(plan: &mut PaperPlan) {
    use HighlightColor::*;
    let t = |d: u32, h: u32, m: u32| utc(2026, 10, d, h, m);
    let hl = |page, text: &str, color, note: Option<&str>, created, section: Option<&str>| HlSpec {
        page,
        text: text.into(),
        color,
        note: note.map(Into::into),
        created,
        edited: None,
        used_in: Vec::new(),
        section: section.map(Into::into),
    };
    let mut h = vec![
        hl(
            0,
            "models that read retrieved passages before they write an answer.",
            Yellow,
            None,
            t(3, 11, 2),
            Some("Abstract"),
        ),
        hl(
            1,
            "their answers still cannot be traced to a source, and updating what they know requires retraining.",
            Pink,
            Some("Motivation sentence for the intro — paraphrase, don’t quote."),
            t(3, 11, 9),
            Some("§1 Introduction"),
        ),
        hl(
            1,
            "We give a sequence model a small external passage index and train it to use the passages when it generates.",
            Yellow,
            None,
            t(3, 11, 14),
            Some("§1 Introduction"),
        ),
        hl(
            3,
            "(i) a retriever q(z|x) that returns a short list of passages for the input",
            Yellow,
            Some("Retriever = Dune, frozen index — cf. Ballard 2020 @ballard2020twotower"),
            t(3, 11, 40),
            Some("§2 Methods"),
        ),
        hl(
            3,
            "The Lattice-Sequence model keeps one retrieved passage fixed for the whole output.",
            Green,
            Some("This is the variant I compare against in §3.1"),
            t(3, 11, 46),
            Some("§2.1 Lattice-Sequence"),
        ),
        hl(
            3,
            "The Lattice-Token model may draw a different passage for every generated token.",
            Blue,
            Some("RQ2 hinges on this — token-level vs. sequence-level retrieval."),
            t(3, 11, 51),
            Some("§2.1 Lattice-Token"),
        ),
        hl(
            4,
            "We compare two granularity settings: one passage fixed for the whole answer, or a fresh passage for each token.",
            Yellow,
            None,
            t(5, 18, 3),
            None,
        ),
        hl(
            5,
            "At token granularity the generator can draw on several passages within a single answer.",
            Green,
            Some("contrast with Tessera’s critique step in §3.2"),
            t(5, 18, 10),
            None,
        ),
        hl(
            6,
            "Sequence-level granularity lowers decoding cost because the passage list is fixed once.",
            Yellow,
            None,
            t(5, 18, 21),
            None,
        ),
        hl(
            7,
            "How often the granularity is refreshed matters more than the size of the index.",
            Blue,
            Some("Use as the opening claim of 3.1 — check their Table 2 first."),
            t(5, 18, 30),
            None,
        ),
    ];
    // The quoted highlight: used in Ch 3 §3.1, edited 2h ago.
    h[4].edited = Some(utc(2026, 11, 5, 8, 0));
    h[4].used_in =
        vec![anchor(CH3, 24, "the whole output", "commits to one passage for\n", " @abernathy2020selecting, Tessera")];
    let mut rest = generated_highlights("abernathy2020selecting", 14, 18, t(6, 9, 0), t(30, 18, 0), 0);
    for (i, r) in rest.iter_mut().enumerate() {
        r.page = 8 + (i as u32 * 11 / 14);
    }
    h.extend(rest);
    plan.highlights = h;

    let header = "Published as a conference paper at NeurIPS 2020";
    let p0 = Page {
        blocks: vec![
            Block::Header(header.into()),
            Block::Title("Selecting Evidence before Writing Grounded Answers".into()),
            Block::Centered(
                "Daniel Abernathy, Sven Ferraro, Dilip Hargrove, Omar Jessup, Bruno Marlow, Mira Oakhurst,".into(),
            ),
            Block::Centered(
                "Xenia Ravenscroft, Ivo Thornbury, Ulla Wexford, Greta Zorander, Rosa Duarte, Caspar Jung".into(),
            ),
            Block::Centered(
                "Northgate Institute of Language Technology · University of Bremen · Harbor College".into(),
            ),
            Block::Heading("Abstract".into()),
            Block::Para(vec![
                Run::plain(
                    "Language models answer fluently, but a fluent answer is not necessarily supported by anything the model has read. We study a simple recipe that retrieves a few passages for each input and conditions a sequence model on them during generation. The index can be replaced without touching the model weights, and every generated claim can be compared with the passages that were available.",
                ),
                Run::hl("models that read retrieved passages before they write an answer.", 0),
                Run::plain(
                    "We call the approach retrieval-grounded generation (Lattice) and compare two ways of spending the retrieved evidence: one passage for the whole answer, or a fresh passage for every token.",
                ),
            ]),
        ],
    };
    let p1 = Page {
        blocks: vec![
            Block::Header(header.into()),
            Block::Heading("1 Introduction".into()),
            Block::Para(vec![
                Run::plain(
                    "Pre-trained language models learn a great deal from text, but their knowledge stays implicit and is hard to inspect. They can answer without any external memory, yet",
                ),
                Run::hl(
                    "their answers still cannot be traced to a source, and updating what they know requires retraining.",
                    1,
                ),
                Run::plain(
                    "Retrieved text offers a way out: evidence can be replaced, inspected and compared with what the model writes.",
                ),
            ]),
            Block::Para(vec![
                Run::hl(
                    "We give a sequence model a small external passage index and train it to use the passages when it generates.",
                    2,
                ),
                Run::plain(
                    "The index is built once from a document collection, while the model learns to read from it during fine-tuning. The two parts are trained together and can be replaced independently at inference time.",
                ),
            ]),
            Block::Para(vec![Run::plain(text::filler("abernathy2020selecting/p1/f", 4))]),
        ],
    };
    let p3 = Page {
        blocks: vec![
            Block::Header(header.into()),
            Block::Heading("2 Methods".into()),
            Block::Para(vec![
                Run::plain(
                    "Given an input x, the model retrieves a short list of passages z and uses them as extra context when it writes the answer y. It has two parts:",
                ),
                Run::hl("(i) a retriever q(z|x) that returns a short list of passages for the input", 3),
                Run::plain(
                    "and (ii) a generator that writes the answer token by token, conditioned on the input and the retrieved passage.",
                ),
            ]),
            Block::Heading("2.1 Models".into()),
            Block::SubHeading("Lattice-Sequence Model".into()),
            Block::Para(vec![
                Run::hl("The Lattice-Sequence model keeps one retrieved passage fixed for the whole output.", 4),
                Run::plain(
                    "The passage is treated as a single latent variable. The retriever proposes the top k passages and the generator scores the complete answer under each of them.",
                ),
            ]),
            Block::Caption("pLattice-Seq(y|x) ≈ Σz ∈ top-k(q(·|x)) q(z|x) p(y|x, z)          (1)".into()),
            Block::SubHeading("Lattice-Token Model".into()),
            Block::Para(vec![
                Run::plain(
                    "In the token variant the model may draw a different latent passage for every target token.",
                ),
                Run::hl("The Lattice-Token model may draw a different passage for every generated token.", 5),
                Run::plain(
                    "At each step the generator scores the next token under each candidate passage and then mixes those scores.",
                ),
            ]),
            Block::Caption(
                "Figure 1: Overview of our approach — query encoder, retriever over a passage index, and generator."
                    .into(),
            ),
        ],
    };
    plan.custom_pages = BTreeMap::from([(0, p0), (1, p1), (3, p3)]);
    plan.versions = vec!["arXiv v4".into()];
    plan.bibtex_extra.insert("volume".into(), "33".into());
    plan.note = PaperNote {
        headline: Some("Lattice — what I take from it".into()),
        relevance: Relevance::Core,
        summary: Some("Combines a pre-trained sequence generator with a dense passage index. Two variants: Lattice-Sequence keeps one passage for the whole answer, Lattice-Token can switch passages for every token.".into()),
        questions: vec![
            Question { text: "Does Lattice-Token help on multi-hop QA, or only on generation?".into(), done: false },
            Question { text: "Compare against Tessera’s critique step".into(), done: true },
        ],
        edited: Some(utc(2026, 11, 5, 8, 0)),
    };
}

/// Highlight counts per paper (lewis 24, Tessera 12, the rest by reading state)
/// summing to exactly [`HIGHLIGHTS`].
fn highlight_counts(rows: &[catalog::Row], plans: &BTreeMap<&str, PaperPlan>) -> BTreeMap<&'static str, usize> {
    let fixed: BTreeMap<&str, usize> =
        BTreeMap::from([("abernathy2020selecting", 24), ("corrigan2024segmentlevel", 12)]);
    let mut weights: Vec<(&'static str, f64, usize)> = Vec::new();
    for r in rows {
        if fixed.contains_key(r.key) {
            continue;
        }
        let plan = &plans[r.key];
        let cap = (r.pdf_pages as usize) * 4;
        let w = match plan.reading.state {
            ReadingState::Done => 8.0 + (text::fnv(r.key) % 26) as f64,
            ReadingState::InProgress => 20.0,
            ReadingState::Unread if plan.reading.percent > 0 => 1.0 + plan.reading.percent as f64 / 8.0,
            ReadingState::Unread => 0.0,
        };
        weights.push((r.key, w.min(cap as f64), cap));
    }
    let target = (HIGHLIGHTS - fixed.values().sum::<usize>()) as f64;
    let total: f64 = weights.iter().map(|w| w.1).sum();
    let mut out: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut rem: Vec<(&'static str, f64)> = Vec::new();
    let mut assigned = 0usize;
    for (k, w, cap) in &weights {
        let exact = w * target / total;
        let n = (exact.floor() as usize).min(*cap);
        assigned += n;
        out.insert(k, n);
        rem.push((k, exact - exact.floor()));
    }
    rem.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let mut i = 0;
    while assigned < target as usize {
        let k = rem[i % rem.len()].0;
        if weights.iter().any(|(wk, w, cap)| *wk == k && *w > 0.0 && out[k] < *cap) {
            *out.get_mut(k).unwrap() += 1;
            assigned += 1;
        }
        i += 1;
    }
    for (k, n) in fixed {
        let key = rows.iter().find(|r| r.key == k).unwrap().key;
        out.insert(key, n);
    }
    out
}

// ── Issue 4b ★v22.3 annotations (05G/05H) ───────────────────────────────────
//
// The working tree holds the annotated state; the history builder reverts the
// edited highlight and drops the new one for v22.2, and adds a highlight that
// v22.3 removed.

pub const SELF_RAG_NEW: &str = "Tessera trains a single LM to adaptively retrieve passages on demand and reflect on its own generations using critique tokens.";
pub const SELF_RAG_NEW_NOTE: &str = "Gate the retriever per segment — this is the mechanism for §3.1.";
pub const SELF_RAG_EDITED: &str =
    "Tessera decides per segment whether to retrieve, then critiques the passages it receives.";
pub const SELF_RAG_EDITED_OLD: &str =
    "Tessera decides at every step whether to retrieve, then critiques the passages it receives.";
pub const SELF_RAG_EDITED_NOTE: &str = "This is the variant I compare against in §3.1.";
pub const SELF_RAG_REMOVED: &str = "Retrieval-augmented models retrieve passages for every query, regardless of need.";
pub const LOST_NEW_A: &str = "Accuracy drops when the relevant passage sits mid-context, even for long-context models.";
pub const LOST_NEW_B: &str = "Fewer, better-ranked passages beat a long prompt when the answer depends on one span.";

/// The two annotations of ★v22.3 on Tessera and Lost in the Middle.
pub fn annotate_selfrag(plan: &mut PaperPlan) {
    use library::HighlightColor::*;
    if plan.highlights.len() < 3 {
        return;
    }
    let old = plan.highlights[0].created;
    plan.highlights[0].page = 1;
    plan.highlights[0].text = SELF_RAG_NEW.into();
    plan.highlights[0].note = Some(SELF_RAG_NEW_NOTE.into());
    plan.highlights[0].color = Yellow;
    plan.highlights[0].edited = Some(utc(2026, 11, 5, 9, 12));
    plan.highlights[1].page = 1;
    plan.highlights[1].text = SELF_RAG_EDITED.into();
    plan.highlights[1].note = Some(SELF_RAG_EDITED_NOTE.into());
    plan.highlights[1].color = Blue;
    plan.highlights[1].edited = Some(utc(2026, 11, 5, 9, 18));
    plan.highlights[1].created = old;
    // An unchanged highlight shares page 2 (05H context).
    plan.highlights[2].page = 1;
}

pub fn annotate_lost(plan: &mut PaperPlan) {
    use library::HighlightColor::*;
    if plan.highlights.len() < 2 {
        return;
    }
    plan.highlights[0].page = 2;
    plan.highlights[0].text = LOST_NEW_A.into();
    plan.highlights[0].color = Yellow;
    plan.highlights[0].edited = Some(utc(2026, 11, 5, 9, 15));
    plan.highlights[1].page = 3;
    plan.highlights[1].text = LOST_NEW_B.into();
    plan.highlights[1].color = Green;
    plan.highlights[1].edited = Some(utc(2026, 11, 5, 9, 16));
}

/// Tessera at v22.2: the edited highlight keeps its old text (no note), the new
/// highlight is absent, and the later-removed highlight still exists.
pub fn selfrag_before(paper: &PaperFile) -> PaperFile {
    let mut before = paper.clone();
    before.highlights.retain(|h| h.text != SELF_RAG_NEW);
    if let Some(h) = before.highlights.iter_mut().find(|h| h.text == SELF_RAG_EDITED) {
        h.text = SELF_RAG_EDITED_OLD.into();
        h.note = None;
        h.edited = None;
    }
    before.highlights.push(library::Highlight {
        id: ulid_at(utc(2026, 10, 3, 9, 5), "corrigan2024segmentlevel/removed"),
        color: library::HighlightColor::Pink,
        kind: Default::default(),
        page: 1,
        created: utc(2026, 10, 3, 9, 5),
        edited: None,
        text: SELF_RAG_REMOVED.into(),
        rects: vec![[72.0, 600.0, 520.0, 622.0]],
        anchor: None,
        section: Some("§1 Introduction".into()),
        note: None,
        used_in: Vec::new(),
        not_found: false,
    });
    before
}

pub fn lost_before(paper: &PaperFile) -> PaperFile {
    let mut before = paper.clone();
    before.highlights.retain(|h| h.text != LOST_NEW_A && h.text != LOST_NEW_B);
    before
}

/// Sentinel at v22.2: the highlight added by ★v22.3 is still absent (05G's
/// "Tessera + 2 papers": Tessera, Lost in the Middle and Sentinel changed).
pub fn replug_before(paper: &PaperFile) -> PaperFile {
    let mut before = paper.clone();
    if !before.highlights.is_empty() {
        before.highlights.remove(0);
    }
    before
}

pub fn library_rows() -> Vec<catalog::Row> {
    catalog::parse(catalog::MASTERS)
}

pub fn library() -> DemoLibrary {
    let rows = library_rows();
    let mut plans: BTreeMap<&str, PaperPlan> = BTreeMap::new();
    let mut related = 0usize;
    for (i, r) in rows.iter().enumerate() {
        let mut plan = default_plan(r, added_of(r.key, i));
        if let Some(a) = abstract_of(r.key) {
            plan.abstract_text = a.into();
        }
        if RETRIEVAL.contains(&r.key) {
            plan.collections.push("retrieval".into());
        } else if EVALUATION.contains(&r.key) {
            plan.collections.push("evaluation".into());
        } else if related < RELATED_WORK_COUNT {
            plan.collections.push("related-work".into());
            related += 1;
        }
        let pages = r.pdf_pages;
        let mut rng = text::Rng::of(&format!("{}/reading", r.key));
        plan.reading = match r.key {
            "abernathy2020selecting" => {
                reading(ReadingState::InProgress, 3, pages, Some(21), Some(utc(2026, 11, 5, 8, 0)), 840)
            }
            "corrigan2024segmentlevel" => {
                reading(ReadingState::InProgress, 10, pages, Some(55), Some(utc(2026, 11, 4, 17, 30)), 2_940)
            }
            "ballard2020twotower" => {
                reading(ReadingState::InProgress, 17, pages, Some(72), Some(utc(2026, 11, 2, 15, 5)), 4_380)
            }
            "bellweather2020hidden" => {
                reading(ReadingState::Unread, 5, pages, Some(40), Some(utc(2026, 10, 29, 9, 0)), 1_260)
            }
            "cresswell2022conditioning" => {
                reading(ReadingState::Unread, 4, pages, Some(18), Some(utc(2026, 10, 16, 17, 0)), 600)
            }
            "drayton2024stresstesting" => {
                reading(ReadingState::Unread, 0, pages, Some(8), Some(utc(2026, 11, 1, 9, 30)), 180)
            }
            k if QUEUE.contains(&k) => Default::default(),
            k if CITED.contains(&k) || rng.chance(45) => {
                let opened = (plan.added + Duration::days(rng.range(2, 25) as i64)).min(utc(2026, 11, 4, 21, 0));
                reading(
                    ReadingState::Done,
                    pages - 1,
                    pages,
                    Some(100),
                    Some(opened),
                    pages as u64 * rng.range(90, 240),
                )
            }
            _ => Default::default(),
        };
        if let Some(pos) = QUEUE.iter().position(|k| *k == r.key) {
            plan.collections.push("to-read".into());
            plan.reading.queue_position = Some(pos as u32 + 1);
        }
        if r.key == "abernathy2020selecting" {
            lewis(&mut plan);
        }
        match r.key {
            "ashcombe2017layered" => {
                plan.url = Some("https://proceedings.example.org/neurips/2017/ashcombe".into());
                plan.bibtex_extra.insert("volume".into(), "30".into());
            }
            "cresswell2022conditioning" => {
                plan.url = Some("https://proceedings.example.org/icml/2022/cresswell".into());
                plan.bibtex_extra.insert("volume".into(), "162".into());
            }
            "ferraro2020selecting" => {
                plan.bibtex_extra.insert("volume".into(), "33".into());
            }
            "brattle2024input" => {
                plan.bibtex_extra.insert("volume".into(), "12".into());
            }
            "fenwick2009weighted" => {
                plan.bibtex_extra.insert("volume".into(), "3".into());
                plan.bibtex_extra.insert("number".into(), "4".into());
            }
            _ => {}
        }
        plans.insert(r.key, plan);
    }

    let counts = highlight_counts(&rows, &plans);
    let mut lib = DemoLibrary { collections: collections(), foreign_bib: FOREIGN_BIB.into(), ..Default::default() };
    for r in &rows {
        let mut plan = plans.remove(r.key).expect("plan");
        let n = counts[r.key];
        if r.key != "abernathy2020selecting" && n > 0 {
            let last = match plan.reading.state {
                ReadingState::Done => r.pdf_pages - 1,
                _ => plan.reading.page.max(1).min(r.pdf_pages - 1),
            };
            let until = plan.reading.last_opened.unwrap_or(utc(2026, 11, 4, 18, 0));
            let from = (plan.added + Duration::hours(2)).min(until - Duration::hours(1));
            plan.highlights = generated_highlights(r.key, n, last, from, until, 22);
        }
        // ★v22.3: Tessera and Lost in the Middle get their history annotations.
        match r.key {
            "corrigan2024segmentlevel" => super::masters::annotate_selfrag(&mut plan),
            "brattle2024input" => super::masters::annotate_lost(&mut plan),
            _ => {}
        }
        let note = plan.note.clone();
        let paper = build_paper(r, plan, &mut lib.pdfs);
        if let Some(file) = super::paper_note_file(r, &note) {
            lib.notes.push(file);
        }
        lib.papers.push(paper);
    }

    let seq_id = lib.paper("abernathy2020selecting").expect("lewis").highlights[4].id.clone();
    lib.notes.extend(super::notes::masters(&seq_id).iter().map(|n| n.render()));
    lib
}
