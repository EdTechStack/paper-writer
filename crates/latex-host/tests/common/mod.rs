//! Test project copied from `tests/fixtures/seminar` into a temp dir so the
//! production `<root>/.thesis/build/` layout is exercised.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

pub struct Fixture {
    pub root: tempfile::TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir().expect("tempdir");
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seminar");
        copy(&src, root.path());
        // The committed fixture keeps build artefacts in `build/`; the real layout
        // is `<root>/.thesis/build/`.
        let build = root.path().join("build");
        let thesis = root.path().join(".thesis");
        std::fs::create_dir_all(&thesis).expect("create .thesis");
        tw_core::fsutil::rename(build, thesis.join("build")).expect("move build");
        Self { root }
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    pub fn build(&self) -> PathBuf {
        self.root.path().join(".thesis").join("build")
    }

    pub fn pdf(&self) -> PathBuf {
        self.build().join("main.pdf")
    }

    pub fn changed_pdf(&self) -> PathBuf {
        self.build().join("main-changed.pdf")
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read fixture") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).expect("copy fixture file");
        }
    }
}
