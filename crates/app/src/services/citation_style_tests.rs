//! Issue 11 §2: style changes, page rewrite across chapters, undo on later text,
//! own `.csl` files and the LaTeX seam.

use super::*;
use crate::services::frontmatter::set_typography;
use crate::services::frontmatter::tests::demo;
use crate::services::latex::tests::install_stand_in_tex;
use tw_core::citation::StylePlace;

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

async fn save(d: &crate::services::frontmatter::tests::Demo) {
    d.state.write.get(&d.state, d.thesis).unwrap().save(None).await.unwrap();
}

const CH1: &str = "\
= Intro

See @khan2018[p. 4], @a[pp. 4–5], @b[pp. 4–5], @c[p. iv] and @d[see p. 9].
";
const CH2: &str = "\
= Main

One @k1[p. 1]. Two @k2[p. 2]. Three @k3[p. 3]. Four @k4[p. 4]. Five @k5[p. 5].
Six @k6[p. 6]. Seven @k7[p. 7]. Eight @k8[p. 8]. Nine @k9[p. 9]. Ten @k10[p. 10].
";
const CH3: &str = "\
= End

Eleven @k11[p. 11]. Twelve @k12[p. 12]. Thirteen @k13[p. 13]. Fourteen @k14[p. 14].
Fifteen @k15[p. 15]. Sixteen @k16[p. 16]. Seventeen @k17[p. 17]. Eighteen @k18[p. 18].
";
const CH4: &str = "= Discussion\n\nNo pages here.\n";

fn seed_chapters(d: &crate::services::frontmatter::tests::Demo) {
    std::fs::write(d.thesis_root.join("chapters/01-introduction.typ"), CH1).unwrap();
    std::fs::write(d.thesis_root.join("chapters/02-background.typ"), CH2).unwrap();
    std::fs::write(d.thesis_root.join("chapters/03-retrieval.typ"), CH3).unwrap();
    std::fs::write(d.thesis_root.join("chapters/04-evaluation.typ"), CH4).unwrap();
}

#[tokio::test]
async fn style_change_rewrites_pages_and_undo_round_trips() {
    let d = demo();
    seed_chapters(&d);
    let before: Vec<(String, String)> = [
        "template.typ",
        "chapters/01-introduction.typ",
        "chapters/02-background.typ",
        "chapters/03-retrieval.typ",
        "chapters/04-evaluation.typ",
    ]
    .iter()
    .map(|f| (f.to_string(), read(&d.thesis_root, f)))
    .collect();

    // Same style changes nothing; IEEE (labelled) → Chicago (bare): 22 pages, one unrecognised.
    let same = set_style(&d.state, d.thesis, "ieee").await.unwrap();
    assert_eq!((same.adjusted, same.unrecognised.len(), same.old_style.as_str()), (0, 1, "ieee"));
    let change = set_style(&d.state, d.thesis, "chicago-author-date").await.unwrap();
    save(&d).await;
    assert_eq!((change.old_style.as_str(), change.new_style.as_str()), ("ieee", "chicago-author-date"));
    assert_eq!(change.adjusted, 22);
    assert_eq!(
        change.unrecognised,
        vec![StylePlace {
            file: "chapters/01-introduction.typ".into(),
            chapter: "Ch 1".into(),
            line: 3,
            text: "see p. 9".into(),
        }]
    );
    let tpl = read(&d.thesis_root, "template.typ");
    assert!(tpl.contains("citation-style: \"chicago-author-date\""), "{tpl}");
    let ch1 = read(&d.thesis_root, "chapters/01-introduction.typ");
    assert!(ch1.contains("@khan2018[4]"), "{ch1}");
    assert!(ch1.contains("@a[4–5]"), "{ch1}");
    assert!(ch1.contains("@b[4–5]"), "{ch1}");
    assert!(ch1.contains("@c[iv]"), "{ch1}");
    assert!(ch1.contains("@d[see p. 9]"), "{ch1}");
    assert!(read(&d.thesis_root, "chapters/02-background.typ").contains("@k10[10]"));
    assert!(read(&d.thesis_root, "chapters/03-retrieval.typ").contains("@k18[18]"));

    // Undo restores both the style and every page text, byte for byte.
    let undo = undo_style(&d.state, d.thesis, &change.undo_token).await.unwrap();
    assert_eq!((undo.restored, undo.failed.len()), (22, 0));
    save(&d).await;
    for (file, old) in &before {
        assert_eq!(&read(&d.thesis_root, file), old, "{file} not restored");
    }
}

