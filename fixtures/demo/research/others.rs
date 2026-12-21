//! Small libraries of the other projects with papers (00G "312 papers in 4
//! projects", 00H "97 notes in 4 projects"): Seminar Paper (sparse vs. dense
//! retrieval), Bachelor's Thesis (legal search, 2024) and Workshop Paper (RAG under
//! distribution shift). Shared papers are byte-identical copies of the Master's
//! thesis files' metadata (same cite key), the rest is a set of plausible generated ones.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Duration, Utc};
use library::{Author, ReadingState};
use notes::NoteKind;
use tw_core::project::{CollectionDef, CollectionSpecial};

use super::catalog::{self, Row};
use super::notes::NoteSpec;
use super::text::Rng;
use super::{DemoLibrary, build_paper, default_plan, generated_highlights, reading, utc};

/// Unique papers across all projects (00B/00G) and notes (00B/00H).
pub const ALL_PAPERS: usize = 312;
pub const ALL_NOTES: usize = 97;

struct ProjectSpec {
    folder: &'static str,
    /// Keys shared with the Master's thesis.
    shared: &'static [&'static str],
    real: &'static str,
    generated: usize,
    topic: Topic,
    years: (i32, i32),
    collections: &'static [(&'static str, &'static str, Option<&'static str>)],
    notes: usize,
}

#[derive(Clone, Copy)]
enum Topic {
    Ir,
    Legal,
    Shift,
}

const SEMINAR_REAL: &str = r#"
ashcombe2016selecting|inproceedings|2016|CIKM|9912.10370|10.5555/2016.20000|5652--5661|12|Selecting supporting passages under small model budgets|Ashcombe, Xenia; Larkspur, Sven; Netherby, Dilip; Prescott, Omar
ballard2023learning|inproceedings|2023|ICTIR|9912.10407|10.5555/2023.20037|7267--7276|6|Learning to route open-domain question answering with cross-domain query plan under realistic workloads|Ballard, Esme; Rothwell, Xenia; Underhill, Ivo
bellweather2020multihop|inproceedings|2020|ACM TOIS|9912.10444|10.5555/2020.20074|2381--2390|11|Multi-hop search with local reranker|Bellweather, Lena; Zeller, Caspar
brattle2017indexes|inproceedings|2017|ECIR|9912.10481|10.5555/2017.20111|2802--2811|16|Indexes and evidence sets for multilingual search|Brattle, Tariq; Kovacs, Hana; Okafor, Tariq; Tanaka, Felix; Yamada, Quentin
corrigan2024document|inproceedings|2024|ACL|9912.10518|10.5555/2024.20148|6368--6377|10|Document ranking from evidence-aware query plans|Corrigan, Bruno; Vogel, Malik; Costa, Zara; Horvat, Katja
cresswell2021maintaining|inproceedings|2021|WSDM|9912.10555|10.5555/2021.20185|2485--2494|15|Maintaining indexes under tight latency budgets|Cresswell, Ines; Laurent, Sofia; Sorensen, Elena
dagnino2018cache|inproceedings|2018|SIGIR|9912.10592|10.5555/2018.20222|5852--5861|9|From cache to document collection: open-domain question answering|Dagnino, Piet; Brattle, Yusuf
dahlgren2025maintaining|inproceedings|2025|EMNLP|9912.10629|10.5555/2025.20259|3593--3602|14|Maintaining passage stores under changing corpora|Dahlgren, Wim; Galloway, Dario; Hollister, Olga; Kestrel, Zeno; Merriweather, Kofi
drayton2022compact|inproceedings|2022|CIKM|9912.10666|10.5555/2022.20296|1048--1057|8|Compact multi-hop search without uncertainty estimates|Drayton, Dilip; Lindqvist, Ines; Northcott, Tara; Quarles, Esme
dunsmore2019learning|inproceedings|2019|ICTIR|9912.10703|10.5555/2019.20333|3192--3201|13|Learning to route open-domain question answering with distributed document collection|Dunsmore, Kofi; Selwyn, Nils; Ulverston, Yara
elmsley2016supporting|inproceedings|2016|ACM TOIS|9912.10740|10.5555/2016.20370|305--314|7|Supporting passages for time-sensitive question answering under changing corpora|Elmsley, Sofia; Zorander, Sven
everhart2023indexes|inproceedings|2023|ECIR|9912.10777|10.5555/2023.20407|2992--3001|12|Indexes and provenance trails for table question answering|Everhart, Ada; Larsen, Xenia; Pereira, Ivo; Ueda, Ulla; Zielinski, Greta
fairbanks2020calibration|inproceedings|2020|ACL|9912.10814|10.5555/2020.20444|2270--2279|6|Calibration examples for long-document search under tight latency budgets|Fairbanks, Hugo; Wagner, Caspar; Dominguez, Nina; Jovanovic, Ada
falkner2017study|inproceedings|2017|WSDM|9912.10851|10.5555/2017.20481|5485--5494|11|A study of retrieved passages in scientific claim checking|Falkner, Olga; Moreau, Hana; Valdez, Tariq
fenwick2024compressing|inproceedings|2024|SIGIR|9912.10888|10.5555/2024.20518|1143--1152|16|Compressing retrieved passages for code search|Fenwick, Vera; Corrigan, Malik
ferraro2021calibration|inproceedings|2021|EMNLP|9912.10925|10.5555/2021.20555|4166--4175|10|Calibration examples for low-resource search under long documents|Ferraro, Caspar; Garrow, Sofia; Ingleby, Elena; Kirkland, Piet; Nakamura, Amara
"#;

