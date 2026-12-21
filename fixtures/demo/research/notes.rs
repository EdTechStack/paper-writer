//! Notes (`notes/<ulid>-<slug>.md`, overview §5.2): the 46 of the Master's thesis
//! (07A, 07B, 03B, 03D titles and bodies) and the frontmatter writer.

use chrono::{DateTime, Utc};
use library::{ManuscriptAnchor, TextQuote};
use notes::{NoteKind, NoteMeta};

use super::{ulid_at, utc};

#[derive(Debug, Clone)]
pub struct NoteSpec {
    pub title: &'static str,
    pub kind: NoteKind,
    pub paper: Option<&'static str>,
    /// 0-based PDF page.
    pub page: Option<u32>,
    pub highlight: Option<String>,
    pub pinned: bool,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    pub links: Vec<ManuscriptAnchor>,
    pub body: String,
}

pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(60).collect::<String>().trim_end_matches('-').to_string()
}

impl NoteSpec {
    pub fn id(&self) -> String {
        ulid_at(self.created, &format!("note/{}", self.title))
    }

    /// (project-relative path, file contents).
    pub fn render(&self) -> (String, String) {
        let id = self.id();
        let meta = NoteMeta {
            id: id.clone(),
            title: self.title.into(),
            kind: self.kind,
            paper: self.paper.map(Into::into),
            page: self.page,
            highlight: self.highlight.clone(),
            pinned: self.pinned,
            tags: Vec::new(),
            created: self.created,
            updated: self.updated,
            links: self.links.clone(),
            headline: None,
            relevance: library::Relevance::None,
            questions: Vec::new(),
            extra: Default::default(),
        };
        let front = toml::to_string(&meta).expect("note frontmatter");
        let body = self.body.trim_end();
        (notes::NoteFile::rel_path(&id, &slug(self.title)), format!("+++\n{front}+++\n{body}\n"))
    }
}

pub const CH3: &str = "chapters/03-retrieval.typ";

pub fn anchor(file: &str, line: u32, exact: &str, prefix: &str, suffix: &str) -> ManuscriptAnchor {
    ManuscriptAnchor {
        file: file.into(),
        quote: TextQuote { exact: exact.into(), prefix: prefix.into(), suffix: suffix.into() },
        line_hint: line,
    }
}

fn n(
    title: &'static str,
    kind: NoteKind,
    paper: Option<&'static str>,
    page: Option<u32>,
    created: DateTime<Utc>,
    updated: DateTime<Utc>,
    body: &str,
) -> NoteSpec {
    NoteSpec {
        title,
        kind,
        paper,
        page,
        highlight: None,
        pinned: false,
        created,
        updated,
        links: Vec::new(),
        body: body.trim().to_string(),
    }
}

