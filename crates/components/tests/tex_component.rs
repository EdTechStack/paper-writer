//! Acceptance for the `tex` component (Issue 6 §3.1): install the locally built
//! archive through the components manager into a temp dir and run
//! `pdflatex --version`. Skips (passes) when the dev manifest has no `tex`
//! entry; run after `components/build-dev.sh`:
//!
//!   TW_COMPONENTS_MANIFEST=file://$PWD/components/dist/dev-manifest.json \
//!     cargo test -p components --test tex_component -- --nocapture

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use components::{ComponentsManager, ManagerConfig, Manifest};

fn local_manifest(url: &str) -> Option<PathBuf> {
    let path = url.strip_prefix("file://")?;
    Some(PathBuf::from(path))
}

fn pdflatex(components_dir: &Path) -> PathBuf {
    let root = components_dir.join("tex/2026");
    ["universal-darwin", "aarch64-apple-darwin", "x86_64-apple-darwin"]
        .iter()
        .map(|arch| root.join("bin").join(arch).join("pdflatex"))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("no pdflatex under {}", root.display()))
}

#[tokio::test(flavor = "multi_thread")]
async fn tex_component_installs_a_working_pdflatex() {
    let Some(url) = std::env::var("TW_COMPONENTS_MANIFEST").ok().filter(|u| u.starts_with("file://")) else {
        eprintln!("skipping: TW_COMPONENTS_MANIFEST is not a local file URL");
        return;
    };
    let Some(path) = local_manifest(&url) else {
        eprintln!("skipping: cannot parse {url}");
        return;
    };
    let Ok(bytes) = std::fs::read(&path) else {
        eprintln!("skipping: cannot read {}", path.display());
        return;
    };
    let Ok(manifest) = Manifest::parse(&bytes) else {
        eprintln!("skipping: invalid manifest");
        return;
    };
    if !manifest.offered().any(|e| e.id == "tex") {
        eprintln!("skipping: manifest has no offered tex component (run components/build-dev.sh)");
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    let cfg = ManagerConfig {
        components_dir: tmp.path().to_path_buf(),
        manifest_url: Some(url),
        dev_override: true,
        public_key: None,
        allow_unsigned_dev: true,
        packages_url: "https://packages.typst.org".into(),
        max_parallel: 3,
    };
    let manager = Arc::new(ComponentsManager::new(cfg));
    let results = manager.install(&["tex".into()], Arc::new(|_| {})).await;
    for (id, r) in &results {
        assert!(r.is_ok(), "install {id}: {r:?}");
    }
    assert!(manager.installed().latest("tex").is_some(), "registered in installed.toml");

    let bin = pdflatex(tmp.path());
    let out = Command::new(&bin).arg("--version").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let version = String::from_utf8_lossy(&out.stdout);
    assert!(version.contains("TeX Live 2026"), "unexpected version: {version}");
    assert!(tmp.path().join("tex/2026/tlpdb-files.json").is_file(), "file → package index shipped");
    assert!(tmp.path().join("tex/2026/bin/universal-darwin/biber").is_file(), "biber shipped");
    assert!(tmp.path().join("tex/2026/bin/universal-darwin/tlmgr").is_file(), "tlmgr shipped");
}