const BACHELOR_REAL: &str = r#"
marlow2015budgeted|inproceedings|2015|Artificial Intelligence and Law|9912.11480|10.5555/2015.20000|1807--1816|8|Budgeted provenance trails for low-resource search|Marlow, Hana; Dagnino, Sven
merriweather2022reranker|inproceedings|2022|JURIX|9912.11517|10.5555/2022.20037|2406--2415|13|Reranker sharding for time-sensitive question answering|Merriweather, Omar; Halloran, Xenia; Jarvis, Ivo; Lindqvist, Ulla; Northcott, Greta
nakamura2019scoring|inproceedings|2019|ICAIL|9912.11554|10.5555/2019.20074|4956--4965|7|Scoring retrieved passages for scientific claim checking|Nakamura, Wanda; Netherby, Caspar; Pemberton, Nina; Selwyn, Ada
netherby2016routing|inproceedings|2016|ECIR|9912.11591|10.5555/2016.20111|4336--4345|12|Routing tables and supporting passages for scientific claim checking|Netherby, Elena; Thornbury, Hana; Wexford, Tariq
northcott2023shards|inproceedings|2023|ACL|9912.11628|10.5555/2023.20148|4188--4197|6|Shards and provenance trails for scientific claim checking|Northcott, Leo; Chaudhry, Malik
oakhurst2020citation|inproceedings|2020|EMNLP|9912.11665|10.5555/2020.20185|7678--7687|11|Citation trails for document ranking under federated collections|Oakhurst, Sven; Nyberg, Sofia; Silva, Elena; Wagner, Piet; Dominguez, Amara
ollerton2017study|inproceedings|2017|NLLP Workshop|9912.11702|10.5555/2017.20222|1400--1409|16|A study of retrieved passages in passage ranking|Ollerton, Zeno; Bakker, Yusuf; Gagnon, Jonas; Moreau, Umberto
pemberton2024passage|inproceedings|2024|Artificial Intelligence and Law|9912.11739|10.5555/2024.20259|1564--1573|10|Passage stores and citation trails for patent search|Pemberton, Gioia; Rossi, Dario; Abernathy, Olga
prescott2021transparent|inproceedings|2021|JURIX|9912.11776|10.5555/2021.20296|1095--1104|15|A transparent passage store for time-sensitive question answering|Prescott, Nina; Dahlgren, Ines
quarles2018learning|inproceedings|2018|ICAIL|9912.11813|10.5555/2018.20333|144--153|9|Learning to route time-sensitive question answering with local passage store|Quarles, Vikram; Hargrove, Nils; Jessup, Yara; Marlow, June; Oakhurst, Vikram
ravenscroft2015passage|inproceedings|2015|ECIR|9912.11850|10.5555/2015.20370|3863--3872|14|Passage store maintenance for open-domain question answering|Ravenscroft, Dario; Netherby, Sven; Prescott, Dilip; Stanhope, Omar
rothwell2022study|inproceedings|2022|ACL|9912.11887|10.5555/2022.20407|5784--5793|8|A study of citation trails in scientific claim checking|Rothwell, Katja; Underhill, Xenia; Whitlock, Ivo
"#;

