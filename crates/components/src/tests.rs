//! Manager integration tests against a mocked components host (wiremock).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::manifest::{Extra, Manifest, ManifestEntry, current_target};
use crate::model::{ComponentState, InstallProgress};
use crate::unpack::pack_dir_tar_zst;
use crate::verify::sha256_bytes;
use crate::verify::testkey::TestKey;
use crate::{ComponentError, ComponentsManager, Installed, ManagerConfig, ProgressFn};

const LOGO: &[u8] = b"<svg>official logo</svg>";

struct Fixture {
    server: MockServer,
    key: TestKey,
    work: tempfile::TempDir,
    components: tempfile::TempDir,
}

fn entry(id: &str, version: &str, url: String, bytes: &[u8], key: Option<&TestKey>) -> ManifestEntry {
    ManifestEntry {
        revision: 0,
        id: id.into(),
        version: version.into(),
        label: None,
        detail: None,
        protocol: (id == "typst-engine").then_some(3),
        target: (id == "typst-engine").then(|| current_target().to_string()),
        url,
        size: bytes.len() as u64,
        installed_size: bytes.len() as u64 * 2,
        sha256: sha256_bytes(bytes),
        minisig: key.map(|k| k.sign(bytes)),
        requires: Vec::new(),
        packages: Vec::new(),
        extras: Vec::new(),
        unofficial: false,
        universities: Vec::new(),
        upstream: None,
        offered: true,
        extra: Default::default(),
    }
}

fn archive(work: &Path, name: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let src = work.join(format!("src-{name}"));
    for (rel, data) in files {
        let p = src.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, data).unwrap();
    }
    let out = work.join(format!("{name}.tar.zst"));
    pack_dir_tar_zst(&src, &out).unwrap();
    std::fs::read(out).unwrap()
}

fn package_tar_gz() -> Vec<u8> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    {
        let mut tar = tar::Builder::new(&mut gz);
        for (name, data) in [
            (
                "typst.toml",
                &b"[package]\nname = \"outrageous\"\nversion = \"0.4.1\"\nentrypoint = \"outrageous.typ\"\n"[..],
            ),
            ("outrageous.typ", b"#let x = 1\n"),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, name, data).unwrap();
        }
        tar.finish().unwrap();
    }
    gz.finish().unwrap()
}

impl Fixture {
    async fn new() -> Self {
        Self {
            server: MockServer::start().await,
            key: TestKey::generate(),
            work: tempfile::tempdir().unwrap(),
            components: tempfile::tempdir().unwrap(),
        }
    }

    fn url(&self, p: &str) -> String {
        format!("{}{p}", self.server.uri())
    }

    async fn serve(&self, p: &str, body: Vec<u8>) {
        Mock::given(method("GET"))
            .and(path(p))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .mount(&self.server)
            .await;
    }

