//! Deterministic prose for the demo: highlight sentences, highlight notes, filler
//! text for placeholder PDFs, abstracts. A tiny seeded PRNG (splitmix64) keeps
//! every run byte-identical. The generated prose never contains "granularity"
//! (07B/00F: only the notes and highlights the designs show match that word).

/// splitmix64.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// Seeded from a string (cite key, project …).
    pub fn of(s: &str) -> Self {
        Rng::new(fnv(s))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n.max(1)
    }

    pub fn range(&mut self, lo: u64, hi_inclusive: u64) -> u64 {
        lo + self.below(hi_inclusive - lo + 1)
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }

    /// True with probability `p` percent.
    pub fn chance(&mut self, p: u64) -> bool {
        self.below(100) < p
    }
}

/// FNV-1a.
pub fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

const MODELS: &[&str] = &[
    "the retriever",
    "the reader",
    "the generator",
    "the dual encoder",
    "the cross-encoder",
    "the re-ranker",
    "the base model",
    "the fine-tuned model",
    "the frozen language model",
    "our method",
    "the proposed model",
    "the baseline",
];
const DATASETS: &[&str] = &[
    "Natural Questions",
    "TriviaQA",
    "HotpotQA",
    "PopQA",
    "ASQA",
    "FEVER",
    "WEBPASSAGE",
    "BioASQ",
    "WebQuestions",
    "ELI5",
    "the Rook benchmark",
    "the Tundra collection",
];
const METRICS: &[&str] =
    &["exact match", "recall@20", "nDCG@10", "MRR@10", "accuracy", "F1", "citation precision", "Pinpoint"];
const COMPONENTS: &[&str] = &[
    "the passage index",
    "the query encoder",
    "the document encoder",
    "the context window",
    "the top-k passages",
    "the negative samples",
    "the training signal",
    "the decoding step",
    "the prompt",
    "the memory",
];
const EFFECTS: &[&str] = &[
    "improves robustness to distracting passages",
    "reduces hallucinated entities",
    "lowers the cost per query",
    "makes the answers easier to verify",
    "helps most on rare entities",
    "transfers to unseen domains",
    "closes most of the gap to much larger models",
    "keeps the index small enough for a single GPU",
];

/// Templates for highlighted sentences: `{m}` model, `{d}` dataset, `{d2}` second
/// dataset, `{x}` metric, `{c}` component, `{e}` effect, `{n}` number, `{k}` small number.
const HIGHLIGHT_TEMPLATES: &[&str] = &[
    "On {d}, {m} improves {x} by {n} points over the strongest baseline.",
    "We find that {c} matters more than model size for knowledge-intensive questions.",
    "Training with hard negatives {e}.",
    "Performance degrades sharply when {c} contains passages that only share surface overlap with the question.",
    "A simple ablation shows that removing {c} costs {n} points of {x}.",
    "Most errors come from questions about entities that are rare in the pre-training corpus.",
    "Updating {c} requires no retraining: the model reads the new documents at inference time.",
    "{m} is trained end to end, so the supervision signal reaches {c} only through the final answer.",
    "Using {k} passages instead of one {e}.",
    "The gains are largest on {d}, where answers require combining evidence from several documents.",
    "We observe diminishing returns beyond {k} passages; additional context mostly adds noise.",
    "Human raters preferred the grounded answers in {n}% of the cases.",
    "Unlike prior work, we do not assume that every question benefits from external evidence.",
    "Calibrating {m} on held-out data {e}.",
    "Our analysis suggests that {m} learns to ignore {c} when it is confident about the answer.",
    "Zero-shot transfer to {d2} remains challenging: {x} drops by {n} points.",
    "The index covers {n} million passages of 100 words each.",
    "Latency is dominated by {c}, not by the nearest-neighbour search.",
    "When the evidence contradicts the model's parametric knowledge, it often follows the evidence.",
    "We release the code, the trained checkpoints and {c} to support future work.",
    "Results on {d} and {d2} show the same trend, which suggests the effect is not dataset specific.",
    "{m} attributes {n}% of its claims to a supporting passage.",
    "The model abstains when none of the passages supports an answer, which {e}.",
    "We measure faithfulness separately from correctness, since a correct answer can still be unsupported.",
    "Scaling {c} from one to {k} billion tokens {e}.",
    "Errors in {c} propagate: a wrong first passage is rarely corrected later in the answer.",
    "Our method needs only {k} labelled examples per task.",
    "Compared with fine-tuning, prompting {m} {e}.",
    "We report {x} on {d} because it penalises answers that are fluent but unsupported.",
    "Long inputs are not used uniformly: information in the middle of {c} is often overlooked.",
    "Distilling the reader's attention into {m} {e}.",
    "The trade-off between quality and cost is controlled by a single threshold.",
];