const WORKSHOP_REAL: &str = r#"
nagy2019efficient|inproceedings|2019|Findings of EMNLP|9912.12960|10.5555/2019.20000|5363--5372|10|Efficient open-domain question answering without uncertainty estimates|Nagy, Nils; Everhart, Sven
nyberg2018citation|inproceedings|2018|TACL|9912.12997|10.5555/2018.20037|4824--4833|15|Citation trails for open-domain question answering under small model budgets under realistic workloads|Nyberg, Umberto; Jarvis, Xenia; Lindqvist, Ivo; Northcott, Ulla; Quarles, Greta
okafor2026verifying|inproceedings|2026|NAACL|9912.13034|10.5555/2026.20074|6492--6501|9|Verifying retrieved passages in time-sensitive question answering|Okafor, Beatriz; Pemberton, Caspar; Selwyn, Nina; Ulverston, Ada
pereira2025provenance|inproceedings|2025|ACL|9912.13071|10.5555/2025.20111|6921--6930|14|How provenance trails change scientific claim checking|Pereira, Ivo; Wexford, Hana; Zorander, Tariq
rahman2024document|inproceedings|2024|EMNLP|9912.13108|10.5555/2024.20148|7581--7590|8|Document summaries for long-document search under changing corpora|Rahman, Priya; Hansen, Malik
sato2023verifying|inproceedings|2023|EACL|9912.13145|10.5555/2023.20185|6798--6807|13|Verifying query expansions in open-domain question answering|Sato, Yusuf; Silva, Sofia; Wagner, Elena; Dominguez, Piet; Jovanovic, Amara
silva2022learning|inproceedings|2022|COLING|9912.13182|10.5555/2022.20222|7857--7866|7|Learning to route open-domain question answering with modular passage store under realistic workloads|Silva, Felix; Gagnon, Yusuf; Moreau, Jonas; Valdez, Umberto
tanaka2021compressing|inproceedings|2021|Findings of EMNLP|9912.13219|10.5555/2021.20259|6570--6579|12|Compressing provenance trails for code search|Tanaka, Mira; Abernathy, Dario; Corrigan, Olga
ueda2020calibration|inproceedings|2020|TACL|9912.13256|10.5555/2020.20296|935--944|6|How calibration examples change scientific claim checking|Ueda, Tara; Fairbanks, Ines
vargas2019learning|inproceedings|2019|NAACL|9912.13293|10.5555/2019.20333|743--752|11|Learning to route multilingual search with memory-efficient passage store|Vargas, Amara; Jessup, Nils; Marlow, Yara; Oakhurst, June; Ravenscroft, Vikram
vogel2018faithful|inproceedings|2018|ACL|9912.13330|10.5555/2018.20370|6222--6231|16|A faithful uncertainty estimate for multilingual search|Vogel, Hana; Prescott, Sven; Stanhope, Dilip; Vandermeer, Omar
wagner2026study|inproceedings|2026|EMNLP|9912.13367|10.5555/2026.20407|1528--1537|10|A study of document summaries in time-sensitive question answering|Wagner, Omar; Whitlock, Xenia; Avelar, Ivo
yamada2025learning|inproceedings|2025|EACL|9912.13404|10.5555/2025.20444|1144--1153|15|Learning to route table question answering with transparent passage store under realistic workloads|Yamada, Wanda; Ibrahim, Caspar
zielinski2024verifying|inproceedings|2024|COLING|9912.13441|10.5555/2024.20481|139--148|9|Verifying calibration examples in low-resource search|Zielinski, Elena; Tanaka, Hana; Yamada, Tariq; Esposito, Felix; Kowalski, Quentin
bakker2023selecting|inproceedings|2023|Findings of EMNLP|9912.13478|10.5555/2023.20518|6340--6349|14|Selecting document summaries under streaming updates|Bakker, Leo; Horvat, Malik; Novak, Zara; Weber, Katja
costa2022routing|inproceedings|2022|TACL|9912.13515|10.5555/2022.20555|3013--3022|8|From routing table to shard: long-document search|Costa, Sven; Ashcombe, Sofia; Cresswell, Elena
dominguez2021learning|inproceedings|2021|NAACL|9912.13552|10.5555/2021.20592|4974--4983|13|Learning to route time-sensitive question answering with query-aware routing table under realistic workloads|Dominguez, Zeno; Falkner, Yusuf
"#;