    /// Engine + fonts + template (requires fonts, logo extra, package) with valid signatures.
    async fn standard_manifest(&self) -> Manifest {
        let w = self.work.path();
        let engine = archive(w, "engine", &[("tw-typst-engine", b"#!/bin/sh\necho engine\n")]);
        let fonts = archive(w, "fonts", &[("NewCM10-Regular.otf", b"font"), ("LICENSE-GUST.txt", b"license")]);
        let tpl = archive(
            w,
            "tpl",
            &[
                ("typst.toml", b"[package]\nname=\"uni-ms-thesis\"\nversion=\"0.1.0\"\nentrypoint=\"lib.typ\"\n"),
                ("lib.typ", b"#let thesis(..a) = a.pos().first()\n"),
                ("template.toml", b"id = \"uni-ms-thesis\"\n"),
                ("assets/placeholder-logo.svg", b"<svg>placeholder</svg>"),
            ],
        );
        self.serve("/engine.tar.zst", engine.clone()).await;
        self.serve("/fonts.tar.zst", fonts.clone()).await;
        self.serve("/tpl.tar.zst", tpl.clone()).await;
        self.serve("/preview/outrageous-0.4.1.tar.gz", package_tar_gz()).await;
        let mut t = entry("template:uni-ms-thesis", "0.1.0+tw.1", self.url("/tpl.tar.zst"), &tpl, Some(&self.key));
        t.requires = vec!["fonts-thesis".into()];
        t.packages = vec!["@preview/outrageous:0.4.1".into()];
        t.unofficial = true;
        t.extras = vec![Extra {
            id: "logo".into(),
            url: self.url("/logo.svg"),
            sha256: sha256_bytes(LOGO),
            path: Some("extras/logo.svg".into()),
            fallback: Some("assets/placeholder-logo.svg".into()),
        }];
        Manifest {
            schema: 1,
            generated: None,
            dev: false,
            components: vec![
                entry("typst-engine", "0.15.1", self.url("/engine.tar.zst"), &engine, Some(&self.key)),
                entry("fonts-thesis", "1", self.url("/fonts.tar.zst"), &fonts, Some(&self.key)),
                entry("styles-csl", "1", self.url("/styles.tar.zst"), b"never served", Some(&self.key)),
                t,
            ],
            extra: Default::default(),
        }
    }

    async fn publish(&self, m: &Manifest) {
        let json = m.to_json().into_bytes();
        self.serve("/components.json.minisig", self.key.sign(&json).into_bytes()).await;
        self.serve("/components.json", json).await;
    }

    fn manager(&self) -> Arc<ComponentsManager> {
        Arc::new(ComponentsManager::new(ManagerConfig {
            components_dir: self.components.path().to_path_buf(),
            manifest_url: Some(self.url("/components.json")),
            dev_override: false,
            public_key: Some(self.key.public_b64.clone()),
            allow_unsigned_dev: true,
            packages_url: self.server.uri(),
            max_parallel: 3,
            bundled_engine: None,
        }))
    }

    fn dir(&self) -> PathBuf {
        self.components.path().to_path_buf()
    }
}

fn recorder() -> (ProgressFn, Arc<Mutex<Vec<InstallProgress>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let l = log.clone();
    (Arc::new(move |p| l.lock().unwrap().push(p)), log)
}

fn phases(log: &Mutex<Vec<InstallProgress>>, id: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for p in log.lock().unwrap().iter().filter(|p| p.id == id) {
        let name = match p.state {
            ComponentState::Queued => "queued",
            ComponentState::Downloading { .. } => "downloading",
            ComponentState::Verifying => "verifying",
            ComponentState::Installing => "installing",
            ComponentState::Installed => "installed",
            ComponentState::Failed { .. } => "failed",
            _ => "other",
        };
        if out.last() != Some(&name) {
            out.push(name);
        }
    }
    out
}