const HIGHLIGHT_NOTES: &[&str] = &[
    "Good baseline number for Table 4.1.",
    "Compare with Tessera @corrigan2024segmentlevel.",
    "Use in Ch 4 to motivate the cost metric.",
    "Same observation as Lost in the Middle @brattle2024input.",
    "Check: do they tune k per dataset?",
    "Quote this in the related work section.",
    "Counter-argument for the discussion chapter.",
    "Ask Prof. Weber if this counts as adaptive.",
    "Exactly the failure case RQ2 targets.",
    "Numbers differ from the leaderboard: different split?",
    "Nice framing for the introduction.",
    "Relevant for the latency baseline.",
];

const FILLER: &[&str] = &[
    "We follow the standard setup and report results on the official development split.",
    "All models are trained with the same budget to make the comparison fair.",
    "Implementation details and hyper-parameters are listed in the appendix.",
    "Table 2 summarises the main results.",
    "We use the December 2018 Wikipedia dump, split into disjoint passages.",
    "The query and passage encoders share the same architecture but not their weights.",
    "During training, the other examples in the batch serve as negatives.",
    "At test time, the index is searched with maximum inner product search.",
    "We use beam search with a beam size of four for all generation experiments.",
    "Each configuration is run with three random seeds; we report the mean.",
    "Figure 3 shows how the results change with the number of passages.",
    "These findings are consistent with earlier work on open-domain question answering.",
    "We leave a more detailed analysis of these cases to future work.",
    "The remaining errors are mostly due to ambiguous or underspecified questions.",
    "For a fair comparison, all baselines use the same passage collection.",
    "Our implementation builds on publicly available libraries.",
    "The training data contains question-answer pairs but no passage labels.",
    "We truncate inputs to the maximum length supported by the model.",
    "Answers are normalised by lower-casing and removing punctuation and articles.",
    "Statistical significance is assessed with a paired bootstrap test.",
];

const ABSTRACT_OPENERS: &[&str] = &[
    "Large language models store a surprising amount of knowledge in their parameters, but they cannot easily update it or cite where it came from.",
    "Knowledge-intensive tasks require models to access information that is rare, recent or specific to a domain.",
    "Open-domain question answering requires finding a small amount of evidence in a very large collection of documents.",
    "Neural language models produce fluent text that is not always supported by evidence.",
    "Search and generation are increasingly combined in a single system.",
];
const ABSTRACT_RESULTS: &[&str] = &[
    "Experiments on {d} and {d2} show consistent improvements over strong baselines.",
    "Our approach is simple, needs no task-specific architecture and {e}.",
    "On {d}, it improves {x} by {n} points while using fewer parameters.",
    "A detailed analysis shows where the method helps and where it still fails.",
];

fn fill(t: &str, r: &mut Rng) -> String {
    let d = *r.pick(DATASETS);
    let mut d2 = *r.pick(DATASETS);
    if d2 == d {
        d2 = DATASETS[(DATASETS.iter().position(|x| *x == d).unwrap_or(0) + 1) % DATASETS.len()];
    }
    let out = t
        .replace("{m}", r.pick(MODELS))
        .replace("{d2}", d2)
        .replace("{d}", d)
        .replace("{x}", r.pick(METRICS))
        .replace("{c}", r.pick(COMPONENTS))
        .replace("{e}", r.pick(EFFECTS))
        .replace("{n}", &r.range(2, 31).to_string())
        .replace("{k}", &r.range(2, 20).to_string());
    capitalize(&out)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The `i`-th highlighted sentence of a paper (distinct within the paper).
pub fn highlight_sentence(key: &str, i: usize) -> String {
    let mut r = Rng::of(&format!("{key}/hl/{i}"));
    let base = fnv(key) as usize;
    let t = HIGHLIGHT_TEMPLATES[(base + i * 7) % HIGHLIGHT_TEMPLATES.len()];
    fill(t, &mut r)
}

pub fn highlight_note(key: &str, i: usize) -> String {
    let mut r = Rng::of(&format!("{key}/note/{i}"));
    (*r.pick(HIGHLIGHT_NOTES)).to_string()
}

/// A filler paragraph of `n` sentences.
pub fn filler(seed: &str, n: usize) -> String {
    let mut r = Rng::of(seed);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(if r.chance(35) { fill(r.pick(HIGHLIGHT_TEMPLATES), &mut r) } else { (*r.pick(FILLER)).to_string() });
    }
    out.join(" ")
}

pub fn abstract_for(key: &str, title: &str) -> String {
    let mut r = Rng::of(&format!("{key}/abstract"));
    let opener = *r.pick(ABSTRACT_OPENERS);
    let t = title.split(':').next().unwrap_or(title).trim();
    let r1 = fill(r.pick(ABSTRACT_RESULTS), &mut r);
    format!(
        "{opener} This paper introduces {t}, studies its behaviour across several benchmarks and compares it with established approaches. {r1}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_never_granularity() {
        assert_eq!(highlight_sentence("a", 3), highlight_sentence("a", 3));
        for i in 0..200 {
            let s = format!("{}{}{}", highlight_sentence("k", i), highlight_note("k", i), filler(&i.to_string(), 4));
            assert!(!s.to_lowercase().contains("granularity"), "{s}");
        }
    }
}