const SPECS: &[ProjectSpec] = &[
    ProjectSpec {
        folder: "sparse-vs-dense-retrieval",
        shared: &[
            "abernathy2020selecting",
            "ashcombe2017layered",
            "ballard2020twotower",
            "dahlgren2020tokenlevel",
            "fenwick2009weighted",
            "falkner2021crossdomain",
            "thornbury2021passage",
            "tregarth2022rethinking",
            "underhill2021routing",
            "ulverston2021evidence",
            "hollister2022selecting",
            "yardley2019selecting",
            "yarrow2020learning",
            "selwyn2019passage",
            "stanhope2020scientific",
            "galloway2021learning",
            "garrow2022selecting",
            "zeller2016study",
        ],
        real: SEMINAR_REAL,
        generated: 46,
        topic: Topic::Ir,
        years: (2016, 2025),
        collections: &[
            ("sparse", "Sparse", Some("#2F6BEB")),
            ("dense", "Dense", Some("#7FA3F2")),
            ("to-read", "To Read", None),
        ],
        notes: 20,
    },
    ProjectSpec {
        folder: "neural-ranking-legal-search",
        shared: &["ashcombe2017layered", "iversen2019rethinking", "selwyn2019passage"],
        real: BACHELOR_REAL,
        generated: 51,
        topic: Topic::Legal,
        years: (2015, 2024),
        collections: &[("legal-nlp", "Legal NLP", Some("#2F6BEB")), ("ranking", "Ranking", Some("#7FA3F2"))],
        notes: 18,
    },
    ProjectSpec {
        folder: "rag-under-distribution-shift",
        shared: &[
            "drayton2024stresstesting",
            "dunsmore2023external",
            "jessup2019maintaining",
            "kestrel2017uncertainty",
        ],
        real: WORKSHOP_REAL,
        generated: 42,
        topic: Topic::Shift,
        years: (2018, 2026),
        collections: &[
            ("datasets", "Datasets", Some("#7FA3F2")),
            ("robustness", "Robustness", Some("#2F6BEB")),
            ("to-read", "To Read", None),
        ],
        notes: 13,
    },
];

/// Project period (const fns can't build dates; keep them here).
fn period(folder: &str) -> (DateTime<Utc>, DateTime<Utc>) {
    match folder {
        "sparse-vs-dense-retrieval" => (utc(2026, 10, 12, 14, 30), utc(2026, 11, 3, 14, 0)),
        "neural-ranking-legal-search" => (utc(2024, 3, 1, 10, 0), utc(2024, 7, 10, 18, 0)),
        _ => (utc(2026, 9, 15, 10, 30), utc(2026, 10, 27, 18, 0)),
    }
}

const FAMILIES: &[&str] = &[
    "Müller",
    "Schmidt",
    "Wang",
    "Li",
    "Zhang",
    "Kumar",
    "Rossi",
    "Garcia",
    "Novak",
    "Kim",
    "Park",
    "Tanaka",
    "Silva",
    "Dubois",
    "Jansen",
    "Nowak",
    "Ivanova",
    "Cohen",
    "Haddad",
    "Okafor",
    "Larsen",
    "Becker",
    "Fischer",
    "Moreau",
    "Chen",
    "Liu",
    "Sato",
    "Gupta",
    "Andersson",
    "Costa",
    "Yilmaz",
    "Petrov",
    "Martin",
    "Lindqvist",
];
const GIVEN: &[&str] = &[
    "Anna", "Lukas", "Wei", "Mei", "Priya", "Marco", "Elena", "Jonas", "Sofia", "Daniel", "Hana", "Yuki", "Ana",
    "Pierre", "Lotte", "Marta", "Olga", "Noam", "Rami", "Chinedu", "Ingrid", "Felix", "Clara", "Tomás", "Aisha",
];