#[tokio::test]
async fn apa_chicago_apa_is_byte_identical() {
    let d = demo();
    seed_chapters(&d);
    let before: Vec<(String, String)> = [
        "chapters/01-introduction.typ",
        "chapters/02-background.typ",
        "chapters/03-retrieval.typ",
        "chapters/04-evaluation.typ",
    ]
    .iter()
    .map(|f| (f.to_string(), read(&d.thesis_root, f)))
    .collect();
    set_style(&d.state, d.thesis, "chicago-author-date").await.unwrap();
    set_style(&d.state, d.thesis, "apa").await.unwrap();
    save(&d).await;
    for (file, old) in &before {
        assert_eq!(&read(&d.thesis_root, file), old, "{file}");
    }
}

#[tokio::test]
async fn undo_keeps_text_typed_later_and_reports_restore_blocks() {
    let d = demo();
    seed_chapters(&d);
    let before_ch2 = read(&d.thesis_root, "chapters/02-background.typ");
    let change = set_style(&d.state, d.thesis, "chicago-author-date").await.unwrap();
    let session = d.state.write.get(&d.state, d.thesis).unwrap();

    // Typing elsewhere after the change survives the undo.
    session
        .apply_edits(
            "chapters/02-background.typ",
            vec![ByteEdit { range: 0..0, text: "Typed later. ".into() }],
            EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    let undo = undo_style(&d.state, d.thesis, &change.undo_token).await.unwrap();
    assert_eq!((undo.restored, undo.failed.len()), (22, 0));
    save(&d).await;
    assert_eq!(read(&d.thesis_root, "chapters/02-background.typ"), format!("Typed later. {before_ch2}"));
    assert!(read(&d.thesis_root, "template.typ").contains("citation-style: \"ieee\""));

    // A page text changed after the style change is not overwritten; reported.
    let change = set_style(&d.state, d.thesis, "chicago-author-date").await.unwrap();
    let (text, _) = session.text("chapters/02-background.typ").await.unwrap();
    let at = text.find("@k2[2]").unwrap();
    session
        .apply_edits(
            "chapters/02-background.typ",
            vec![ByteEdit { range: at + 4..at + 5, text: "5".into() }],
            EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    let undo = undo_style(&d.state, d.thesis, &change.undo_token).await.unwrap();
    assert_eq!(undo.restored, 21);
    assert_eq!(undo.failed.len(), 1);
    assert_eq!(undo.failed[0].text, "p. 2");
    assert_eq!(undo.failed[0].chapter, "Ch 2");
    save(&d).await;
    assert!(read(&d.thesis_root, "chapters/02-background.typ").contains("@k2[5]"));
    assert!(read(&d.thesis_root, "template.typ").contains("citation-style: \"ieee\""));
}

#[tokio::test]
async fn document_settings_uses_the_same_change() {
    let d = demo();
    seed_chapters(&d);
    let form = set_typography(&d.state, d.thesis, None, None, Some("chicago-author-date".into())).await.unwrap();
    save(&d).await;
    assert_eq!(form.typography.citation_style, "chicago-author-date");
    assert!(read(&d.thesis_root, "template.typ").contains("citation-style: \"chicago-author-date\""));
    assert!(read(&d.thesis_root, "chapters/01-introduction.typ").contains("@khan2018[4]"));
}

#[tokio::test]
async fn mla_copies_the_corrected_file_and_reads_it_from_template() {
    let d = demo();
    seed_chapters(&d);
    let change = set_style(&d.state, d.thesis, "mla").await.unwrap();
    save(&d).await;
    assert_eq!((change.old_style.as_str(), change.new_style.as_str()), ("ieee", "mla"));
    let csl = read(&d.thesis_root, "styles/mla.csl");
    assert!(csl.contains("Sebastian Karcher") && csl.contains("Creative Commons Attribution-ShareAlike 3.0"));
    assert!(csl.contains("MLA prints (Khan 4), not (Khan, 4)"), "the (Khan 4) layout");
    let tpl = read(&d.thesis_root, "template.typ");
    assert!(tpl.contains("citation-style: path(\"styles/mla.csl\")"), "{tpl}");
    assert!(read(&d.thesis_root, "chapters/01-introduction.typ").contains("@khan2018[4]"));
    let ctx =
        crate::services::citation_context::context(&d.state, d.thesis, "chapters/01-introduction.typ").await.unwrap();
    assert_eq!((ctx.style.as_str(), ctx.page_wording), ("mla", tw_core::citation::PageWording::Bare));
    let undo = undo_style(&d.state, d.thesis, &change.undo_token).await.unwrap();
    save(&d).await;
    assert_eq!(undo.failed.len(), 0);
    assert!(read(&d.thesis_root, "template.typ").contains("citation-style: \"ieee\""));
    assert!(read(&d.thesis_root, "chapters/01-introduction.typ").contains("@khan2018[p. 4]"));
}

#[tokio::test]
async fn mla_file_is_restored_by_undo_and_an_edited_copy_is_never_lost() {
    let d = demo();
    let mla = d.thesis_root.join(MLA_PATH);
    let _ = std::fs::remove_file(&mla);
    let first = set_style(&d.state, d.thesis, "mla").await.unwrap();
    assert_eq!(std::fs::read(&mla).unwrap(), MLA_CSL.as_bytes());
    undo_style(&d.state, d.thesis, &first.undo_token).await.unwrap();
    assert!(!mla.exists(), "undo removes the MLA file it created");

    let edited = b"my edited MLA style";
    std::fs::write(&mla, edited).unwrap();
    set_style(&d.state, d.thesis, "mla").await.unwrap();
    assert_eq!(std::fs::read(&mla).unwrap(), edited, "choosing MLA keeps an edited file");
    set_style(&d.state, d.thesis, "ieee").await.unwrap();
    set_style(&d.state, d.thesis, "mla").await.unwrap();
    assert_eq!(std::fs::read(&mla).unwrap(), edited, "switching away and back keeps the edit");
}

#[tokio::test]
async fn own_csl_file_is_checked_then_usable() {
    let d = demo();
    let tmp = tempfile::tempdir().unwrap();
    let good = tmp.path().join("uni-bonn-history.csl");
    std::fs::write(&good, MLA_CSL).unwrap();
    let added = add_style_file(&d.state, d.thesis, good.to_str().unwrap()).await.unwrap();
    assert_eq!(
        (added.id.as_str(), added.name.as_str(), added.path.as_str()),
        ("styles/uni-bonn-history.csl", "MLA Handbook 9th edition (in-text citations)", "styles/uni-bonn-history.csl")
    );
    assert!(d.thesis_root.join("styles/uni-bonn-history.csl").is_file());
    let change = set_style(&d.state, d.thesis, &added.id).await.unwrap();
    save(&d).await;
    assert_eq!(change.new_style, "styles/uni-bonn-history.csl");
    let tpl = read(&d.thesis_root, "template.typ");
    assert!(tpl.contains("citation-style: path(\"styles/uni-bonn-history.csl\")"), "{tpl}");

    // Bad files change nothing: no copy, no style change.
    let before_tpl = read(&d.thesis_root, "template.typ");
    let before_files: Vec<_> = std::fs::read_dir(d.thesis_root.join("styles"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let cases: Vec<(&str, String, &str)> = vec![
        ("not-csl.csl", "<not-a-style/>".into(), crate::services::citation_style::code::NOT_STYLE),
        ("broken.csl", "<style".into(), crate::services::citation_style::code::NOT_STYLE),
        ("no-layout.csl", "<style xmlns=\"http://purl.org/net/xbiblio/csl\" class=\"in-text\" version=\"1.0\"><info><title>x</title><id>x</id></info><citation><layout/></citation></style>".into(), crate::services::citation_style::code::NOT_STYLE),
        ("dependent.csl", "<style xmlns=\"http://purl.org/net/xbiblio/csl\" class=\"in-text\" version=\"1.0\"><info><title>x</title><id>x</id><link rel=\"independent-parent\" href=\"http://x\"/></info></style>".into(), crate::services::citation_style::code::DEPENDENT),
        ("big.csl", " ".repeat(MAX_CSL_BYTES + 10), crate::services::citation_style::code::TOO_BIG),
    ];
    for (name, body, want_code) in cases {
        let path = tmp.path().join(name);
        std::fs::write(&path, body).unwrap();
        let err = add_style_file(&d.state, d.thesis, path.to_str().unwrap()).await.unwrap_err();
        assert!(!err.message.is_empty(), "{name}");
        assert_eq!(err.detail.as_deref(), Some(want_code), "{name}");
    }
    let after_tpl = read(&d.thesis_root, "template.typ");
    assert_eq!(before_tpl, after_tpl);
    let after_files: Vec<_> = std::fs::read_dir(d.thesis_root.join("styles"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(before_files.len(), after_files.len(), "{after_files:?}");
}

#[tokio::test]
async fn latex_style_changes_without_touching_pages() {
    let d = demo();
    install_stand_in_tex(&d.state);
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let session = d.state.write.get(&d.state, id).unwrap();
    let before_main = session.text("main.tex").await.unwrap().0;
    let change = set_style(&d.state, id, "apa").await.unwrap();
    assert_eq!(change.new_style, "apa");
    assert_eq!(change.adjusted, 0);
    let main = session.text("main.tex").await.unwrap().0;
    assert!(main.contains("style=apa"), "{main}");
    assert_ne!(before_main, main);
    let undo = undo_style(&d.state, id, &change.undo_token).await.unwrap();
    assert_eq!(undo.failed.len(), 0);
    assert_eq!(session.text("main.tex").await.unwrap().0, before_main);
}

#[tokio::test]
async fn failed_style_write_touches_no_chapter() {
    let d = demo();
    seed_chapters(&d);
    // A template that can't be updated fails after the pages would have been
    // rewritten in the old order. Nothing may change.
    let broken = "#let config = (\n  citation-style: \"ieee\",\n";
    std::fs::write(d.thesis_root.join("template.typ"), broken).unwrap();
    let before: Vec<(String, String)> = [
        "template.typ",
        "chapters/01-introduction.typ",
        "chapters/02-background.typ",
        "chapters/03-retrieval.typ",
        "chapters/04-evaluation.typ",
    ]
    .iter()
    .map(|f| (f.to_string(), read(&d.thesis_root, f)))
    .collect();
    let err = set_style(&d.state, d.thesis, "chicago-author-date").await.unwrap_err();
    assert!(!err.message.is_empty());
    for (file, old) in &before {
        assert_eq!(&read(&d.thesis_root, file), old, "{file} changed on failure");
    }
}

#[tokio::test]
async fn own_style_never_takes_a_builtin_name_or_path() {
    let d = demo();
    let tmp = tempfile::tempdir().unwrap();
    for (name, expected) in [
        ("mla.csl", "styles/mla-own.csl"),
        ("Universität Bonn 2024.csl", "styles/universitaet-bonn-2024.csl"),
        ("Style.With Dots.csl", "styles/style-with-dots.csl"),
    ] {
        let path = tmp.path().join(name);
        std::fs::write(&path, MLA_CSL).unwrap();
        let added = add_style_file(&d.state, d.thesis, path.to_str().unwrap()).await.unwrap();
        assert_eq!(added.path, expected, "{name}");
        assert_eq!(added.id, expected, "{name}");
        assert_eq!(added.name, "MLA Handbook 9th edition (in-text citations)", "{name}");
        assert!(d.thesis_root.join(expected).is_file(), "{name}");
    }
}

#[tokio::test]
async fn own_style_shows_the_csl_title_in_document_style() {
    let d = demo();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("Universität Bonn 2024.csl");
    std::fs::write(&path, MLA_CSL).unwrap();
    let added = add_style_file(&d.state, d.thesis, path.to_str().unwrap()).await.unwrap();
    set_style(&d.state, d.thesis, &added.id).await.unwrap();
    let style = document_style(&d.state, d.thesis).await.unwrap();
    assert_eq!(style.id, "styles/universitaet-bonn-2024.csl");
    assert_eq!(style.name, "MLA Handbook 9th edition (in-text citations)");
}

#[tokio::test]
async fn latex_style_change_and_undo_emit_a_citations_refresh() {
    use crate::events::{FsChanged, LibraryChangeKind, ResearchEvent, VcsStatus};
    use crate::state::Notifier;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Events(Arc<Mutex<Vec<ResearchEvent>>>);
    impl Notifier for Events {
        fn projects_changed(&self) {}
        fn fs_changed(&self, _: FsChanged) {}
        fn vcs_status(&self, _: VcsStatus) {}
        fn research_event(&self, e: ResearchEvent) {
            self.0.lock().unwrap().push(e);
        }
    }
    fn citations(events: &Events) -> usize {
        events
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, ResearchEvent::LibraryChanged(c) if c.kind == LibraryChangeKind::Citations))
            .count()
    }

    let d = demo();
    install_stand_in_tex(&d.state);
    let events = Events::default();
    d.state.set_notifier(Arc::new(events.clone()));
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let change = set_style(&d.state, id, "apa").await.unwrap();
    assert_eq!(citations(&events), 1, "style change must refresh the Citations view");
    undo_style(&d.state, id, &change.undo_token).await.unwrap();
    assert_eq!(citations(&events), 2, "undo must refresh the Citations view");
}

#[cfg(unix)]
fn fake_slow_package_tex(root: &Path, marker: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let arch = if cfg!(target_os = "macos") {
        "universal-darwin"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64-linux"
    } else {
        "x86_64-linux"
    };
    let bin = root.join("bin").join(arch);
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(tw_core::process::tool(&bin, "pdflatex"), b"#!/bin/sh\n").unwrap();
    std::fs::write(root.join("release-texlive.txt"), "TeX Live version 2026\n").unwrap();
    let tlmgr = bin.join("tlmgr");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"info\" ]; then\n  echo started > \"{0}\"\n  i=0\n  while [ ! -e \"{0}.go\" ] && [ $i -lt 90 ]; do sleep 0.1; i=$((i+1)); done\n  echo biblatex-apa\n  exit 0\nfi\nexit 1\n",
        marker.to_string_lossy()
    );
    std::fs::write(&tlmgr, script).unwrap();
    std::fs::set_permissions(&tlmgr, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_latex_style_changes_serialize_and_cancel_the_older() {
    let d = demo();
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let marker = tmp.path().join("started");
    fake_slow_package_tex(tmp.path(), &marker);
    crate::services::latex::use_system(&d.state, Some(tmp.path().to_string_lossy().to_string())).await.unwrap();
    let session = d.state.write.get(&d.state, id).unwrap();

    let first = set_style(&d.state, id, "apa");
    let second = async {
        while !marker.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        // The newer choice applies while the older one still installs its package.
        let done = set_style(&d.state, id, "authoryear").await;
        std::fs::write(marker.with_extension("go"), "").unwrap();
        done
    };
    let (first, second) = tokio::join!(first, second);
    assert!(matches!(&first, Err(e) if e.kind == tw_core::ErrorKind::Cancelled), "{first:?}");
    let second = second.unwrap();
    assert_eq!(second.new_style, "authoryear");
    let main = session.text("main.tex").await.unwrap().0;
    assert!(main.contains("style=authoryear"), "{main}");
    assert!(!main.contains("style=apa"), "{main}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn latex_style_reads_the_old_style_after_the_package_install() {
    let d = demo();
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let marker = tmp.path().join("started");
    fake_slow_package_tex(tmp.path(), &marker);
    crate::services::latex::use_system(&d.state, Some(tmp.path().to_string_lossy().to_string())).await.unwrap();
    let session = d.state.write.get(&d.state, id).unwrap();

    let apply = set_style(&d.state, id, "apa");
    let edit = async {
        while !marker.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let (text, _) = session.text("main.tex").await.unwrap();
        let at = text.find("style=numeric").unwrap();
        session
            .apply_edits(
                "main.tex",
                vec![ByteEdit { range: at..at + "style=numeric".len(), text: "style=chicago-authordate".into() }],
                EditOrigin::FrontMatter,
            )
            .await
            .unwrap();
        std::fs::write(marker.with_extension("go"), "").unwrap();
    };
    let (change, _) = tokio::join!(apply, edit);
    let change = change.unwrap();
    assert_eq!(change.old_style, "chicago-author-date");
    assert!(session.text("main.tex").await.unwrap().0.contains("style=apa"));
}

#[tokio::test]
async fn biblatex_without_style_is_numeric_and_undo_removes_the_option() {
    let d = demo();
    install_stand_in_tex(&d.state);
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let session = d.state.write.get(&d.state, id).unwrap();
    let original = session.text("main.tex").await.unwrap().0;
    let from = original.find("style=numeric,").expect("fixture style option");
    session
        .apply_edits(
            "main.tex",
            vec![ByteEdit { range: from..from + "style=numeric,".len(), text: String::new() }],
            EditOrigin::FrontMatter,
        )
        .await
        .unwrap();
    let without_option = session.text("main.tex").await.unwrap().0;
    assert!(without_option.contains("\\usepackage[backend=biber,sorting=none]{biblatex}"), "{without_option}");
    assert!(document_style(&d.state, id).await.unwrap().id == "numeric");

    let change = set_style(&d.state, id, "apa").await.unwrap();
    assert_eq!(change.old_style, "numeric");
    let after = session.text("main.tex").await.unwrap().0;
    assert!(after.contains("style=apa"), "{after}");
    undo_style(&d.state, id, &change.undo_token).await.unwrap();
    assert_eq!(session.text("main.tex").await.unwrap().0, without_option, "undo must remove style= again");
}

#[cfg(unix)]
#[tokio::test]
async fn latex_style_failed_install_leaves_document_unchanged() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let arch = if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") {
        "aarch64-linux"
    } else if cfg!(target_os = "linux") {
        "x86_64-linux"
    } else if cfg!(target_os = "macos") {
        "universal-darwin"
    } else {
        "windows"
    };
    let root = tmp.path().join("tex");
    let bin = root.join("bin").join(arch);
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("pdflatex"), b"#!/bin/sh\n").unwrap();
    std::fs::write(root.join("release-texlive.txt"), "TeX Live version 2026\n").unwrap();
    let tlmgr = bin.join("tlmgr");
    std::fs::write(&tlmgr, b"#!/bin/sh\necho 'network down' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&tlmgr, std::fs::Permissions::from_mode(0o755)).unwrap();

    let d = demo();
    crate::services::latex::use_system(&d.state, Some(root.to_string_lossy().to_string())).await.unwrap();
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let session = d.state.write.get(&d.state, id).unwrap();
    let before = session.text("main.tex").await.unwrap().0;
    let err = set_style(&d.state, id, "apa").await.unwrap_err();
    assert!(err.message.contains("biblatex-apa"), "plain reason names the package: {}", err.message);
    assert_eq!(err.detail.as_deref(), Some(crate::services::citation_style::code::OWN_TEX));
    assert_eq!(session.text("main.tex").await.unwrap().0, before);
}

#[tokio::test]
async fn picker_lists_typst_styles_and_own_files_in_order() {
    let d = demo();
    let p = picker(&d.state, d.thesis).await.unwrap();
    let ids: Vec<&str> = p.styles.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["apa", "ieee", "chicago-author-date", "harvard-cite-them-right", "chicago-notes", "mla"]);
    assert_eq!(p.current, "ieee");
    assert!(!p.set_by_template);
    assert!(p.styles.iter().all(|s| !s.set_by_template));
    assert_eq!(p.styles.iter().filter(|s| s.current).map(|s| s.id.as_str()).collect::<Vec<_>>(), ["ieee"]);
    assert!(p.own_files.is_empty());

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("Universität Bonn 2024.csl");
    std::fs::write(&path, MLA_CSL).unwrap();
    let added = add_style_file(&d.state, d.thesis, path.to_str().unwrap()).await.unwrap();
    set_style(&d.state, d.thesis, &added.id).await.unwrap();
    let p = picker(&d.state, d.thesis).await.unwrap();
    assert_eq!(p.current, "styles/universitaet-bonn-2024.csl");
    assert_eq!(p.own_files.len(), 1);
    assert_eq!(p.own_files[0].name, "MLA Handbook 9th edition (in-text citations)");
    let own = p.styles.last().unwrap();
    assert_eq!(own.id, "styles/universitaet-bonn-2024.csl");
    assert_eq!(own.name, "MLA Handbook 9th edition (in-text citations)");
    assert_eq!(own.kind, tw_core::citation::CitationKind::AuthorPage);
    assert!(own.current);
}

#[tokio::test]
async fn picker_lists_latex_styles_in_the_same_shape() {
    let d = demo();
    let id: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
    let p = picker(&d.state, id).await.unwrap();
    let ids: Vec<&str> = p.styles.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        ["apa", "ieee", "chicago-author-date", "chicago-notes", "mla", "authoryear", "numeric", "alphabetic"]
    );
    assert_eq!(p.current, "numeric");
    assert!(!p.set_by_template);
    assert_eq!(p.styles.iter().filter(|s| s.current).map(|s| s.id.as_str()).collect::<Vec<_>>(), ["numeric"]);
    assert!(p.own_files.is_empty());
}

const OLD_TWTHESIS: &str = include_str!("../../tests/fixtures/twthesis-0.10.0.sty");

async fn latex_thesis_project(
    lang: tw_core::project::Language,
) -> (tempfile::TempDir, crate::state::AppState, ProjectId, std::path::PathBuf) {
    use templates::{ScaffoldRequest, scaffold_project};
    use tw_core::Paths;
    use tw_core::project::{CreateProjectParams, EngineKind, ProjectFiles, ProjectKind};
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let state = crate::state::AppState::new(crate::cli::Cli::default(), paths, store).unwrap();
    install_stand_in_tex(&state);
    let params = CreateProjectParams {
        title: "Old thesis".into(),
        kind: ProjectKind::MastersThesis,
        engine: EngineKind::Latex,
        template_id: "latex-thesis".into(),
        template_variant: Some("master".into()),
        field: None,
        due: None,
        language: lang,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = scaffold_project(&ScaffoldRequest {
        params: params.clone(),
        profile: state.profile(),
        components_dir: state.paths.components.clone(),
        citation_style: None,
        own_style: None,
    })
    .unwrap();
    let files = ProjectFiles {
        files: scaffold.files.into_iter().map(|f| (f.path, f.contents)).collect(),
        chapters: scaffold.chapters,
        template_version: scaffold.template_version,
        engine_version: scaffold.engine_version,
        main: scaffold.main,
        latex: scaffold.latex,
    };
    let project =
        tw_core::project::Project::create(&params, files, &state.paths.projects_default, chrono::Utc::now()).unwrap();
    let root = project.root.clone();
    std::fs::write(root.join("twthesis.sty"), OLD_TWTHESIS).unwrap();
    let summary = state.store.reindex_and_upsert(&root).unwrap();
    (tmp, state, summary.id, root)
}

#[tokio::test]
async fn shipped_old_style_file_is_updated_and_undo_restores_it() {
    let (_tmp, state, id, root) = latex_thesis_project(tw_core::project::Language::En).await;
    let before = std::fs::read_to_string(root.join("twthesis.sty")).unwrap();
    assert_eq!(before, OLD_TWTHESIS);
    let change = set_style(&state, id, "chicago-notes").await.unwrap();
    let after = std::fs::read_to_string(root.join("twthesis.sty")).unwrap();
    assert_eq!(after, std::str::from_utf8(twthesis_bytes()).unwrap());
    assert!(after.contains("biblatex-chicago"));
    undo_style(&state, id, &change.undo_token).await.unwrap();
    assert_eq!(std::fs::read_to_string(root.join("twthesis.sty")).unwrap(), before);
}

#[tokio::test]
async fn changed_style_file_is_never_touched_and_unsafe_style_is_refused() {
    use templates::{ScaffoldRequest, scaffold_project};
    use tw_core::project::{CreateProjectParams, EngineKind, ProjectFiles, ProjectKind};
    let (_tmp, state) = {
        let tmp = tempfile::tempdir().unwrap();
        let paths = tw_core::Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let state = crate::state::AppState::new(crate::cli::Cli::default(), paths, store).unwrap();
        install_stand_in_tex(&state);
        (tmp, state)
    };
    let params = CreateProjectParams {
        title: "Changed thesis".into(),
        kind: ProjectKind::MastersThesis,
        engine: EngineKind::Latex,
        template_id: "latex-thesis".into(),
        template_variant: Some("master".into()),
        field: None,
        due: None,
        language: tw_core::project::Language::En,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let scaffold = scaffold_project(&ScaffoldRequest {
        params: params.clone(),
        profile: state.profile(),
        components_dir: state.paths.components.clone(),
        citation_style: None,
        own_style: None,
    })
    .unwrap();
    let files = ProjectFiles {
        files: scaffold.files.into_iter().map(|f| (f.path, f.contents)).collect(),
        chapters: scaffold.chapters,
        template_version: scaffold.template_version,
        engine_version: scaffold.engine_version,
        main: scaffold.main,
        latex: scaffold.latex,
    };
    let project =
        tw_core::project::Project::create(&params, files, &state.paths.projects_default, chrono::Utc::now()).unwrap();
    let root = project.root.clone();
    let modified = format!("{OLD_TWTHESIS}\n% the student changed this\n");
    std::fs::write(root.join("twthesis.sty"), &modified).unwrap();
    let summary = state.store.reindex_and_upsert(&root).unwrap();
    let settings_before = std::fs::read_to_string(root.join("settings.tex")).unwrap();
    let err = set_style(&state, summary.id, "chicago-notes").await.unwrap_err();
    assert!(err.message.contains("twthesis.sty"), "{}", err.message);
    assert_eq!(std::fs::read_to_string(root.join("twthesis.sty")).unwrap(), modified);
    assert_eq!(std::fs::read_to_string(root.join("settings.tex")).unwrap(), settings_before);
}

#[tokio::test]
async fn check_style_file_and_prepare_own_style_share_one_check() {
    let tmp = tempfile::tempdir().unwrap();
    let good = tmp.path().join("uni-bonn.csl");
    std::fs::write(&good, MLA_CSL).unwrap();

    // Check only: title and safe project path, nothing written next to the source.
    let checked = check_style_file(good.to_str().unwrap()).unwrap();
    assert_eq!(
        (checked.id.as_str(), checked.name.as_str(), checked.path.as_str()),
        ("styles/uni-bonn.csl", "MLA Handbook 9th edition (in-text citations)", "styles/uni-bonn.csl")
    );
    assert!(!tmp.path().join("styles").exists());

    // Create/preview preparation returns the bytes for the scaffold and clears the parameter.
    let mut p = tw_core::project::CreateProjectParams {
        title: "T".into(),
        kind: tw_core::project::ProjectKind::MastersThesis,
        engine: EngineKind::Typst,
        template_id: "plain-report".into(),
        template_variant: None,
        field: None,
        due: None,
        language: tw_core::project::Language::En,
        location: None,
        github: None,
        citation_style: Some(good.to_string_lossy().into_owned()),
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let own = prepare_own_style(&mut p).unwrap().unwrap();
    assert_eq!(own.path, "styles/uni-bonn.csl");
    assert_eq!(own.bytes, MLA_CSL.as_bytes());
    assert_eq!(p.citation_style, None);
    // A normal style id stays untouched for the scaffold.
    let mut named = p.clone();
    named.citation_style = Some("apa".into());
    assert!(prepare_own_style(&mut named).unwrap().is_none());
    assert_eq!(named.citation_style.as_deref(), Some("apa"));

    // A built-in file name gets `-own`, a bad file keeps its error code.
    let builtin_name = tmp.path().join("apa.csl");
    std::fs::write(&builtin_name, MLA_CSL).unwrap();
    assert_eq!(check_style_file(builtin_name.to_str().unwrap()).unwrap().id, "styles/apa-own.csl");
    let bad = tmp.path().join("bad.txt");
    std::fs::write(&bad, "not csl").unwrap();
    assert_eq!(check_style_file(bad.to_str().unwrap()).unwrap_err().detail.as_deref(), Some(code::NOT_CSL_FILE));
    let mut bad_params = p.clone();
    bad_params.citation_style = Some(bad.to_string_lossy().into_owned());
    assert_eq!(prepare_own_style(&mut bad_params).unwrap_err().detail.as_deref(), Some(code::NOT_CSL_FILE));
}
