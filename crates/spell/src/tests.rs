use super::*;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn speller() -> Speller {
    Speller::load(&[dictionary_source(&fixtures(), "test_en").unwrap()]).unwrap()
}

/// Real dictionaries when `TW_DICTS_DIR` (a components dir with `dicts/<lang>/`) is set.
fn real_speller() -> Option<Speller> {
    let dir = PathBuf::from(std::env::var_os("TW_DICTS_DIR")?);
    let sources: Vec<_> = ["en_US", "de_DE"].iter().filter_map(|l| dictionary_source(&dir, l)).collect();
    (!sources.is_empty()).then(|| Speller::load(&sources).unwrap())
}

fn words(text: &str) -> Vec<&str> {
    tokenize(text, 0..text.len()).into_iter().map(|t| &text[t.range]).collect()
}

fn flagged(text: &str) -> Vec<String> {
    check_text(&speller(), text, 0..text.len(), &HashSet::new()).into_iter().map(|m| m.word).collect()
}

#[test]
fn locates_component_layout() {
    let s = dictionary_source(&fixtures(), "test_en").unwrap();
    assert!(s.aff.ends_with("dicts/test_en/test_en.aff"));
    assert!(dictionary_source(&fixtures(), "xx_XX").is_none());
    assert!(dictionary_source(&fixtures(), "../dicts").is_none());
    assert!(matches!(
        Speller::load(&[DictionarySource {
            lang: "en_US".into(),
            aff: "/nope/en_US.aff".into(),
            dic: "/nope/en_US.dic".into()
        }]),
        Err(SpellError::NotInstalled(_))
    ));
}

#[test]
fn teh_is_flagged_only_in_prose() {
    // Acceptance (Issue 2 §10).
    assert_eq!(flagged("We see teh model."), ["teh"]);
    assert!(flagged("$teh + x$").is_empty(), "math");
    assert!(flagged("#teh(1) #let teh = \"teh\"").is_empty(), "code");
    assert!(flagged("See @teh and #cite(<teh>).").is_empty(), "cites");
    assert!(flagged("= Heading <teh>").is_empty(), "labels");
    assert!(flagged("`teh` and ```rust teh```").is_empty(), "raw");
    assert!(flagged("// teh\n/* teh */").is_empty(), "comments");
    assert!(flagged("https://teh.example/teh and www.teh.de and a@teh.de").is_empty(), "urls");
    assert!(flagged("teh2 GPT4 v2").is_empty(), "digits");
    // Prose inside content blocks of code is checked.
    assert_eq!(flagged("#figure(table(), caption: [The teh table])"), ["teh"]);
    assert_eq!(flagged("*teh* _teh_"), ["teh", "teh"]);
}

#[test]
fn tokenizer_words() {
    assert_eq!(words("Don't stop, it's fine."), ["Don't", "stop", "it's", "fine"]);
    assert_eq!(words("well-known Tessera LaTeX RAG"), ["well", "known", "Tessera"]);
    assert_eq!(words("Größe über naïve"), ["Größe", "über", "naïve"]);
    assert_eq!(words("a b x"), Vec::<&str>::new());
    assert_eq!(words("'quoted' words"), ["quoted", "words"]);
}

#[test]
fn range_is_widened_to_whole_words() {
    let t = "first line\nsecond teh line\nthird";
    let at = t.find("teh").unwrap() + 1;
    let toks = tokenize(t, at..at + 1);
    assert_eq!(toks.len(), 1);
    assert_eq!(&t[toks[0].range.clone()], "teh");
    let toks = tokenize(t, at..at);
    assert_eq!(&t[toks[0].range.clone()], "teh");
    // Out-of-bounds and non-boundary ranges don't panic.
    assert!(tokenize("über", 1..999).len() == 1);
    assert!(tokenize("", 0..10).is_empty());
}

#[test]
fn capitals_extra_words_and_suggestions() {
    let sp = speller();
    assert!(sp.check("The"), "sentence-initial capital");
    assert!(sp.check("models"));
    let mut extra = HashSet::new();
    extra.insert("paperwriter".to_string());
    let text = "Paperwriter teh";
    let m = check_text(&sp, text, 0..text.len(), &extra);
    assert_eq!(m.iter().map(|m| m.word.as_str()).collect::<Vec<_>>(), ["teh"]);
    assert_eq!(&text[m[0].range.clone()], "teh");
    let s = sp.suggest("teh", 5);
    assert!(s.iter().any(|w| w == "the"), "{s:?}");
    assert!(sp.suggest("teh", 1).len() <= 1);
}