fn topic_words(t: Topic) -> (&'static [&'static str], &'static [&'static str], &'static [&'static str]) {
    match t {
        Topic::Ir => (
            &[
                "Sparse Lexical Representations",
                "Learned Term Weighting",
                "Dense Passage Encoders",
                "Late Interaction",
                "Query Expansion",
                "Document Expansion",
                "Hybrid Lexical-Dense Ranking",
                "Inverted Index Pruning",
                "Product Quantization",
                "Ranker Distillation",
                "Hard Negative Mining",
                "Pseudo-Relevance Feedback",
                "Multi-Vector Encoders",
                "Cross-Encoder Re-Ranking",
                "Vocabulary Mismatch",
            ],
            &[
                "First-Stage Ranking",
                "Passage Search",
                "Ad Hoc Search",
                "Zero-Shot Search",
                "Web Search",
                "Conversational Search",
                "Entity Search",
                "Question Answering",
            ],
            &["SIGIR", "ECIR", "CIKM", "WSDM", "ACM TOIS", "EMNLP", "ACL", "ICTIR"],
        ),
        Topic::Legal => (
            &[
                "Domain-Adapted Cedar",
                "Long-Document Transformers",
                "Citation Graphs",
                "Statute Matching",
                "Prior Case Search",
                "Argument Mining",
                "Paragraph-Level Interaction",
                "Lexical Baselines",
                "Cross-Lingual Transfer",
                "Legal Summarization",
                "Weak Supervision",
                "Re-Ranking",
            ],
            &[
                "German Court Decisions",
                "Legal Question Answering",
                "Case Law Search",
                "Contract Review",
                "Statute Search",
                "Judgment Prediction",
                "Patent Search",
            ],
            &["ICAIL", "JURIX", "Artificial Intelligence and Law", "NLLP Workshop", "EMNLP", "ACL", "ECIR"],
        ),
        Topic::Shift => (
            &[
                "Domain Adaptation",
                "Test-Time Adaptation",
                "Temporal Drift",
                "Synthetic Query Generation",
                "Retriever Fine-Tuning",
                "Corpus Updates",
                "Calibration",
                "Abstention",
                "Continual Pre-Training",
                "Counterfactual Evidence",
                "Out-of-Distribution Detection",
            ],
            &[
                "Biomedical QA",
                "Financial QA",
                "Open-Domain QA",
                "Time-Sensitive Questions",
                "Scientific Claim Checking",
                "Multilingual QA",
                "Long-Tail Entities",
            ],
            &["EMNLP", "ACL", "NAACL", "TACL", "Findings of EMNLP", "COLING", "EACL"],
        ),
    }
}

const PATTERNS: &[&str] = &[
    "{a} {m} for {t}",
    "{m} for {t}: An Empirical Study",
    "Revisiting {m} in {t}",
    "On the Robustness of {m} for {t}",
    "Towards {a} {t} with {m}",
    "{m} Meets {t}",
    "When Does {m} Help {t}?",
];
const ADJ: &[&str] =
    &["Efficient", "Robust", "Scalable", "Simple", "Contrastive", "Compact", "Interpretable", "Unsupervised"];
const STOP: &[&str] = &[
    "a",
    "an",
    "the",
    "on",
    "of",
    "for",
    "to",
    "in",
    "and",
    "with",
    "via",
    "is",
    "are",
    "how",
    "what",
    "when",
    "towards",
    "from",
    "by",
    "does",
    "meets",
    "revisiting",
];