#[tokio::test]
async fn installs_signed_components_with_extras_and_packages() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    f.publish(&m).await;
    f.serve("/logo.svg", LOGO.to_vec()).await;
    let mgr = f.manager();

    let plan = mgr.plan(&["typst-engine".into(), "template:uni-ms-thesis".into()]).await;
    let ids: Vec<_> = plan.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["typst-engine", "template:uni-ms-thesis", "fonts-thesis"], "requires resolved");
    assert_eq!(plan.download_size, m.components[0].size + m.components[1].size + m.components[3].size);
    assert!(!plan.offline);

    let (cb, log) = recorder();
    let results = mgr.install(&["typst-engine".into(), "template:uni-ms-thesis".into()], cb).await;
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    assert_eq!(phases(&log, "typst-engine"), ["queued", "downloading", "verifying", "installing", "installed"]);
    assert!(log.lock().unwrap().iter().any(|p| p.log.as_deref().is_some_and(|l| l.contains("127.0.0.1"))));

    let d = f.dir();
    let engine = d.join("typst-engine/0.15.1/tw-typst-engine");
    assert!(engine.is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&engine).unwrap().permissions().mode() & 0o111, 0o111);
    }
    assert!(d.join("fonts/thesis-1/LICENSE-GUST.txt").is_file());
    let tpl = d.join("templates/uni-ms-thesis/0.1.0+tw.1");
    assert_eq!(std::fs::read(tpl.join("extras/logo.svg")).unwrap(), LOGO);
    assert!(d.join("packages/preview/outrageous/0.4.1/typst.toml").is_file());
    assert!(!d.join(".downloads").read_dir().unwrap().any(|_| true), "part files cleaned up");

    let installed = mgr.installed();
    let t = installed.latest("template:uni-ms-thesis").unwrap();
    assert!(!t.extras["logo"].placeholder);
    assert_eq!(t.packages, ["@preview/outrageous:0.4.1"]);
    assert_eq!(mgr.font_dirs(), vec![d.join("fonts/thesis-1")]);

    let overview = mgr.overview().await;
    assert!(overview.typst_ready);
    assert_eq!(overview.latest_typst.as_deref(), Some("0.15.1"));
    let state = |id: &str| overview.components.iter().find(|c| c.id == id).unwrap().state.clone();
    assert_eq!(state("typst-engine"), ComponentState::Installed);
    assert_eq!(state("styles-csl"), ComponentState::NotInstalled);
    assert_eq!(overview.components[0].label, "Typst compiler");

    // Re-installing is a no-op.
    let (cb, log) = recorder();
    mgr.install(&["typst-engine".into()], cb).await;
    assert_eq!(phases(&log, "typst-engine"), ["installed"]);

    // Remove.
    mgr.remove("typst-engine").unwrap();
    assert!(!d.join("typst-engine/0.15.1").exists());
    assert!(mgr.installed().latest("typst-engine").is_none());
    assert!(matches!(mgr.remove("typst-engine"), Err(ComponentError::NotFound(_))));
}

/// More packages for the same TeX Live year: everybody who has the older pack is offered the new one.
#[tokio::test]
async fn a_new_pack_of_the_same_version_is_an_update() {
    let f = Fixture::new().await;
    let mut manifest = f.standard_manifest().await;
    f.publish(&manifest).await;
    let mgr = f.manager();
    mgr.install(&["typst-engine".into()], recorder().0).await;

    f.server.reset().await;
    let engine = archive(f.work.path(), "engine2", &[("tw-typst-engine", b"second pack")]);
    f.serve("/engine2.tar.zst", engine.clone()).await;
    manifest.components[0] = ManifestEntry {
        revision: 1,
        ..entry("typst-engine", "0.15.1", f.url("/engine2.tar.zst"), &engine, Some(&f.key))
    };
    f.publish(&manifest).await;
    let mgr = f.manager();
    mgr.refresh().await;
    let state = |o: crate::model::ComponentsOverview| o.components[0].state.clone();
    assert_eq!(state(mgr.overview().await), ComponentState::UpdateAvailable);

    mgr.install(&["typst-engine".into()], recorder().0).await;
    assert_eq!(state(mgr.overview().await), ComponentState::Installed);
    assert_eq!(std::fs::read(f.dir().join("typst-engine/0.15.1/tw-typst-engine")).unwrap(), b"second pack");
}

#[tokio::test]
async fn bad_sha_is_rejected_with_retry_state() {
    let f = Fixture::new().await;
    let mut m = f.standard_manifest().await;
    m.components[0].sha256 = sha256_bytes(b"something else");
    f.publish(&m).await;
    let mgr = f.manager();
    let (cb, log) = recorder();
    let r = mgr.install(&["typst-engine".into()], cb).await;
    assert!(matches!(r[0].1, Err(ComponentError::Checksum { .. })));
    assert_eq!(phases(&log, "typst-engine"), ["queued", "downloading", "verifying", "failed"]);
    let last = log.lock().unwrap().last().unwrap().state.clone();
    assert_eq!(last, ComponentState::Failed { reason: "Download corrupted (checksum mismatch)".into() });
    assert!(!f.dir().join("typst-engine/0.15.1").exists());
    assert!(!f.dir().join(".downloads").read_dir().unwrap().any(|_| true), "corrupt part deleted");
    // The row keeps showing the failure until a retry.
    let o = mgr.overview().await;
    assert!(matches!(o.components[0].state, ComponentState::Failed { .. }));
}

