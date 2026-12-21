//! Bibliographic catalogue of the demo libraries: one paper per line,
//! `key|entry type|year|venue|arXiv id|DOI|pages|PDF pages|title|authors` with
//! authors as `Family, Given; Family, Given`. Every paper is fictional (see `FICTIONAL.md`);
//! the papers named in the Paper artboards come first with the invented values shown there.

use library::Author;

#[derive(Debug, Clone)]
pub struct Row {
    pub key: &'static str,
    pub entry_type: &'static str,
    pub year: i32,
    pub venue: &'static str,
    pub arxiv: Option<&'static str>,
    pub doi: Option<&'static str>,
    pub pages: Option<&'static str>,
    pub pdf_pages: u32,
    pub title: &'static str,
    pub authors: Vec<Author>,
}

fn opt(s: &'static str) -> Option<&'static str> {
    (!s.is_empty()).then_some(s)
}

pub fn parse(table: &'static str) -> Vec<Row> {
    table
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let f: Vec<&'static str> = line.split('|').map(str::trim).collect();
            assert_eq!(f.len(), 10, "catalog row: {line}");
            Row {
                key: f[0],
                entry_type: f[1],
                year: f[2].parse().expect("year"),
                venue: f[3],
                arxiv: opt(f[4]),
                doi: opt(f[5]),
                pages: opt(f[6]),
                pdf_pages: f[7].parse().expect("pdf pages"),
                title: f[8],
                authors: f[9]
                    .split(';')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .map(|a| match a.split_once(", ") {
                        Some((family, given)) => Author { family: family.into(), given: Some(given.into()) },
                        None => Author { family: a.into(), given: None },
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The Master's thesis library (128 papers).
pub const MASTERS: &str = r#"
# Named in the artboards (01A, 01B, 01C, 01D, 01E, 02A, 03I, 08A, 08B, 00G, 01G)
abernathy2020selecting|inproceedings|2020|NeurIPS|9912.10000|10.5555/2020.5557|4452--4467|19|Selecting Evidence before Writing Grounded Answers|Abernathy, Dario; Ferraro, Sven; Hargrove, Dilip; Jessup, Omar; Marlow, Bruno; Oakhurst, Mira; Ravenscroft, Xenia; Thornbury, Ivo; Wexford, Ulla; Zorander, Greta; Duarte, Rosa; Jung, Caspar
ashcombe2017layered|inproceedings|2017|NeurIPS|||1672--1682|11|Layered Query-Key Networks for Sequence Transduction|Ashcombe, Katja; Larkspur, Xenia; Netherby, Ivo; Prescott, Ulla; Stanhope, Greta; Vandermeer, Rosa; Yarrow, Caspar; Chaudhry, Nina
ballard2020twotower|inproceedings|2020|EMNLP|9912.10274|10.5555/2020.1857|6372--6384|25|Two-Tower Models for Open-Domain Passage Search|Ballard, Rosa; Rothwell, Caspar; Underhill, Nina; Whitlock, Ada; Avelar, Leo; Engel, Wim; Keller, Hana; Nyberg, Tariq
bellweather2020hidden|inproceedings|2020|ICML|9912.10411||6001--6010|15|Hidden Index Lookup during Language Model Pre-Training|Bellweather, Yara; Zeller, Hana; Delgado, Tariq; Ibrahim, Felix; Mensah, Quentin
brattle2024input|article|2024|TACL|9912.10548|10.5555/2024.1354|6791--6807|17|How Input Order Changes Evidence Use|Brattle, Farid; Kovacs, Malik; Okafor, Zara; Tanaka, Katja; Yamada, Vera; Esposito, Gioia; Kowalski, Sofia
corrigan2024segmentlevel|inproceedings|2024|ICLR|9912.10685||320--349|20|Segment-Level Checking for Grounded Answer Generation|Corrigan, Malik; Vogel, Sofia; Costa, Elena; Horvat, Piet; Novak, Amara
cresswell2022conditioning|inproceedings|2022|ICML|9912.10822|||28|Conditioning Text Generation on a Huge Document Store|Cresswell, Ulla; Laurent, Yusuf; Sorensen, Jonas; Ashcombe, Umberto; Dagnino, Farid; Elmsley, Rui; Ferraro, Dario; Hargrove, Olga; Jessup, Zeno; Marlow, Kofi; Oakhurst, Wanda; Ravenscroft, Ines; Thornbury, Tara; Wexford, Esme; Zorander, Priya; Duarte, Clara; Jung, Nils; Nagy, Yara; Sato, June; Vogel, Vikram; Costa, Hugo; Horvat, Sven; Novak, Dilip; Weber, Omar; Bellweather, Bruno; Dahlgren, Mira; Fairbanks, Xenia; Garrow, Ivo
dagnino2023fewshot|article|2023|JMLR|9912.10959||1410--1452|43|Few-Shot Question Answering with a Frozen Retriever|Dagnino, Clara; Brattle, Dario; Drayton, Olga; Falkner, Zeno; Grimshaw, Kofi; Iversen, Wanda; Larkspur, Ines; Netherby, Tara; Prescott, Esme; Stanhope, Priya
dahlgren2020tokenlevel|inproceedings|2020|SIGIR|9912.11096|10.5555/2020.1211|1457--1466|10|Token-Level Matching for First-Stage Passage Ranking|Dahlgren, Jonas; Galloway, Ines
drayton2024stresstesting|inproceedings|2024|AAAI|9912.11233|10.5555/2024.9084|7308--7316|9|Stress-Testing Grounded Answers under Missing Evidence|Drayton, Quentin; Lindqvist, Nils; Northcott, Yara; Quarles, June
dunsmore2023external|inproceedings|2023|NeurIPS|9912.11370||5820--5832|26|External Interfaces Learned from Self-Labelled Text|Dunsmore, Xenia; Selwyn, Sven; Ulverston, Dilip; Yardley, Omar; Bianchi, Bruno; Eriksen, Mira; Kovacs, Xenia; Okafor, Ivo
elmsley2024grounded|misc|2024|arXiv|9912.11507|||24|Grounded Assistants with Honest Failure Modes|Elmsley, Esme; Zorander, Xenia; Duarte, Ivo; Jung, Ulla; Nagy, Greta; Sato, Rosa; Vogel, Caspar
# Cited since Issues 1/2 (chapters 1-3)
everhart2023lookahead|inproceedings|2023|EMNLP|9912.11644|10.5555/2023.8640|3845--3868|24|Look-Ahead Evidence Selection during Generation|Everhart, Lena; Larsen, Caspar; Pereira, Nina; Ueda, Ada; Zielinski, Leo; Fontaine, Wim; Laurent, Hana; Sorensen, Tariq; Ashcombe, Felix
fairbanks2023stored|inproceedings|2023|ACL|9912.11781|10.5555/2023.9900|650--670|21|When Stored Facts Fail on Rare Entities|Fairbanks, Tariq; Wagner, Hana; Dominguez, Tariq; Jovanovic, Felix; Oduya, Quentin; Yamaguchi, Beatriz
falkner2021crossdomain|inproceedings|2021|NeurIPS Datasets and Benchmarks|9912.11918||1770--1785|24|A Cross-Domain Benchmark for Zero-Shot Passage Ranking|Falkner, Bruno; Moreau, Malik; Valdez, Zara; Ballard, Katja; Dagnino, Vera
fenwick2009weighted|article|2009|FnTIR||10.5555/2009.4863|2819--2875|57|Weighted Matching with Length Normalization for Search|Fenwick, Ines; Corrigan, Sofia
ferraro2020selecting|inproceedings|2020|NeurIPS|9912.12192||3601--3625|75|Selecting coverage signals under tight latency budgets|Ferraro, Piet; Garrow, Yusuf; Ingleby, Jonas; Kirkland, Umberto; Nakamura, Farid; Pemberton, Rui; Selwyn, Dario; Ulverston, Olga; Yardley, Zeno; Bianchi, Kofi; Eriksen, Wanda; Kovacs, Ines
galloway2019cache|inproceedings|2019|EMNLP|9912.12329|10.5555/2019.8589|3377--3387|11|Cache maintenance for low-resource search|Galloway, Wim; Marlow, Dario; Oakhurst, Olga; Ravenscroft, Zeno; Thornbury, Kofi; Wexford, Wanda; Zorander, Ines
garrow2023document|inproceedings|2023|ICML|9912.12466||2592--2609|18|How document collection maintenance affects open-domain question answering|Garrow, Dilip; Stanhope, Ines; Vandermeer, Tara; Yarrow, Esme; Chaudhry, Priya; Hansen, Clara; Larsen, Nils; Pereira, Yara
grimshaw2023budgeted|article|2023|TACL|9912.12603|10.5555/2023.8334|1537--1552|16|Budgeted provenance trails for code search|Grimshaw, Kofi; Avelar, Nils; Engel, Yara; Keller, June; Nyberg, Vikram; Silva, Hugo; Wagner, Sven
halloran2023budgeted|misc|2023|arXiv|9912.12740|||21|Budgeted document summaries for multilingual search|Halloran, Sofia; Mensah, Sven; Rahman, Dilip; Vargas, Omar; Bakker, Bruno; Gagnon, Mira; Moreau, Xenia; Valdez, Ivo; Ballard, Ulla; Dagnino, Greta
hargrove2021evidence|inproceedings|2021|EACL|9912.12877|10.5555/2021.4717|3810--3816|8|Evidence sets for low-resource search under tight latency budgets|Hargrove, Ada; Yamada, Xenia
# The rest of the library
hollister2022selecting|article|2022|TMLR|9912.13014||6818--6838|21|Selecting passage sets under repeated questions|Hollister, Hugo; Novak, Caspar; Weber, Nina; Bellweather, Ada; Dahlgren, Leo; Fairbanks, Wim; Garrow, Hana
ingleby2020study|inproceedings|2020|ICLR|9912.13151||3645--3657|13|A study of document summaries in passage ranking|Ingleby, Olga; Cresswell, Hana; Elmsley, Tariq; Ferraro, Felix; Hargrove, Quentin
iversen2019rethinking|inproceedings|2019|NAACL|9912.13288|10.5555/2019.8715|6585--6600|16|Rethinking document collections for table question answering|Iversen, Vera; Grimshaw, Malik; Jarvis, Zara; Larkspur, Katja
jarvis2020learning|article|2020|JMLR|9912.13425||4860--4926|67|Learning to route scientific claim checking with sharded passage store|Jarvis, Caspar; Merriweather, Sofia; Ollerton, Elena; Rothwell, Piet; Underhill, Amara; Whitlock, Lena; Avelar, Yusuf; Engel, Jonas; Keller, Umberto
jessup2019maintaining|article|2019|TACL||10.5555/2019.6856|7381--7395|15|Maintaining query plans under changing corpora|Jessup, June; Tregarth, Yusuf; Voss, Jonas; Zeller, Umberto; Delgado, Farid; Ibrahim, Rui; Mensah, Dario; Rahman, Olga; Vargas, Zeno; Bakker, Kofi; Gagnon, Wanda; Moreau, Ines; Valdez, Tara; Ballard, Esme; Dagnino, Priya; Everhart, Clara; Galloway, Nils; Hollister, Yara
kestrel2017uncertainty|inproceedings|2017|ACL|9912.13699|10.5555/2017.3911|352--362|11|Uncertainty estimates for open-domain question answering under long documents|Kestrel, Rui; Bianchi, Dario; Eriksen, Olga; Kovacs, Zeno
kirkland2018sharded|inproceedings|2018|EMNLP|9912.13836|10.5555/2018.9389|6011--6022|12|Sharded time-sensitive question answering without evidence sets|Kirkland, Zara; Nagy, Ines; Sato, Tara; Vogel, Esme; Costa, Priya; Horvat, Clara; Novak, Nils
larkspur2017passage|inproceedings|2017|ACL|9912.13973|10.5555/2017.3039|7878--7887|10|Passage ranking from query-aware routing tables|Larkspur, Greta; Zielinski, Nils; Fontaine, Yara; Laurent, June
lindqvist2019selecting|inproceedings|2019|ACL|9912.14110|10.5555/2019.6630|4705--4715|11|Selecting supporting passages under tight latency budgets|Lindqvist, Nils; Oduya, Sven; Yamaguchi, Dilip
marlow2021study|inproceedings|2021|NAACL|9912.14247|10.5555/2021.9166|2563--2584|22|A study of passage sets in entity search|Marlow, Umberto; Dagnino, Xenia; Everhart, Ivo; Galloway, Ulla; Hollister, Greta; Kestrel, Rosa; Merriweather, Caspar; Ollerton, Nina; Rothwell, Ada; Underhill, Leo; Whitlock, Wim; Avelar, Hana; Engel, Tariq
merriweather2018supporting|inproceedings|2018|NAACL|9912.14384|10.5555/2018.6411|4626--4636|11|Supporting passages for long-document search under missing evidence|Merriweather, Beatriz; Halloran, Caspar; Jarvis, Nina; Lindqvist, Ada
nakamura2022caches|inproceedings|2022|EMNLP|9912.14521|10.5555/2022.2975|3906--3921|16|Caches and calibration examples for table question answering|Nakamura, Ivo; Netherby, Hana; Pemberton, Tariq; Selwyn, Felix
netherby2023does|inproceedings|2023|EMNLP|9912.14658|10.5555/2023.9165|2440--2463|24|When does uncertainty estimate help patent search?|Netherby, Priya; Thornbury, Malik; Wexford, Zara; Zorander, Katja
northcott2023does|inproceedings|2023|ACL|9912.14795|10.5555/2023.9062|2197--2220|24|When does citation trail help multi-hop search?|Northcott, Yusuf; Chaudhry, Sofia; Hansen, Elena; Larsen, Piet
oakhurst2023does|inproceedings|2023|Findings of EMNLP|9912.14932|10.5555/2023.1917|6479--6503|25|When does uncertainty estimate help long-document search?|Oakhurst, Felix; Nyberg, Yusuf; Silva, Jonas; Wagner, Umberto; Dominguez, Farid; Jovanovic, Rui
ollerton2023distributed|inproceedings|2023|ICLR|9912.15069||2963--2995|33|Distributed entity search without uncertainty estimates|Ollerton, Mira; Bakker, Dario; Gagnon, Olga; Moreau, Zeno; Valdez, Kofi; Ballard, Wanda; Dagnino, Ines
pemberton2022supporting|inproceedings|2022|NeurIPS|9912.15206||3671--3684|43|Supporting passage selection under long documents|Pemberton, Tara; Rossi, Ines; Abernathy, Tara; Corrigan, Esme; Dunsmore, Priya; Fenwick, Clara; Halloran, Nils; Jarvis, Yara; Lindqvist, June
prescott2022routing|inproceedings|2022|NeurIPS|9912.15343||6838--6852|68|Routing tables and evidence sets for scientific claim checking|Prescott, Amara; Dahlgren, Nils; Fairbanks, Yara; Garrow, June; Ingleby, Vikram; Kirkland, Hugo; Nakamura, Sven; Pemberton, Dilip; Selwyn, Omar; Ulverston, Bruno
quarles2023verifying|misc|2023|arXiv|9912.15480|||27|Verifying retrieved passages in long-document search|Quarles, Hana; Hargrove, Sven; Jessup, Dilip; Marlow, Omar; Oakhurst, Bruno; Ravenscroft, Mira; Thornbury, Xenia; Wexford, Ivo; Zorander, Ulla; Duarte, Greta; Jung, Rosa; Nagy, Caspar; Sato, Nina; Vogel, Ada
ravenscroft2023budgeted|misc|2023|arXiv|9912.15617|||77|Budgeted coverage signals for table question answering|Ravenscroft, Omar; Netherby, Xenia; Prescott, Ivo; Stanhope, Ulla; Vandermeer, Greta; Yarrow, Rosa; Chaudhry, Caspar; Hansen, Nina; Larsen, Ada; Pereira, Leo
rothwell2023shard|misc|2023|arXiv|9912.15754|||9|Shard sharding for entity search|Rothwell, Wanda; Underhill, Caspar; Whitlock, Nina; Avelar, Ada; Engel, Leo; Keller, Wim; Nyberg, Hana; Silva, Tariq; Wagner, Felix; Dominguez, Quentin
selwyn2019passage|misc|2019|arXiv|9912.15891|||5|Passage set selection under noisy collections|Selwyn, Elena; Delgado, Hana
stanhope2020scientific|inproceedings|2020|Findings of EMNLP|9912.16028|10.5555/2020.4319|3762--3772|11|Scientific claim checking from calibrated indexes|Stanhope, Leo; Okafor, Malik; Tanaka, Zara; Yamada, Katja
tregarth2022rethinking|inproceedings|2022|NAACL|9912.16165|10.5555/2022.3858|1182--1201|20|Rethinking passage stores for scientific claim checking|Tregarth, Sven; Costa, Sofia; Horvat, Elena; Novak, Piet; Weber, Amara
thornbury2021passage|inproceedings|2021|SIGIR|9912.16302|10.5555/2021.1390|908--912|5|Passage stores and calibration examples for patent search|Thornbury, Zeno; Sorensen, Yusuf; Ashcombe, Jonas
underhill2021routing|inproceedings|2021|ICLR|9912.16439||1770--1785|16|From routing table to document collection: multilingual search|Underhill, Gioia; Drayton, Dario; Falkner, Olga; Grimshaw, Zeno; Iversen, Kofi; Larkspur, Wanda; Netherby, Ines; Prescott, Tara
ulverston2021evidence|inproceedings|2021|NAACL|9912.16576|10.5555/2021.8810|4999--5011|13|Evidence sets for table question answering under small model budgets under realistic workloads|Ulverston, Nina; Hollister, Ines; Kestrel, Tara; Merriweather, Esme; Ollerton, Priya; Rothwell, Clara; Underhill, Nils; Whitlock, Yara; Avelar, June
vandermeer2021scoring|inproceedings|2021|EMNLP|9912.16713|10.5555/2021.8164|2761--2777|17|Scoring calibration examples for patent search|Vandermeer, Vikram; Northcott, Nils; Quarles, Yara
voss2019maintaining|inproceedings|2019|EMNLP|9912.16850|10.5555/2019.3199|6537--6547|11|Maintaining document collections under repeated questions|Voss, Dario; Ulverston, Sven
wexford2022maintaining|misc|2022|arXiv|9912.16987|||18|Maintaining shards under federated collections|Wexford, Katja; Duarte, Xenia; Jung, Ivo; Nagy, Ulla; Sato, Greta; Vogel, Rosa; Costa, Caspar; Horvat, Nina
whitlock2023routing|inproceedings|2023|EACL|9912.17124|10.5555/2023.2334|6362--6385|24|Routing long-document search to rerankers|Whitlock, Rosa; Pereira, Caspar; Ueda, Nina; Zielinski, Ada
yardley2019selecting|article|2019|IEEE Transactions on Big Data|9912.17261|10.5555/2019.8188|6347--6359|12|Selecting provenance trails for scientific claim checking|Yardley, Yara; Dominguez, Hana; Jovanovic, Tariq
yarrow2020learning|article|2020|IEEE TPAMI|9912.17398|10.5555/2020.9626|3976--3988|13|Learning to route table question answering with budgeted passage store under realistic workloads|Yarrow, Farid; Valdez, Malik
zeller2016study|inproceedings|2016|CoCo@NIPS|9912.17535||2846--2855|10|A study of retrieved passages in table question answering|Zeller, Malik; Dunsmore, Sofia; Fenwick, Elena; Halloran, Piet; Jarvis, Amara; Lindqvist, Lena; Northcott, Yusuf
zorander2016routing|inproceedings|2016|EMNLP|9912.17672|10.5555/2016.6015|5557--5566|10|Routing tables and provenance trails for scientific claim checking|Zorander, Ulla; Ingleby, Yusuf; Kirkland, Jonas; Nakamura, Umberto
avelar2023provenance|inproceedings|2023|EMNLP|9912.17809|10.5555/2023.6324|5085--5109|25|Provenance trails for table question answering under tight latency budgets|Avelar, Clara; Oakhurst, Dario; Ravenscroft, Olga; Thornbury, Zeno; Wexford, Kofi; Zorander, Wanda; Duarte, Ines; Jung, Tara; Nagy, Esme
bianchi2024scoring|inproceedings|2024|EACL|9912.17946|10.5555/2024.8474|3292--3300|9|Scoring calibration examples for code search|Bianchi, Jonas; Vandermeer, Ines; Yarrow, Tara; Chaudhry, Esme
chaudhry2024learning|inproceedings|2024|NAACL|9912.18083|10.5555/2024.4689|3034--3050|17|Learning to route multilingual search with robust shard|Chaudhry, Quentin; Engel, Nils; Keller, Yara; Nyberg, June
delgado2024supporting|inproceedings|2024|ICLR|9912.18220||7621--7639|19|Supporting passages for table question answering under repeated questions|Delgado, Xenia; Rahman, Sven; Vargas, Dilip; Bakker, Omar
duarte2024table|inproceedings|2024|ICLR|9912.18357||4429--4448|20|Table question answering from sharded routing tables|Duarte, Esme; Esposito, Xenia; Kowalski, Ivo
engel2023learning|inproceedings|2023|Findings of EMNLP|9912.18494|10.5555/2023.7139|732--744|13|Learning to route multilingual search with efficient document collection|Engel, Lena; Weber, Caspar; Bellweather, Nina; Dahlgren, Ada
eriksen2024maintaining|misc|2024|arXiv|9912.18631|||12|Maintaining routing tables under federated collections|Eriksen, Tariq; Elmsley, Hana; Ferraro, Tariq; Hargrove, Felix
hansen2024learning|inproceedings|2024|NAACL|9912.18768|10.5555/2024.3671|4816--4830|15|Learning to route code search with memory-efficient passage store|Hansen, Bruno; Iversen, Malik; Larkspur, Zara; Netherby, Katja; Prescott, Vera
ibrahim2024learning|inproceedings|2024|ACL|9912.18905|10.5555/2024.2632|2481--2503|23|Learning to route scientific claim checking with domain-aware passage store under realistic workloads|Ibrahim, Ines; Ollerton, Sofia; Rothwell, Elena; Underhill, Piet; Whitlock, Amara
jung2022faithful|misc|2022|arXiv|9912.19042|||42|Faithful cache for long-document search|Jung, Piet; Voss, Yusuf; Zeller, Jonas; Delgado, Umberto; Ibrahim, Farid; Mensah, Rui; Rahman, Dario; Vargas, Olga; Bakker, Zeno; Gagnon, Kofi
keller2023learning|inproceedings|2023|ICLR|9912.19179||7621--7639|19|Learning to route low-resource search with transparent document collection|Keller, Wim; Eriksen, Dario; Kovacs, Olga
kovacs2023study|inproceedings|2023|EMNLP|9912.19316|10.5555/2023.3039|7842--7855|14|A study of uncertainty estimates in multilingual search|Kovacs, Dilip; Sato, Ines; Vogel, Tara
larsen2023verifying|article|2023|ACM Computing Surveys|9912.19453|10.5555/2023.6550|2390--2427|38|Verifying uncertainty estimates in entity search|Larsen, Kofi; Fontaine, Nils; Laurent, Yara; Sorensen, June; Ashcombe, Vikram; Cresswell, Hugo; Elmsley, Sven; Ferraro, Dilip; Hargrove, Omar; Jessup, Bruno
mensah2023learning|misc|2023|arXiv|9912.19590|||49|Learning to route open-domain question answering with query-aware document collection under realistic workloads|Mensah, Sofia; Yamaguchi, Sven; Brattle, Dilip; Drayton, Omar; Falkner, Bruno; Grimshaw, Mira; Iversen, Xenia; Larkspur, Ivo; Netherby, Ulla; Prescott, Greta; Stanhope, Rosa
nagy2021verifying|inproceedings|2021|Findings of EMNLP|9912.19727|10.5555/2021.7351|7829--7848|20|Verifying citation trails in document ranking|Nagy, Ada; Everhart, Xenia; Galloway, Ivo; Hollister, Ulla; Kestrel, Greta
nyberg2022routing|inproceedings|2022|ACL|9912.19864|10.5555/2022.7797|2066--2084|19|Routing code search to caches|Nyberg, Hugo; Jarvis, Caspar; Lindqvist, Nina
okafor2021study|misc|2021|arXiv|9912.20001|||32|A study of document summaries in document ranking|Okafor, Olga; Pemberton, Hana; Selwyn, Tariq; Ulverston, Felix; Yardley, Quentin; Bianchi, Beatriz; Eriksen, Malik; Kovacs, Zara; Pereira, Katja; Tanaka, Vera
pereira2022query|misc|2022|arXiv|9912.20138|||28|How query plan maintenance affects time-sensitive question answering|Pereira, Vera; Wexford, Malik; Zorander, Zara; Duarte, Katja
rahman2022rethinking|misc|2022|arXiv|9912.20275|||40|Rethinking query plans for table question answering|Rahman, Caspar; Hansen, Sofia; Larsen, Elena; Pereira, Piet; Ueda, Amara; Zielinski, Lena; Fontaine, Yusuf; Laurent, Jonas; Sorensen, Umberto; Ashcombe, Farid; Cresswell, Rui
sato2023routing|article|2023|Computational Linguistics|9912.20412|10.5555/2023.3426|696--759|64|Routing table question answering to query plans|Sato, June; Silva, Yusuf; Wagner, Jonas; Dominguez, Umberto; Jovanovic, Farid; Oduya, Rui; Yamaguchi, Dario; Brattle, Olga; Drayton, Zeno; Falkner, Kofi
silva2022query|misc|2022|arXiv|9912.20549|||29|From query plan to routing table: time-sensitive question answering|Silva, Rui; Gagnon, Dario; Moreau, Olga; Valdez, Zeno; Ballard, Kofi; Dagnino, Wanda; Everhart, Ines; Galloway, Tara; Hollister, Esme; Kestrel, Priya
tanaka2022scoring|misc|2022|arXiv|9912.20686|||15|Scoring uncertainty estimates for table question answering|Tanaka, Zara; Abernathy, Ines; Corrigan, Tara; Dunsmore, Esme; Fenwick, Priya; Halloran, Clara; Jarvis, Nils
ueda2024does|inproceedings|2024|ICLR|9912.20823||2039--2070|32|When does document summary help multilingual search?|Ueda, Greta; Fairbanks, Nils; Garrow, Yara; Ingleby, June; Kirkland, Vikram; Nakamura, Hugo; Pemberton, Sven; Selwyn, Dilip; Ulverston, Omar; Yardley, Bruno; Bianchi, Mira; Eriksen, Xenia; Kovacs, Ivo
vargas2024budgeted|inproceedings|2024|ICLR|9912.20960||3478--3505|28|Budgeted supporting passages for code search|Vargas, Nils; Jessup, Sven; Marlow, Dilip; Oakhurst, Omar; Ravenscroft, Bruno; Thornbury, Mira; Wexford, Xenia; Zorander, Ivo; Duarte, Ulla; Jung, Greta; Nagy, Rosa; Sato, Caspar
vogel2024uncertainty|inproceedings|2024|ICLR|9912.21097||4429--4448|20|Uncertainty estimate selection under long documents|Vogel, Umberto; Prescott, Xenia; Stanhope, Ivo; Vandermeer, Ulla; Yarrow, Greta; Chaudhry, Rosa; Hansen, Caspar; Larsen, Nina; Pereira, Ada; Ueda, Leo
wagner2022does|inproceedings|2022|EMNLP|9912.21234|10.5555/2022.4627|4081--4097|17|When does retrieved passage help passage ranking?|Wagner, Beatriz; Whitlock, Caspar; Avelar, Nina
yamada2024study|inproceedings|2024|ICLR|9912.21371||7190--7216|27|A study of supporting passages in table question answering|Yamada, Ivo; Ibrahim, Hana; Mensah, Tariq; Rahman, Felix; Vargas, Quentin; Bakker, Beatriz; Gagnon, Malik
zielinski2023retrieved|inproceedings|2023|EMNLP|9912.21508|10.5555/2023.7919|4496--4519|24|Retrieved passages for scientific claim checking under missing evidence|Zielinski, Priya; Tanaka, Malik; Yamada, Zara; Esposito, Katja; Kowalski, Vera; Rossi, Gioia; Abernathy, Sofia; Corrigan, Elena; Dunsmore, Piet; Fenwick, Amara; Halloran, Lena; Jarvis, Yusuf
bakker2023traceable|article|2023|TMLR|9912.21645||2963--2995|33|Traceable long-document search without citation trails|Bakker, Yusuf; Horvat, Sofia; Novak, Elena; Weber, Piet; Bellweather, Amara; Dahlgren, Lena; Fairbanks, Yusuf; Garrow, Jonas; Ingleby, Umberto; Kirkland, Farid; Nakamura, Rui; Pemberton, Dario; Selwyn, Olga
costa2023does|misc|2023|arXiv|9912.21782|||97|When does supporting passage help time-sensitive question answering?|Costa, Felix; Ashcombe, Yusuf; Cresswell, Jonas; Elmsley, Umberto; Ferraro, Farid; Hargrove, Rui; Jessup, Dario; Marlow, Olga; Oakhurst, Zeno; Ravenscroft, Kofi
dominguez2021coordinated|misc|2021|arXiv|9912.21919|||214|Coordinated multi-hop search without document summaries|Dominguez, Mira; Falkner, Dario; Grimshaw, Olga; Iversen, Zeno; Larkspur, Kofi; Netherby, Wanda; Prescott, Ines; Stanhope, Tara; Vandermeer, Esme; Yarrow, Priya
esposito2020indexes|misc|2020|arXiv|9912.22056|||30|Indexes and calibration examples for entity search|Esposito, Tara; Kestrel, Ines; Merriweather, Tara; Ollerton, Esme; Rothwell, Priya; Underhill, Clara; Whitlock, Nils; Avelar, Yara; Engel, June; Keller, Vikram
fontaine2022longdocument|inproceedings|2022|NeurIPS|9912.22193||6757--6771|36|Long-document search from robust passage stores|Fontaine, Amara; Quarles, Nils; Tregarth, Yara; Voss, June; Zeller, Vikram; Delgado, Hugo; Ibrahim, Sven; Mensah, Dilip; Rahman, Omar; Vargas, Bruno
gagnon2023compressing|article|2023|JMLR|9912.22330||3219--3331|87|Compressing passage sets for table question answering|Gagnon, Hana; Yardley, Sven; Bianchi, Dilip; Eriksen, Omar; Kovacs, Bruno; Okafor, Mira; Tanaka, Xenia; Yamada, Ivo; Esposito, Ulla; Kowalski, Greta
horvat2020study|inproceedings|2020|ACL|9912.22467|10.5555/2020.3963|1750--1759|10|A study of passage sets in scientific claim checking|Horvat, Omar; Jung, Xenia; Nagy, Ivo; Sato, Ulla; Vogel, Greta; Costa, Rosa; Jovanovic, Caspar; Novak, Nina
jovanovic2020evidence|inproceedings|2020|EMNLP|9912.22604|10.5555/2020.2629|343--351|9|Evidence sets for time-sensitive question answering under small model budgets under realistic workloads|Jovanovic, Wanda; Ueda, Caspar; Zielinski, Nina
kowalski2020multilingual|article|2020|TACL|9912.22741|10.5555/2020.6344|7313--7328|16|Multilingual search from cross-domain document collections|Kowalski, Elena; Jovanovic, Hana; Oduya, Tariq; Yamaguchi, Felix
laurent2022selecting|inproceedings|2022|NeurIPS|9912.22878||3193--3206|35|Selecting calibration examples for table question answering|Laurent, Leo; Ballard, Malik; Dagnino, Zara; Everhart, Katja
moreau2021passage|inproceedings|2021|EMNLP|9912.23015|10.5555/2021.6778|4320--4335|16|Passage ranking from calibrated routing tables|Moreau, Sven; Fenwick, Sofia; Halloran, Elena
novak2023study|inproceedings|2023|ICML|9912.23152||4178--4189|12|A study of supporting passages in low-resource search|Novak, Zeno; Kirkland, Yusuf; Nakamura, Jonas; Pemberton, Umberto; Selwyn, Farid
oduya2023passage|inproceedings|2023|EMNLP|9912.23289|10.5555/2023.9059|4239--4258|20|Passage sets for open-domain question answering under tight latency budgets|Oduya, Gioia; Ravenscroft, Dario; Thornbury, Olga; Wexford, Zeno; Zorander, Kofi; Duarte, Wanda; Jung, Ines; Nagy, Tara
rossi2024rethinking|inproceedings|2024|SIGIR|9912.23426|10.5555/2024.2572|2088--2092|5|Rethinking routing tables for multi-hop search|Rossi, Nina; Yarrow, Ines; Chaudhry, Tara; Hansen, Esme; Larsen, Priya
sorensen2023compressing|inproceedings|2023|EMNLP|9912.23563|10.5555/2023.7579|3164--3176|13|Compressing document summaries for low-resource search|Sorensen, Vikram; Keller, Nils; Nyberg, Yara; Silva, June; Wagner, Vikram
valdez2023selecting|inproceedings|2023|ACL|9912.23700|10.5555/2023.5106|2270--2285|16|Selecting retrieved passages for multilingual search|Valdez, Dario; Vargas, Sven; Bakker, Dilip; Gagnon, Omar
weber2023shards|inproceedings|2023|EMNLP|9912.23837|10.5555/2023.4989|3256--3265|10|Shards and query expansions for multilingual search|Weber, Katja; Kowalski, Xenia; Rossi, Ivo
yamaguchi2022rethinking|inproceedings|2022|EMNLP|9912.23974|10.5555/2022.4183|821--837|17|Rethinking routing tables for patent search|Yamaguchi, Rosa; Bellweather, Caspar; Dahlgren, Nina; Fairbanks, Ada; Garrow, Leo; Ingleby, Wim; Kirkland, Hana
abernathy2021query|inproceedings|2021|ICLR|9912.24111||3645--3657|13|Query plans and coverage signals for patent search|Abernathy, Yara; Ferraro, Hana
ashcombe2021learning|inproceedings|2021|NeurIPS|9912.24248||2114--2127|14|Learning to route entity search with calibrated document collection|Ashcombe, Farid; Larkspur, Malik; Netherby, Zara; Prescott, Katja; Stanhope, Vera
ballard2021learning|article|2021|TACL|9912.24385|10.5555/2021.1892|252--269|18|Learning to route open-domain question answering with robust reranker|Ballard, Malik; Rothwell, Sofia; Underhill, Elena; Whitlock, Piet; Avelar, Amara; Engel, Lena; Keller, Yusuf; Nyberg, Jonas
bellweather2021learning|inproceedings|2021|ICLR|9912.24522||6210--6224|15|Learning to route code search with domain-aware passage store|Bellweather, Ulla; Zeller, Yusuf; Delgado, Jonas; Ibrahim, Umberto; Mensah, Farid; Rahman, Rui; Vargas, Dario; Bakker, Olga; Gagnon, Zeno; Moreau, Kofi; Valdez, Wanda
brattle2021document|inproceedings|2021|NeurIPS|9912.24659||3966--3978|13|Document summaries for table question answering under changing corpora|Brattle, Clara; Kovacs, Dario; Okafor, Olga
corrigan2022query|inproceedings|2022|NAACL|9912.24796|10.5555/2022.8820|4434--4448|15|Query plan sharding for entity search|Corrigan, Jonas; Vogel, Ines; Costa, Tara; Horvat, Esme; Novak, Priya; Weber, Clara
cresswell2024shard|misc|2024|arXiv|9912.24933|||13|How shard maintenance affects patent search|Cresswell, Quentin; Laurent, Nils; Sorensen, Yara; Ashcombe, June; Dagnino, Vikram; Elmsley, Hugo; Ferraro, Sven
dagnino2023learning|inproceedings|2023|ICLR|9912.25070||7190--7216|27|Learning to route entity search with coordinated passage store|Dagnino, Xenia; Brattle, Sven; Drayton, Dilip; Falkner, Omar; Grimshaw, Bruno; Iversen, Mira; Larkspur, Xenia; Netherby, Ivo; Prescott, Ulla
dahlgren2023routing|inproceedings|2023|ICLR|9912.25207||5347--5369|23|Routing entity search to rerankers|Dahlgren, Esme; Galloway, Xenia; Hollister, Ivo; Kestrel, Ulla; Merriweather, Greta
drayton2023maintaining|misc|2023|arXiv|9912.25344|||15|Maintaining shards under repeated questions|Drayton, Lena; Lindqvist, Caspar; Northcott, Nina; Quarles, Ada; Tregarth, Leo
dunsmore2024provenance|inproceedings|2024|ACL|9912.25481|10.5555/2024.3061|3317--3336|20|Provenance trails for open-domain question answering under tight latency budgets|Dunsmore, Tariq; Selwyn, Hana; Ulverston, Tariq; Yardley, Felix; Bianchi, Quentin; Eriksen, Beatriz; Kovacs, Malik
elmsley2024passage|inproceedings|2024|ICLR|9912.25618||6818--6838|21|How passage store maintenance affects passage ranking|Elmsley, Bruno; Zorander, Malik; Duarte, Zara; Jung, Katja; Nagy, Vera; Sato, Gioia; Vogel, Sofia; Costa, Elena; Horvat, Piet; Novak, Amara
everhart2024study|inproceedings|2024|SIGIR|9912.25755|10.5555/2024.3879|808--818|11|A study of supporting passages in scientific claim checking|Everhart, Ines; Larsen, Sofia; Pereira, Elena; Ueda, Piet; Zielinski, Amara; Fontaine, Lena; Laurent, Yusuf; Sorensen, Jonas
fairbanks2024learning|inproceedings|2024|ICLR|9912.25892||5731--5764|34|Learning to route open-domain question answering with compact passage store under realistic workloads|Fairbanks, Piet; Wagner, Yusuf; Dominguez, Jonas; Jovanovic, Umberto; Oduya, Farid
falkner2021document|inproceedings|2021|EMNLP|9912.26029|10.5555/2021.5757|6386--6397|12|Document collection sharding for multi-hop search|Falkner, Wim; Moreau, Dario; Valdez, Olga; Ballard, Zeno; Dagnino, Kofi; Everhart, Wanda
fenwick2023retrieved|inproceedings|2023|Findings of EMNLP|9912.26166|10.5555/2023.7521|4773--4785|13|How retrieved passages change open-domain question answering|Fenwick, Dilip; Corrigan, Ines; Dunsmore, Tara; Ferraro, Esme
ferraro2023budgeted|misc|2023|arXiv|9912.26303|||58|Budgeted query expansions for table question answering|Ferraro, Kofi; Garrow, Nils; Ingleby, Yara; Kirkland, June; Nakamura, Vikram; Pemberton, Hugo; Selwyn, Sven; Ulverston, Dilip; Yardley, Omar
galloway2021learning|inproceedings|2021|SIGIR|9912.26440|10.5555/2021.2451|1391--1397|7|Learning to route scientific claim checking with latency-aware query plan under realistic workloads|Galloway, Sofia; Marlow, Sven; Oakhurst, Dilip; Ravenscroft, Omar; Thornbury, Bruno; Wexford, Mira
garrow2022selecting|inproceedings|2022|EMNLP|9912.26577|10.5555/2022.1649|7515--7526|12|Selecting query expansions under streaming updates|Garrow, Ada; Stanhope, Xenia; Vandermeer, Ivo; Yarrow, Ulla; Chaudhry, Greta; Hansen, Rosa; Larsen, Caspar; Pereira, Nina; Ueda, Ada; Zielinski, Leo; Fontaine, Wim
grimshaw2023lowresource|inproceedings|2023|Findings of ACL|9912.26714|10.5555/2023.2555|3315--3340|26|Low-resource search with domain-aware index|Grimshaw, Hugo; Avelar, Caspar; Engel, Nina; Keller, Ada; Nyberg, Leo; Silva, Wim; Wagner, Hana; Dominguez, Tariq
halloran2022shard|inproceedings|2022|ACL|9912.26851|10.5555/2022.6046|7173--7211|39|From shard to encoder: patent search|Halloran, Olga; Mensah, Hana; Rahman, Tariq
hargrove2019routing|inproceedings|2019|ACL|9912.26988|10.5555/2019.5368|181--190|10|Routing table sharding for open-domain question answering|Hargrove, Vera; Yamada, Malik; Esposito, Zara; Kowalski, Katja; Rossi, Vera; Abernathy, Gioia
hollister2021routing|inproceedings|2021|NAACL|9912.27125|10.5555/2021.9543|2059--2076|18|Routing time-sensitive question answering to query plans|Hollister, Caspar; Novak, Sofia; Weber, Elena
ingleby2019maintaining|inproceedings|2019|ICLR|9912.27262||4663--4680|18|Maintaining passage stores under long documents|Ingleby, June; Cresswell, Yusuf; Elmsley, Jonas; Ferraro, Umberto; Hargrove, Farid; Jessup, Rui
iversen2023compressing|inproceedings|2023|Findings of EMNLP|9912.27399|10.5555/2023.6450|720--744|25|Compressing provenance trails for multi-hop search|Iversen, Rui; Grimshaw, Dario; Jarvis, Olga
"#;