fn ascii_fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'ä' | 'á' | 'à' => "a".chars().collect::<Vec<_>>(),
            'ö' | 'ó' => vec!['o'],
            'ü' => vec!['u'],
            'ß' => vec!['s', 's'],
            'é' | 'è' => vec!['e'],
            'ç' => vec!['c'],
            'ı' | 'í' => vec!['i'],
            c => vec![c],
        })
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `n` plausible papers on `topic`, keys unique against `taken`.
fn generated_rows(folder: &str, topic: Topic, n: usize, years: (i32, i32), taken: &mut BTreeSet<String>) -> Vec<Row> {
    let (methods, tasks, venues) = topic_words(topic);
    let mut r = Rng::of(&format!("{folder}/papers"));
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        let title = r
            .pick(PATTERNS)
            .replace("{a}", r.clone().pick(ADJ))
            .replace("{m}", r.pick(methods))
            .replace("{t}", r.pick(tasks));
        let title = {
            let mut c = title.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        };
        r.next_u64();
        let year = years.0 + r.below((years.1 - years.0 + 1) as u64) as i32;
        let n_auth = 2 + r.below(4) as usize;
        let authors: Vec<Author> = (0..n_auth)
            .map(|_| Author { family: (*r.pick(FAMILIES)).into(), given: Some((*r.pick(GIVEN)).into()) })
            .collect();
        let word = title
            .split(|c: char| !c.is_alphanumeric())
            .find(|w| !w.is_empty() && !STOP.contains(&w.to_lowercase().as_str()))
            .unwrap_or("paper");
        let base = format!("{}{year}{}", ascii_fold(&authors[0].family), ascii_fold(word));
        let mut key = base.clone();
        let mut suffix = b'b';
        while taken.contains(&key) {
            key = format!("{base}{}", suffix as char);
            suffix += 1;
        }
        if out.iter().any(|x: &Row| x.title == title) {
            continue;
        }
        taken.insert(key.clone());
        let venue = *r.pick(venues);
        let journal = matches!(venue, "ACM TOIS" | "Artificial Intelligence and Law" | "TACL");
        let pdf_pages = r.range(6, 16) as u32;
        let start = r.range(1, 900) as u32;
        let yy = (year % 100) as u32;
        let arxiv = format!("{yy:02}{:02}.{:05}", 1 + r.below(12), r.range(1000, 19999));
        out.push(Row {
            key: Box::leak(key.into_boxed_str()),
            entry_type: if journal { "article" } else { "inproceedings" },
            year,
            venue,
            arxiv: Some(Box::leak(arxiv.into_boxed_str())),
            doi: None,
            pages: Some(Box::leak(format!("{start}--{}", start + pdf_pages).into_boxed_str())),
            pdf_pages,
            title: Box::leak(title.into_boxed_str()),
            authors,
        });
    }
    out
}

const NOTE_TEMPLATES: &[&str] = &[
    "Main claim: {t}. Worth a paragraph in the comparison section.",
    "Key numbers are in Table 2. Check whether they use the same split as the others.",
    "Good overview figure — redraw it for the slides.",
    "Weak baseline choice; mention it as a limitation.",
    "Same setup as the paper above, different conclusion. Why?",
    "Follow-up question for the next meeting: does this hold for German data?",
    "Code available, easy to reproduce on one GPU.",
];