#[tokio::test]
async fn bad_archive_signature_is_rejected() {
    let f = Fixture::new().await;
    let mut m = f.standard_manifest().await;
    m.components[0].minisig = Some(TestKey::generate().sign(b"other"));
    f.publish(&m).await;
    let r = f.manager().install(&["typst-engine".into()], recorder().0).await;
    assert!(matches!(r[0].1, Err(ComponentError::Signature(_))), "{r:?}");
}

#[tokio::test]
async fn bad_manifest_signature_is_rejected() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    let json = m.to_json().into_bytes();
    f.serve("/components.json.minisig", TestKey::generate().sign(&json).into_bytes()).await;
    f.serve("/components.json", json).await;
    let mgr = f.manager();
    let r = mgr.install(&["typst-engine".into()], recorder().0).await;
    assert!(matches!(r[0].1, Err(ComponentError::Signature(_))), "{r:?}");
    assert!(!f.dir().join("manifest-cache.json").exists(), "unverified manifest is not cached");
}

#[tokio::test]
async fn missing_public_key_refuses_signed_manifests() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    f.publish(&m).await;
    let mut cfg = f.manager().config().clone();
    cfg.public_key = None;
    let mgr = Arc::new(ComponentsManager::new(cfg));
    let r = mgr.install(&["typst-engine".into()], recorder().0).await;
    assert_eq!(r[0].1, Err(ComponentError::NoKey));
}

#[tokio::test]
async fn offline_without_cache_fails_cleanly() {
    let components = tempfile::tempdir().unwrap();
    let mgr = Arc::new(ComponentsManager::new(ManagerConfig {
        components_dir: components.path().to_path_buf(),
        manifest_url: Some("http://127.0.0.1:9/components.json".into()),
        dev_override: false,
        public_key: Some(TestKey::generate().public_b64),
        allow_unsigned_dev: false,
        packages_url: "http://127.0.0.1:9".into(),
        max_parallel: 3,
        bundled_engine: None,
    }));
    let o = mgr.overview().await;
    assert!(o.offline && !o.typst_ready);
    assert_eq!(o.components.len(), 5, "fallback rows with design sizes incl. TeX Live");
    let tex = o.components.iter().find(|c| c.id == "tex").expect("TeX Live row");
    let tex_sizes = if cfg!(target_os = "linux") { (125 << 20, 368 << 20) } else { (205 << 20, 544 << 20) };
    assert_eq!((tex.size, tex.installed_size), tex_sizes);
    let plan = mgr.plan(&["typst-engine".into(), "fonts-thesis".into()]).await;
    assert!(plan.offline && plan.download_size == (12 << 20) + (28 << 20));
    let (cb, log) = recorder();
    let r = mgr.install(&["typst-engine".into()], cb).await;
    assert!(matches!(r[0].1, Err(ComponentError::Network(_))));
    assert_eq!(log.lock().unwrap()[0].state, ComponentState::Failed { reason: "Couldn't download".into() });
    let o = mgr.overview().await;
    assert_eq!(o.components[0].state, ComponentState::Failed { reason: "Couldn't download".into() });
}