#[test]
fn project_dictionary_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    assert!(read_project_dictionary(dir.path()).is_empty());
    add_to_project_dictionary(dir.path(), "Zebra").unwrap();
    add_to_project_dictionary(dir.path(), "apple").unwrap();
    add_to_project_dictionary(dir.path(), "Zebra").unwrap();
    assert!(add_to_project_dictionary(dir.path(), "two words").is_err());
    let raw = std::fs::read_to_string(dir.path().join(PROJECT_DICTIONARY)).unwrap();
    assert_eq!(raw, "# Project dictionary (Paper Writer spell check): one word per line.\nZebra\napple\n");
    let words = read_project_dictionary(dir.path());
    assert!(words.contains("Zebra") && words.contains("apple") && words.len() == 2);
}

/// A page of thesis text (≈ 3 KB, ~450 words) with typical markup.
fn page() -> String {
    let para = "Large language models store knowledge implicitly in their weights, which makes it hard to \
                update or verify them @abernathy2020selecting. Retrieval-augmented models address this by conditioning \
                on passages fetched at inference time @bellweather2020hidden, see $p(y | x) = sum_z p(z | x)$ and \
                *Table 3.1* for the granularity of _each_ approach <tab:x>.\n\n";
    let mut s = String::from("= Retrieval Strategies <ch:retrieval>\n\n");
    while s.len() < 3000 {
        s.push_str(para);
    }
    s
}

#[test]
fn budget_page_of_text() {
    let text = page();
    let sp = real_speller().unwrap_or_else(speller);
    let extra = HashSet::new();
    let _ = check_text(&sp, &text, 0..text.len(), &extra); // warm up
    let n = 50;
    let t0 = std::time::Instant::now();
    for _ in 0..n {
        std::hint::black_box(check_text(&sp, &text, 0..text.len(), &extra));
    }
    let per = t0.elapsed() / n;
    eprintln!("spell check of a {}-byte page with {:?}: {per:?}", text.len(), sp.langs());
    // Budget 5 ms (debug builds of this crate get headroom).
    let budget = if cfg!(debug_assertions) { 15 } else { 5 };
    assert!(per.as_millis() < budget, "{per:?}");
}

#[test]
fn latex_tokenizer_joins_hyphenation_and_decodes_accents() {
    // §2.4: `\-`, `--`/`---` do not split words; `\"a`-style accents are decoded.
    let text = r#"M\"uller and Sil\-ben\-tren\-nung and well--known and well---known, Sch\"{o}n, \c{c}a, \'e."#;
    let words: Vec<String> = crate::tokenize::latex_words(text).into_iter().map(|(_, w)| w).collect();
    assert_eq!(
        words,
        ["Müller", "and", "Silbentrennung", "and", "well-known", "and", "well-known", "Schön", "ça", "é"]
    );
    // Ranges still index the raw source.
    let (range, word) = crate::tokenize::latex_words(text).into_iter().next().unwrap();
    assert_eq!(word, "Müller");
    assert_eq!(&text[range], r#"M\"uller"#);
}

#[test]
fn latex_tokenizer_letter_commands() {
    let text = r#"Stra\ss{}e, \ae{}ther, sm\o{}rrebr\o{}d"#;
    let words: Vec<String> = crate::tokenize::latex_words(text).into_iter().map(|(_, w)| w).collect();
    assert_eq!(words, ["Straße", "\u{e6}ther", "sm\u{f8}rrebr\u{f8}d"]);
}

#[test]
fn latex_word_text_decodes_for_lookup() {
    use doc_tools::Lang;
    let text = r#"Gr\"o\ss e"#;
    assert_eq!(tokenize::word_text(text, &(0..text.len()), Lang::Latex), "Größe");
    assert_eq!(tokenize::word_text("Größe", &(0.."Größe".len()), Lang::Typst), "Größe");
}

#[test]
fn real_dictionaries_if_available() {
    let Some(sp) = real_speller() else { return };
    let text = "We see teh model. Die Größe der Modelle ist überraschend. $teh$ @teh <teh>";
    let m = check_text(&sp, text, 0..text.len(), &HashSet::new());
    assert_eq!(m.iter().map(|m| m.word.as_str()).collect::<Vec<_>>(), ["teh"]);
    assert!(sp.suggest("teh", 5).iter().any(|s| s == "the"));
}

#[test]
fn latex_prose_is_checked() {
    use doc_tools::Lang;
    let text = r"\section{Intro} We see teh \emph{model}. \cite{teh} $teh$ \label{teh}";
    let flagged: Vec<String> = check_text_lang(&speller(), text, 0..text.len(), &HashSet::new(), Lang::Latex)
        .into_iter()
        .map(|m| m.word)
        .collect();
    assert_eq!(flagged, ["teh"]);
}