/// Library of another project (`None` = no library for this folder).
pub fn library(folder: &str) -> Option<DemoLibrary> {
    let spec = SPECS.iter().find(|s| s.folder == folder)?;
    let (from, to) = period(folder);
    let master = super::masters::library_rows();
    let mut taken: BTreeSet<String> = all_fixed_keys();
    let mut rows: Vec<Row> = spec
        .shared
        .iter()
        .map(|k| master.iter().find(|r| r.key == *k).expect("shared key in Master's library").clone())
        .collect();
    rows.extend(catalog::parse(spec.real));
    // Generated keys must not collide with other projects' generated keys either.
    for other in SPECS.iter().take_while(|s| s.folder != folder) {
        for r in generated_rows(other.folder, other.topic, other.generated, other.years, &mut taken.clone()) {
            taken.insert(r.key.to_string());
        }
    }
    rows.extend(generated_rows(folder, spec.topic, spec.generated, spec.years, &mut taken));

    let span = (to - from).num_minutes().max(1) as u64;
    let mut lib = DemoLibrary {
        collections: spec
            .collections
            .iter()
            .map(|(id, name, color)| CollectionDef {
                id: (*id).into(),
                name: (*name).into(),
                color: color.map(Into::into),
                special: (*id == "to-read").then_some(CollectionSpecial::Queue),
            })
            .collect(),
        ..Default::default()
    };
    let submitted = folder == "neural-ranking-legal-search";
    let mut queue = 0u32;
    for (i, r) in rows.iter().enumerate() {
        let mut rng = Rng::of(&format!("{folder}/{}", r.key));
        let added =
            from + Duration::minutes((rng.below(span) / 2 + (i as u64 * span) / (2 * rows.len() as u64)) as i64);
        let mut plan = default_plan(r, added);
        if let Some(a) = super::masters::abstract_of(r.key) {
            plan.abstract_text = a.into();
        }
        let col = &spec.collections[i % spec.collections.len().min(2)];
        if rng.chance(70) {
            plan.collections.push(col.0.into());
        }
        let done = submitted || rng.chance(55);
        let pages = r.pdf_pages;
        if done {
            let opened = (added + Duration::days(rng.range(1, 12) as i64)).min(to);
            plan.reading = reading(ReadingState::Done, pages - 1, pages, Some(100), Some(opened), pages as u64 * 120);
            let n = rng.range(0, 9) as usize;
            if n > 0 {
                plan.highlights = generated_highlights(&format!("{folder}/{}", r.key), n, pages - 1, added, opened, 15);
            }
        } else if spec.collections.iter().any(|c| c.0 == "to-read") && rng.chance(30) {
            queue += 1;
            plan.collections.push("to-read".into());
            plan.reading.queue_position = Some(queue);
        }
        let note = plan.note.clone();
        let paper = build_paper(r, plan, &mut lib.pdfs);
        if let Some(file) = super::paper_note_file(r, &note) {
            lib.notes.push(file);
        }
        lib.papers.push(paper);
    }

    // Notes.
    let mut notes: Vec<NoteSpec> = Vec::new();
    if folder == "sparse-vs-dense-retrieval" {
        notes.push(NoteSpec {
            title: "BM25 still wins on rare entities",
            kind: NoteKind::Idea,
            paper: None,
            page: None,
            highlight: None,
            pinned: false,
            created: utc(2026, 11, 2, 8, 30),
            updated: utc(2026, 11, 2, 9, 10),
            links: Vec::new(),
            body: "Sparse retrieval beats Dune on long-tail names. Use it as the survey’s opening example.\n\nSee @vogel2018faithful in the workshop library and @falkner2021crossdomain.".into(),
        });
    }
    let mut r = Rng::of(&format!("{folder}/notes"));
    let mut k = 0;
    while notes.len() < spec.notes {
        let paper = &lib.papers[(k * 7 + 3) % lib.papers.len()];
        k += 1;
        let kind = match k % 6 {
            0 => NoteKind::Idea,
            1 if !submitted => NoteKind::Supervisor,
            5 => NoteKind::General,
            _ => NoteKind::Paper,
        };
        let created = from + Duration::minutes(r.below(span) as i64);
        let updated = (created + Duration::hours(r.range(1, 72) as i64)).min(to);
        let short = paper.title.split(':').next().unwrap_or(&paper.title).trim().to_string();
        let (title, body): (String, String) = match kind {
            NoteKind::Paper => (
                short.clone(),
                r.pick(NOTE_TEMPLATES).replace("{t}", &short.to_lowercase()),
            ),
            NoteKind::Idea => (format!("Idea: {}", short.to_lowercase()), format!("Could {} work for my setting? Try it on a small sample first.", short.to_lowercase())),
            NoteKind::Supervisor => (format!("Meeting notes #{k}"), "Agreed on the outline. Next: draft the comparison section and send it a week before the meeting.".into()),
            NoteKind::General => (format!("To do #{k}"), "- [x] Collect the main references\n- [ ] Write the related-work paragraph\n- [ ] Check the citation style".into()),
        };
        notes.push(NoteSpec {
            title: Box::leak(title.into_boxed_str()),
            kind,
            paper: (kind == NoteKind::Paper).then(|| &*Box::leak(paper.citekey.clone().into_boxed_str())),
            page: (kind == NoteKind::Paper).then_some(1),
            highlight: None,
            pinned: false,
            created,
            updated,
            links: Vec::new(),
            body,
        });
    }
    lib.notes = notes.iter().map(|n| n.render()).collect();
    Some(lib)
}

/// Keys of the Master's library and the real papers of every project.
fn all_fixed_keys() -> BTreeSet<String> {
    let mut s: BTreeSet<String> = super::masters::library_rows().iter().map(|r| r.key.to_string()).collect();
    for spec in SPECS {
        s.extend(catalog::parse(spec.real).iter().map(|r| r.key.to_string()));
    }
    s
}

/// Unique cite keys per project folder (for the 00G count).
pub fn keys_by_project() -> BTreeMap<&'static str, Vec<String>> {
    let mut m = BTreeMap::new();
    m.insert("masters-thesis", super::masters::library_rows().iter().map(|r| r.key.to_string()).collect());
    for s in SPECS {
        let lib = library(s.folder).expect("spec");
        m.insert(s.folder, lib.papers.iter().map(|p| p.citekey.clone()).collect());
    }
    m
}

/// Folders with a demo library (besides the Master's thesis).
pub fn folders() -> impl Iterator<Item = &'static str> {
    SPECS.iter().map(|s| s.folder)
}