#[tokio::test]
async fn offline_uses_verified_cache_and_download_failure_is_inline() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    f.publish(&m).await;
    f.manager().overview().await; // caches the manifest
    assert!(f.dir().join("manifest-cache.json").is_file());
    // Host goes away (unreachable manifest + archive URLs come from the cache).
    let mut cfg = f.manager().config().clone();
    cfg.manifest_url = Some("http://127.0.0.1:9/components.json".into());
    let cache = std::fs::read_to_string(f.dir().join("manifest-cache.json")).unwrap();
    let cache = cache.replace(&f.server.uri(), "http://127.0.0.1:9");
    std::fs::write(f.dir().join("manifest-cache.json"), &cache).unwrap();
    std::fs::write(f.dir().join("manifest-cache.json.minisig"), f.key.sign(cache.as_bytes())).unwrap();
    let mgr = Arc::new(ComponentsManager::new(cfg));
    let o = mgr.overview().await;
    assert!(o.offline);
    assert_eq!(o.latest_typst.as_deref(), Some("0.15.1"));
    let r = mgr.install(&["fonts-thesis".into()], recorder().0).await;
    assert_eq!(r[0].1.as_ref().unwrap_err().reason(), "Couldn't download");
}

#[tokio::test]
async fn blocked_logo_uses_placeholder() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    f.publish(&m).await;
    Mock::given(method("GET")).and(path("/logo.svg")).respond_with(ResponseTemplate::new(403)).mount(&f.server).await;
    let r = f.manager().install(&["template:uni-ms-thesis".into()], recorder().0).await;
    assert!(r.iter().all(|(_, r)| r.is_ok()), "{r:?}");
    let tpl = f.dir().join("templates/uni-ms-thesis/0.1.0+tw.1");
    assert_eq!(std::fs::read(tpl.join("extras/logo.svg")).unwrap(), b"<svg>placeholder</svg>");
    assert!(f.manager().installed().latest("template:uni-ms-thesis").unwrap().extras["logo"].placeholder);
}

#[tokio::test]
async fn tampered_logo_uses_placeholder() {
    let f = Fixture::new().await;
    let m = f.standard_manifest().await;
    f.publish(&m).await;
    f.serve("/logo.svg", b"<svg>tampered</svg>".to_vec()).await;
    f.manager().install(&["template:uni-ms-thesis".into()], recorder().0).await;
    let tpl = f.dir().join("templates/uni-ms-thesis/0.1.0+tw.1");
    assert_eq!(std::fs::read(tpl.join("extras/logo.svg")).unwrap(), b"<svg>placeholder</svg>");
}

#[tokio::test]
async fn dev_manifest_skips_signatures_only_when_overridden() {
    let f = Fixture::new().await;
    let w = f.work.path();
    let fonts = archive(w, "devfonts", &[("a.otf", b"font")]);
    let fonts_path = w.join("devfonts.tar.zst");
    let m = Manifest {
        schema: 1,
        generated: None,
        dev: true,
        components: vec![entry(
            "fonts-thesis",
            "1",
            url::Url::from_file_path(&fonts_path).unwrap().to_string(),
            &fonts,
            None,
        )],
        extra: Default::default(),
    };
    let manifest_path = w.join("dev-manifest.json");
    std::fs::write(&manifest_path, m.to_json()).unwrap();
    let base = ManagerConfig {
        components_dir: f.dir(),
        manifest_url: Some(url::Url::from_file_path(&manifest_path).unwrap().to_string()),
        dev_override: true,
        public_key: None,
        allow_unsigned_dev: true,
        packages_url: f.server.uri(),
        max_parallel: 3,
        bundled_engine: None,
    };
    let r = Arc::new(ComponentsManager::new(base.clone())).install(&["fonts-thesis".into()], recorder().0).await;
    assert!(r[0].1.is_ok(), "{r:?}");
    assert!(f.dir().join("fonts/thesis-1/a.otf").is_file());

    // Same manifest from the production URL (no override) → signatures required.
    let r = Arc::new(ComponentsManager::new(ManagerConfig { dev_override: false, ..base.clone() }))
        .install(&["fonts-thesis".into()], recorder().0)
        .await;
    assert_eq!(r[0].1, Err(ComponentError::NoKey));
    // Release builds without the opt-in flag → refused as well.
    let r = Arc::new(ComponentsManager::new(ManagerConfig { allow_unsigned_dev: false, ..base }))
        .install(&["fonts-thesis".into()], recorder().0)
        .await;
    assert_eq!(r[0].1, Err(ComponentError::NoKey));
}

