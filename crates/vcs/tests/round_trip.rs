//! Mac ⇄ Linux ⇄ Windows project round trip (Issue 9 §Acceptance criteria).
//!
//! The fixtures `fixtures/roundtrip/{typst,latex}` were made on the Mac and hold
//! umlauts, spaces and mixed upper/lower case in file names. The same test runs
//! on every system: it copies the fixture, saves every text file through the
//! app's text write path (LF stays LF, bytes stay the same), commits and pushes
//! to a bare remote, clones on the "other computer", changes one file through
//! the same path, commits and pushes, changes it back on a third clone, and
//! finally checks that the project is byte for byte, path for path and case for
//! case the fixture again, with an empty git diff.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use vcs::{Author, CommitRequest, Scope};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/roundtrip").join(name)
}

fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name();
            if name == ".git" {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel: Vec<String> = path
                    .strip_prefix(root)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.insert(rel.join("/"), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn copy_tree(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            std::fs::copy(&from, &to).unwrap();
        }
    }
}

fn author() -> Author {
    Author { name: Some("Lena Hoffmann".into()), email: Some("lena@example.org".into()), time: None }
}

fn bare_repo(dir: &Path) {
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(vcs::DEFAULT_BRANCH).unwrap();
    opts.bare(true);
    vcs::repo::configure(&git2::Repository::init_opts(dir, &opts).unwrap()).unwrap();
}

fn commit(root: &Path, title: &str) {
    let req = CommitRequest { title: title.into(), scope: Scope::All, author: author(), ..CommitRequest::default() };
    vcs::commit(root, &req).unwrap().expect("a commit for the change");
}

fn save_text(root: &Path, rel: &str, edit: impl FnOnce(String) -> String) {
    let path = root.join(rel);
    let text = tw_core::fsutil::read_text(&path).unwrap();
    tw_core::fsutil::write_text(&path, &edit(text)).unwrap();
}

#[test]
fn mac_linux_mac_round_trip_keeps_typst_and_latex_projects_identical() {
    for (kind, edited) in [("typst", "Kapitel/Übung Eins.typ"), ("latex", "Kapitel/Übung Eins.tex")] {
        let src = fixture(kind);
        let original = tree(&src);
        assert!(
            original.keys().any(|p| p.contains('ü') || p.contains('Ü') || p.contains('Ä')),
            "{kind}: fixture needs umlauts in file names"
        );
        assert!(original.keys().any(|p| p.contains(' ')), "{kind}: fixture needs spaces in file names");
        assert!(
            original.keys().any(|p| p.chars().any(|c| c.is_uppercase()) && p.chars().any(|c| c.is_lowercase())),
            "{kind}: fixture needs mixed case in file names"
        );
        assert!(original.values().all(|b| !b.windows(2).any(|w| w == b"\r\n")), "{kind}: fixture files are LF on disk");

        let tmp = tempfile::tempdir().unwrap();
        let mac = tmp.path().join("mac").join(kind);
        copy_tree(&src, &mac);
        assert!(tw_core::project::Project::open(&mac).is_ok(), "{kind}: fixture opens as a project");

        // The app's save path on the Mac: read text normalized, write it back unchanged.
        for (rel, bytes) in &original {
            save_text(&mac, rel, |text| text);
            assert_eq!(&std::fs::read(mac.join(rel)).unwrap(), bytes, "{kind}: saving {rel} changed bytes");
        }

        vcs::init(&mac, &author()).unwrap();
        let bare = tmp.path().join("remote.git");
        bare_repo(&bare);
        let url = tw_core::fsutil::file_url(&bare);
        vcs::remote::set_remote(&mac, &url).unwrap();
        vcs::push(&mac, None).unwrap();
        assert_eq!(
            vcs::changed_paths(&mac, &Scope::All).unwrap(),
            Vec::<String>::new(),
            "{kind}: clean after the push"
        );

        // "Linux" clone: edit through the write path (with an umlaut line), commit and push.
        let linux = tmp.path().join("linux").join(kind);
        vcs::clone::clone(&url, &linux, None, |_| {}).unwrap();
        assert_eq!(tree(&linux), original, "{kind}: fresh clone differs from the fixture");
        save_text(&linux, edited, |text| format!("{text}\n% Linux Änderung: Größe\n"));
        assert_eq!(vcs::changed_paths(&linux, &Scope::All).unwrap(), vec![edited.to_string()]);
        commit(&linux, "Linux change");
        vcs::push(&linux, None).unwrap();

        // Another clone changes the same file back to the Mac text and pushes.
        let back = tmp.path().join("back").join(kind);
        vcs::clone::clone(&url, &back, None, |_| {}).unwrap();
        let mac_text = String::from_utf8(original[edited].clone()).unwrap();
        save_text(&back, edited, |_| mac_text);
        assert_eq!(vcs::changed_paths(&back, &Scope::All).unwrap(), vec![edited.to_string()]);
        commit(&back, "Change back");
        vcs::push(&back, None).unwrap();

        // Back on the first computer: equal bytes, equal paths, equal case, empty diff.
        let final_clone = tmp.path().join("final").join(kind);
        vcs::clone::clone(&url, &final_clone, None, |_| {}).unwrap();
        assert_eq!(
            vcs::changed_paths(&final_clone, &Scope::All).unwrap(),
            Vec::<String>::new(),
            "{kind}: git sees no change after the round trip"
        );
        let repo = git2::Repository::open(&final_clone).unwrap();
        let diff = repo.diff_index_to_workdir(None, None).unwrap();
        assert_eq!(diff.deltas().len(), 0, "{kind}: git diff is empty");
        let final_tree = tree(&final_clone);
        assert_eq!(
            final_tree.keys().collect::<Vec<_>>(),
            original.keys().collect::<Vec<_>>(),
            "{kind}: path, case or umlaut changed"
        );
        assert_eq!(final_tree, original, "{kind}: file bytes changed in the round trip");
    }
}