/// The Master's thesis notes. `seq_highlight` = id of the green Lattice-Sequence
/// highlight on p. 4 of abernathy2020selecting (quoted by "Sequence vs. token retrieval").
pub fn masters(seq_highlight: &str) -> Vec<NoteSpec> {
    use NoteKind::*;
    let mut v = Vec::new();

    // ── Pinned ──────────────────────────────────────────────────────────────
    let mut seq = n(
        "Sequence vs. token retrieval",
        Paper,
        Some("abernathy2020selecting"),
        Some(3),
        utc(2026, 10, 20, 15, 10),
        utc(2026, 11, 5, 8, 0),
        r#"
Lattice-Sequence commits to one retrieved passage for the whole output, while Lattice-Token can switch passages for every generated token. That difference is the cleanest way to motivate adaptive retrieval in Chapter 3.

> The Lattice-Sequence model keeps one retrieved passage fixed for the whole output.

## Why it matters for RQ2

- Granularity decides when the retriever is called — exactly what RQ2 asks.
- Tessera adds a third option: decide per segment, then critique @corrigan2024segmentlevel.

- [x] Add Table 3.1 comparing granularity
- [ ] Ask Prof. Weber whether Lattice-Token belongs in the baseline set

The critique tokens are the missing piece for §3.2: retrieval can be gated per segment, not just per query.

Next: test whether the critique step changes how often the model retrieves — see [[Tessera reflection tokens]].
"#,
    );
    seq.pinned = true;
    seq.highlight = Some(seq_highlight.to_string());
    seq.links =
        vec![anchor(CH3, 24, "the whole output", "commits to one passage for\n", " @abernathy2020selecting, Tessera")];
    v.push(seq);

    let mut meeting = n(
        "Meeting w/ Prof. Weber — 31 Oct",
        Supervisor,
        None,
        None,
        utc(2026, 10, 31, 11, 0),
        utc(2026, 10, 31, 12, 5),
        r#"
Narrow RQ2 to adaptive retrieval only. Add a latency baseline. Draft Ch 3 by end of Nov.

- Add Archive as a third row to Table 3.1.
- Keep 3.2 under four pages.
- Lead the evaluation chapter with the cost/quality trade-off and report retrieval calls per answer.
- Next meeting: 14 Nov, bring the first numbers on PopQA.
- Bring the Tessera critique comparison so we can decide whether it belongs in §3.2.
"#,
    );
    meeting.pinned = true;
    meeting.links = vec![anchor(CH3, 20, "Retrieval granularity by model.", "caption: [", "],")];
    v.push(meeting);

    // ── This week ───────────────────────────────────────────────────────────
    v.push(n(
        "Tessera reflection tokens",
        Paper,
        Some("corrigan2024segmentlevel"),
        Some(2),
        utc(2026, 10, 30, 14, 20),
        utc(2026, 11, 3, 16, 10),
        r#"
Retrieve / IsRel / IsSup / IsUse — could reuse IsRel as a retrieval gate in my setup.

Decides per segment — a third granularity between Sequence and Token. Reflection tokens decide per segment whether to retrieve at all, then critique each passage for relevance and support before it is used.

The critique step is the one I need for RQ2: it makes the retrieval decision visible at inference time.

See [[Sequence vs. token retrieval]] for the comparison table.
"#,
    ));
    let mut budget = n(
        "Idea: retrieval budget per query",
        Idea,
        None,
        None,
        utc(2026, 11, 2, 9, 30),
        utc(2026, 11, 2, 18, 40),
        r#"
What if the model predicts how many passages it needs before generating?

Cap retrieval calls per answer and compare Lattice-Sequence vs. Tessera at equal cost. Could be a small extra experiment for Ch 4.

- [ ] Estimate the cost of one retrieval call (index lookup + longer prompt)
- [ ] Ask whether a fixed budget is a fair comparison
"#,
    );
    budget.links = vec![anchor(CH3, 36, "every retrieval call costs", "long answer. Second, ", "\nlatency")];
    v.push(budget);
    let mut lost = n(
        "Lost in the middle — takeaways",
        Paper,
        Some("brattle2024input"),
        Some(5),
        utc(2026, 11, 2, 10, 15),
        utc(2026, 11, 2, 11, 0),
        r#"
Performance drops when the answer sits mid-context. Matters for top-k ordering.

Accuracy drops when the relevant passage sits mid-context, even for long-context models. Argues for fewer, better-ranked passages in the prompt — supports retrieving less but more precisely.

- U-shaped curve: best at the start, second best at the end.
- Holds for extended-context models too.
"#,
    );
    lost.links = vec![anchor(CH3, 37, "irrelevant passages can distract the", "latency, and ", "\ngenerator")];
    v.push(lost);

    // ── Earlier: notes on papers cited in chapter 3 ─────────────────────────
    v.push(n(
        "Quarry: retriever learned in pre-training",
        Paper,
        Some("bellweather2020hidden"),
        None,
        utc(2026, 10, 29, 9, 0),
        utc(2026, 10, 29, 9, 40),
        r#"
The retriever is learned during pre-training, not bolted on afterwards — contrast with RAG in 3.1. Masked salient spans force the model to look up facts it cannot guess from context.

- Index refresh every few hundred steps (asynchronous).
- Expensive; not something I can reproduce, cite only.
"#,
    ));
    v.push(n(
        "Chunk granularity in Dune",
        Paper,
        Some("ballard2020twotower"),
        Some(2),
        utc(2026, 10, 28, 13, 0),
        utc(2026, 10, 28, 13, 25),
        r#"
Dune indexes 100-word passages. Finer chunks lift recall@20 but cost index size.

- 21M passages from the Dec 2018 Wikipedia dump.
- In-batch negatives + one BM25 hard negative per question.
- Use their retriever checkpoint as-is for all my experiments.
"#,
    ));
    v.push(n(
        "Ember: look-ahead retrieval",
        Paper,
        Some("everhart2023lookahead"),
        Some(3),
        utc(2026, 10, 25, 16, 0),
        utc(2026, 10, 26, 10, 30),
        r#"
Drafts the next sentence first and retrieves only if it contains low-confidence tokens. The confidence threshold is the main knob — sweep it in Ch 4.

Closest competitor to my policy: same signal (token probabilities), but they re-retrieve with the draft as query.
"#,
    ));
    v.push(n(
        "Distracted by irrelevant context",
        Paper,
        Some("garrow2023document"),
        Some(4),
        utc(2026, 10, 24, 11, 0),
        utc(2026, 10, 24, 11, 20),
        r#"
Adding a single irrelevant sentence to the prompt drops accuracy noticeably. The instruction "feel free to ignore irrelevant information" helps a bit.

Supports the argument for a critic in 3.2: retrieving less can be better than retrieving more.
"#,
    ));
    v.push(n(
        "Lattice-Token decoding cost",
        Paper,
        Some("abernathy2020selecting"),
        Some(4),
        utc(2026, 10, 22, 15, 0),
        utc(2026, 10, 22, 15, 45),
        r#"
Lattice-Token needs a forward pass per passage per token; with k = 5 that is the k× cost I mention in 3.1.

- Check their "Thorough" vs. "Fast" decoding for Lattice-Sequence.
- Report wall-clock time, not only the number of calls.
"#,
    ));
    v.push(n(
        "Tessera critique",
        Paper,
        Some("corrigan2024segmentlevel"),
        Some(7),
        utc(2026, 10, 21, 10, 0),
        utc(2026, 10, 21, 10, 50),
        r#"
The IsSup threshold trades precision for coverage. Their default works for short-form QA; for long-form answers they retrieve more often.

- [ ] Note the exact values for the baseline config
- [x] Download the 7B checkpoint
"#,
    ));
    let mut outline = n(
        "Chapter 3 outline",
        General,
        None,
        None,
        utc(2026, 10, 14, 9, 0),
        utc(2026, 10, 30, 17, 0),
        r#"
1. Sequence- vs. token-level retrieval (Table 3.1)
2. Critique and filtering (Tessera, Ember)
3. Retrieval on demand: my policy (after the first experiments)

Keep every section under four pages. Lead with the comparison, not the history.
"#,
    );
    outline.links = vec![anchor(CH3, 3, "Retrieval Strategies", "= ", " <ch:retrieval>")];
    v.push(outline);

    // ── Earlier: notes on other papers ──────────────────────────────────────
    type PaperNoteRow = (&'static str, &'static str, Option<u32>, (u32, u32), &'static str);
    let papers: &[PaperNoteRow] = &[
        (
            "Transformer basics for Ch 2",
            "ashcombe2017layered",
            Some(2),
            (10, 5),
            "Only need the attention equation and the encoder-decoder picture for 2.1. Cite the original paper, not a blog post.",
        ),
        (
            "Few-shot prompting as a baseline",
            "ferraro2020selecting",
            Some(9),
            (10, 6),
            "Closed-book few-shot numbers on TriviaQA are the obvious no-retrieval baseline. Table 3.3 in the paper.",
        ),
        (
            "LAMA probes",
            "galloway2019cache",
            Some(3),
            (10, 7),
            "Cloze-style probes show factual recall without fine-tuning. Good motivation sentence for the introduction: models know a lot, but not reliably.",
        ),
        (
            "PopQA: when not to retrieve",
            "fairbanks2023stored",
            Some(5),
            (10, 8),
            "Retrieval helps for long-tail entities and can hurt for popular ones. Their adaptive rule (retrieve only below a popularity threshold) is my simplest baseline.\n\n- [ ] Re-implement the popularity threshold",
        ),
        (
            "Archive chunked cross-attention",
            "cresswell2022conditioning",
            Some(3),
            (10, 15),
            "Retrieves neighbours for every 64-token chunk. Interesting middle ground, but needs pre-training — Prof. Weber wants it as a row in Table 3.1 anyway.",
        ),
        (
            "Fusion-in-Decoder reads 100 passages",
            "hargrove2021evidence",
            Some(2),
            (10, 9),
            "Encodes passages independently, fuses in the decoder. Scales well with the number of passages — the opposite of my 'retrieve less' argument.",
        ),
        (
            "In-context RALM",
            "grimshaw2023budgeted",
            Some(3),
            (10, 10),
            "Just prepend the passages to a frozen model. Retrieving every few tokens (stride) is surprisingly effective. Use their stride results in the discussion.",
        ),
        (
            "Tundra zero-shot results",
            "falkner2021crossdomain",
            Some(6),
            (10, 11),
            "BM25 is hard to beat out of domain. Relevant for the distribution-shift question in the discussion chapter.",
        ),
        (
            "BM25 parameters",
            "fenwick2009weighted",
            Some(14),
            (10, 3),
            "k1 = 0.9, b = 0.4 are the Pyserini defaults. Mention them in the setup.",
        ),
        (
            "Contriever without labels",
            "hollister2022selecting",
            Some(4),
            (10, 12),
            "Contrastive pre-training with cropped spans, no supervision. Strong zero-shot retriever; candidate for the domain-shift experiment.",
        ),
        (
            "kNN-LM interpolation",
            "ingleby2020study",
            Some(3),
            (10, 13),
            "Interpolates the LM distribution with nearest neighbours of the context. Token-level retrieval in its purest form — cite in 3.1.",
        ),
        (
            "IRCoT interleaving",
            "northcott2023does",
            Some(4),
            (10, 16),
            "Retrieves after every reasoning step. Many calls per question; good example of the cost problem.",
        ),
        (
            "ALCE citation metrics",
            "netherby2023does",
            Some(5),
            (10, 17),
            "Citation recall and precision via an NLI model. Use their scripts for the long-form evaluation on ASQA.",
        ),
        (
            "Pinpoint for long answers",
            "avelar2023provenance",
            Some(4),
            (10, 18),
            "Splits the answer into atomic facts and checks each against the source. Expensive but convincing.",
        ),
        (
            "Robustness to irrelevant context",
            "delgado2024supporting",
            Some(3),
            (10, 19),
            "An NLI filter drops passages that do not entail the question-answer pair. Simple and cheap — compare with the Tessera critic.",
        ),
        (
            "RECOMP compression",
            "duarte2024table",
            Some(4),
            (10, 20),
            "Compresses retrieved documents into a short summary before generation; sometimes the best summary is empty.",
        ),
        (
            "Adaptive-RAG classifier",
            "hansen2024learning",
            Some(3),
            (10, 23),
            "A small classifier predicts question complexity and picks no / single / multi-step retrieval. Very close to my idea — must discuss.",
        ),
        (
            "Pulse real-time needs",
            "ibrahim2024learning",
            Some(5),
            (10, 26),
            "Triggers retrieval from attention and uncertainty signals of the generator. Newest baseline; code available.",
        ),
        (
            "Do models know what they know?",
            "jung2022faithful",
            Some(8),
            (10, 27),
            "Larger models are reasonably calibrated on multiple-choice questions. P(IK) is a nice name for my trigger signal.",
        ),
        (
            "Semantic entropy",
            "keller2023learning",
            Some(4),
            (10, 30),
            "Entropy over meaning clusters of sampled answers. Better uncertainty signal than token entropy, but needs several samples.",
        ),
        (
            "RGB benchmark abilities",
            "drayton2024stresstesting",
            Some(1),
            (11, 1),
            "Four abilities: noise robustness, negative rejection, information integration, counterfactual robustness. Negative rejection is the one I care about.",
        ),
        (
            "Assay metrics",
            "bianchi2024scoring",
            Some(2),
            (11, 3),
            "Reference-free faithfulness and answer relevance with an LLM judge. Cheap sanity check, not a main metric.",
        ),
    ];
    for (title, key, page, (m, d), body) in papers {
        v.push(n(title, Paper, Some(key), *page, utc(2026, *m, *d, 10, 0), utc(2026, *m, *d, 11, 30), body));
    }

    // ── Ideas ───────────────────────────────────────────────────────────────
    let ideas: &[(&str, (u32, u32), &str)] = &[
        (
            "Idea: uncertainty as a retrieval trigger",
            (10, 18),
            "Use the generator's own token entropy to decide when to retrieve. No extra training, works with any model.\n\n- [ ] Plot entropy before correct vs. wrong answers",
        ),
        (
            "Idea: cache passages across turns",
            (10, 21),
            "In multi-turn QA the same passages come back again and again. A small cache could save most of the calls.",
        ),
        (
            "Idea: reuse the critic for citations",
            (10, 25),
            "The relevance critic already scores passages — the same scores could decide which passage to cite.",
        ),
        (
            "Idea: cost-aware evaluation plot",
            (10, 27),
            "x = retrieval calls per answer, y = accuracy. One curve per method. Makes the trade-off visible at a glance.",
        ),
        (
            "Idea: small-model router",
            (11, 1),
            "Route easy questions to a closed-book small model, hard ones to the full RAG pipeline. Maybe out of scope.",
        ),
    ];
    for (title, (m, d), body) in ideas {
        v.push(n(title, Idea, None, None, utc(2026, *m, *d, 20, 0), utc(2026, *m, *d, 20, 30), body));
    }

    // ── Supervisor ──────────────────────────────────────────────────────────
    v.push(n(
        "Meeting w/ Prof. Weber — 17 Oct",
        Supervisor,
        None,
        None,
        utc(2026, 10, 17, 11, 0),
        utc(2026, 10, 17, 12, 0),
        "Scope is fine. Focus on open-domain QA first, long-form second. Use public checkpoints only.\n\n- [x] Send the reading list\n- [x] Set up the cluster account",
    ));
    v.push(n(
        "Kick-off meeting — 2 Oct",
        Supervisor,
        None,
        None,
        utc(2026, 10, 2, 10, 0),
        utc(2026, 10, 2, 11, 15),
        "Registration done, submission deadline 14 Feb. Meetings every two weeks on Fridays. Second assessor: Dr. Jonas Brandt.",
    ));
    v.push(n(
        "Feedback on the exposé (Dr. Brandt)",
        Supervisor,
        None,
        None,
        utc(2026, 9, 24, 9, 0),
        utc(2026, 9, 24, 9, 45),
        "Define \"adaptive\" precisely in the introduction. Make clear which parts are reproduction and which are new.",
    ));

    // ── General ─────────────────────────────────────────────────────────────
    v.push(n(
        "Thesis timeline",
        General,
        None,
        None,
        utc(2026, 10, 1, 9, 30),
        utc(2026, 11, 1, 19, 0),
        "- [x] Oct: background chapter\n- [ ] Nov: chapter 3 + first experiments\n- [ ] Dec: evaluation\n- [ ] Jan: discussion, conclusion, proofreading\n- [ ] 14 Feb: submission",
    ));
    v.push(n(
        "Datasets and licences",
        General,
        None,
        None,
        utc(2026, 10, 9, 14, 0),
        utc(2026, 10, 12, 9, 0),
        "Natural Questions (CC BY-SA 3.0), PopQA (MIT), ASQA (Apache 2.0). Wikipedia dump: Dec 2018 (Dune split).",
    ));
    v.push(n(
        "Compute budget",
        General,
        None,
        None,
        utc(2026, 10, 10, 16, 0),
        utc(2026, 10, 19, 10, 0),
        "PALMA cluster: 2 × A100 for 6 weeks. Index build ~ 9 h. Keep a log of GPU hours per experiment for the appendix.",
    ));
    v.push(n(
        "Writing conventions",
        General,
        None,
        None,
        utc(2026, 10, 4, 11, 0),
        utc(2026, 10, 4, 11, 20),
        "British spelling. \"Retrieval-augmented\" with hyphen. Cite keys as `@key`, page numbers only for direct quotes.",
    ));
    // ★v21 "Organised reading notes" (4b): nine notes gained a working sentence.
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
    for note in v.iter_mut().filter(|n| V21_NOTES.contains(&n.title)) {
        note.body.push_str(&format!(
            "\n\nEdited while organising the reading notes: {} now feeds directly into the RQ2 comparison.",
            note.title
        ));
    }
    v
}