#[tokio::test]
async fn cancel_marks_failed_and_keeps_partial() {
    let f = Fixture::new().await;
    let mut m = f.standard_manifest().await;
    let big = vec![7u8; 300_000];
    m.components[1] = entry("fonts-thesis", "1", f.url("/slow.tar.zst"), &big, Some(&f.key));
    Mock::given(method("GET"))
        .and(path("/slow.tar.zst"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(big).set_delay(Duration::from_secs(10)))
        .mount(&f.server)
        .await;
    f.publish(&m).await;
    let mgr = f.manager();
    let m2 = mgr.clone();
    let task = tokio::spawn(async move { m2.install(&["fonts-thesis".into()], recorder().0).await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let o = mgr.overview().await;
    assert!(matches!(o.components[1].state, ComponentState::Downloading { .. }), "{:?}", o.components[1].state);
    mgr.cancel(Some("fonts-thesis"));
    let r = tokio::time::timeout(Duration::from_secs(5), task).await.unwrap().unwrap();
    assert_eq!(r[0].1, Err(ComponentError::Cancelled));
}

#[tokio::test]
async fn at_most_three_downloads_in_parallel() {
    let f = Fixture::new().await;
    let mut comps = Vec::new();
    for i in 0..4 {
        let data = archive(f.work.path(), &format!("d{i}"), &[("x", b"x")]);
        let p = format!("/d{i}.tar.zst");
        Mock::given(method("GET"))
            .and(path(p.as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(data.clone()).set_delay(Duration::from_millis(400)))
            .mount(&f.server)
            .await;
        comps.push(entry(&format!("dict:l{i}"), "1", f.url(&p), &data, Some(&f.key)));
    }
    let m = Manifest { schema: 1, generated: None, dev: false, components: comps, extra: Default::default() };
    f.publish(&m).await;
    let mgr = f.manager();
    let started = Instant::now();
    let r = mgr.install(&(0..4).map(|i| format!("dict:l{i}")).collect::<Vec<_>>(), recorder().0).await;
    assert!(r.iter().all(|(_, r)| r.is_ok()));
    // 4 jobs, 3 slots, 400 ms each → at least two rounds.
    assert!(started.elapsed() >= Duration::from_millis(800), "{:?}", started.elapsed());
}

#[tokio::test]
async fn bundled_engine_counts_as_installed_and_is_never_deleted() {
    let f = Fixture::new().await;
    let engine = f.work.path().join("tw-typst-engine");
    std::fs::write(&engine, b"#!/bin/sh\necho engine\n").unwrap();
    let mgr = ComponentsManager::new(ManagerConfig {
        components_dir: f.dir(),
        manifest_url: None,
        dev_override: false,
        public_key: None,
        allow_unsigned_dev: true,
        packages_url: f.server.uri(),
        max_parallel: 3,
        bundled_engine: Some(crate::BundledEngine { version: "0.15.1".into(), path: engine.clone() }),
    });
    assert_eq!(mgr.installed_version("typst-engine").as_deref(), Some("0.15.1"));
    assert!(mgr.installed().dir(&f.dir(), "typst-engine").is_some());
    let row = mgr.overview().await.components.into_iter().find(|c| c.id == "typst-engine").unwrap();
    assert!(row.bundled && row.state == ComponentState::Installed, "{row:?}");
    assert_eq!(row.installed_size, engine.metadata().unwrap().len());

    assert!(matches!(mgr.remove("typst-engine"), Err(ComponentError::NotFound(_))));
    assert!(engine.is_file(), "a bundled engine is not removed from the package");
    assert!(Installed::load(&f.dir()).components.is_empty(), "the package's path is never saved");
}
