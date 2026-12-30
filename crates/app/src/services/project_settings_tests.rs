//! Settings › This project (Issue 13 §4): comment-preserving manifest edits,
//! registry/event/history follow-through, validation, overrides and spell check.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tw_core::project::{Language, Project, ProjectFilter, ProjectKind, ProjectSort, ProjectStatus};
use tw_core::{ErrorKind, ProjectId};

use super::*;
use crate::commands::project_settings::ProjectSettingChange as C;
use crate::events::{FsChanged, VcsStatus};
use crate::services::frontmatter::tests::demo;
use crate::services::write::spell::active_languages;
use crate::state::Notifier;

#[derive(Default)]
struct Events(AtomicUsize);

impl Notifier for Events {
    fn projects_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
}

fn demo_with_events() -> (crate::services::frontmatter::tests::Demo, Arc<Events>) {
    let d = demo();
    let events = Arc::new(Events::default());
    d.state.set_notifier(events.clone());
    (d, events)
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

fn due(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_change_writes_only_its_manifest_and_keeps_comments_and_unknown_keys() {
    let (d, events) = demo_with_events();
    let root = d.thesis_root.clone();
    let manifest_path = root.join(tw_core::project::MANIFEST_FILE);
    // Comments and an unknown root key must survive every setting change.
    let original = std::fs::read_to_string(&manifest_path).unwrap();
    let seeded = format!("# Keep this comment.\nfuture_key = \"kept\"\n{original}");
    tw_core::fsutil::write_atomic(&manifest_path, seeded.as_bytes()).unwrap();
    let settings_before = read(&d.state.paths.settings());
    let other_root = d.state.store.require_project(d.bachelor).unwrap().path;
    let other_before = read(&other_root.join(tw_core::project::MANIFEST_FILE));

    let updates = vec![
        C::Kind(ProjectKind::Paper),
        C::Field(Some("  History of Science  ".into())),
        C::Due(Some(due(2027, 3, 15))),
        C::PageLimit(Some(120)),
        C::Status(ProjectStatus::Submitted),
        C::SpellLanguages(Some(vec!["de_DE".into()])),
        C::DefaultPreset(Some("review".into())),
    ];
    let n_updates = updates.len();
    for update in updates {
        let change = update.clone();
        let got = svc_update(&d.state, d.thesis, update).await.unwrap();
        let raw = std::fs::read_to_string(&manifest_path).unwrap();
        assert!(raw.contains("# Keep this comment."), "{change:?} lost the comment:\n{raw}");
        assert!(raw.contains("future_key = \"kept\""), "{change:?} lost the unknown key:\n{raw}");
        assert_eq!(read(&d.state.paths.settings()), settings_before, "{change:?} changed settings.toml");
        assert_eq!(
            read(&other_root.join(tw_core::project::MANIFEST_FILE)),
            other_before,
            "{change:?} changed another project"
        );
        match change {
            C::Kind(k) => assert_eq!(got.kind, k),
            C::Field(f) => assert_eq!(got.field, f.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())),
            C::Due(v) => assert_eq!(got.due, v),
            C::PageLimit(v) => assert_eq!(got.page_limit, v),
            C::Status(v) => assert_eq!(got.status, v),
            C::SpellLanguages(v) => assert_eq!(got.spell_languages, v),
            C::DefaultPreset(v) => assert_eq!(got.default_preset, v),
        }
        // The manifest on disk parses and its template/text did not change.
        let m = tw_core::project::read_manifest(&root).unwrap();
        assert_eq!(m.template.id, "uni-ms-thesis");
        assert_eq!(m.title, "When to Retrieve: Adaptive Retrieval for Grounded Language Generation");
    }
    assert!(events.0.load(Ordering::SeqCst) >= n_updates, "projects://changed was not sent for every change");

    // The registry follows immediately (00B card label / due date).
    let list = crate::services::projects::list(&d.state, ProjectFilter::All, ProjectSort::Recent).unwrap();
    let card = list.projects.iter().find(|p| p.id == d.thesis).unwrap();
    assert_eq!(card.kind, ProjectKind::Paper);
    assert_eq!(card.due, Some(due(2027, 3, 15)));
    assert_eq!(card.status, ProjectStatus::Submitted);

    // Clearing the default export removes the presets written only for the mark.
    let cleared = svc_update(&d.state, d.thesis, C::DefaultPreset(None)).await.unwrap();
    assert_eq!(cleared.default_preset, None);
    let raw = std::fs::read_to_string(&manifest_path).unwrap();
    assert!(!raw.contains("[[export.presets]]"), "{raw}");
    assert!(raw.contains("# Keep this comment.") && raw.contains("future_key = \"kept\""));

    // Clearing the spell override removes [writing] and brings the general value back.
    let general = d.state.settings().editor.spell_languages;
    let cleared = svc_update(&d.state, d.thesis, C::SpellLanguages(None)).await.unwrap();
    assert_eq!(cleared.spell_languages, None);
    assert_eq!(active_languages(&d.state, d.thesis), general);
}

async fn svc_update(
    state: &AppState,
    id: ProjectId,
    change: C,
) -> AppResult<crate::commands::project_settings::ProjectSettings> {
    update(state, id, change).await
}

#[tokio::test(flavor = "multi_thread")]
async fn due_date_is_in_projects_list_at_once_and_survives_opening_elsewhere() {
    let d = demo();
    let new_due = due(2027, 3, 15);
    svc_update(&d.state, d.thesis, C::Due(Some(new_due))).await.unwrap();
    let list = crate::services::projects::list(&d.state, ProjectFilter::All, ProjectSort::Recent).unwrap();
    assert_eq!(list.projects.iter().find(|p| p.id == d.thesis).unwrap().due, Some(new_due));

    // Open the project folder from a different data folder: the date is in its file.
    let other = tempfile::tempdir().unwrap();
    let moved = other.path().join("thesis-copy");
    std::fs::create_dir_all(&moved).unwrap();
    std::fs::copy(d.thesis_root.join(tw_core::project::MANIFEST_FILE), moved.join(tw_core::project::MANIFEST_FILE))
        .unwrap();
    let opened = Project::open(&moved).unwrap();
    assert_eq!(opened.manifest.due, Some(new_due));
    assert_eq!(opened.manifest.kind, ProjectKind::MastersThesis);
}

#[tokio::test(flavor = "multi_thread")]
async fn change_is_in_history() {
    let d = demo();
    let before = vcs::head_id(&d.thesis_root).unwrap();
    svc_update(&d.state, d.thesis, C::Field(Some("History".into()))).await.unwrap();
    crate::services::vcs::autosave_now(&d.state, d.thesis).await.unwrap();
    let after = vcs::head_id(&d.thesis_root).unwrap();
    assert_ne!(after, before, "manifest edit did not become a history commit");
    // The forced settle may also commit the demo's already-dirty Papers area last,
    // so walk back to the Writing commit that holds the manifest change.
    let mut rev = after;
    let mut found = None;
    while let Ok(entry) = vcs::entry_of(&d.thesis_root, &rev) {
        if entry.files.iter().any(|p| p == tw_core::project::MANIFEST_FILE) {
            found = Some(entry);
            break;
        }
        let Some(parent) = entry.parents.first().cloned() else { break };
        rev = parent;
    }
    let entry = found.expect("manifest edit did not become a history commit");
    assert!(entry.title.starts_with("Writing: "), "{}", entry.title);
}

#[tokio::test(flavor = "multi_thread")]
async fn invalid_changes_are_refused_and_files_stay_identical() {
    let d = demo();
    let path = d.thesis_root.join(tw_core::project::MANIFEST_FILE);
    let before = read(&path);
    for bad in [
        C::PageLimit(Some(0)),
        C::PageLimit(Some(10_000)),
        C::Field(Some("x".repeat(201))),
        C::SpellLanguages(Some(vec!["xx_XX".into()])),
    ] {
        assert_eq!(svc_update(&d.state, d.thesis, bad).await.unwrap_err().kind, ErrorKind::Invalid);
        assert_eq!(read(&path), before, "an invalid change touched thesis.toml");
    }
    let missing = svc_update(&d.state, d.thesis, C::DefaultPreset(Some("nope".into()))).await;
    assert_eq!(missing.unwrap_err().kind, ErrorKind::NotFound);

    let trimmed = svc_update(&d.state, d.thesis, C::Field(Some("  Computer Science  ".into()))).await.unwrap();
    assert_eq!(trimmed.field.as_deref(), Some("Computer Science"));
    let cleared = svc_update(&d.state, d.thesis, C::Field(Some("   ".into()))).await.unwrap();
    assert_eq!(cleared.field, None);
    let max = svc_update(&d.state, d.thesis, C::Field(Some("y".repeat(200)))).await.unwrap();
    assert_eq!(max.field.as_deref().map(str::len), Some(200));
    assert_eq!(svc_update(&d.state, d.thesis, C::PageLimit(Some(9999))).await.unwrap().page_limit, Some(9999));
    let off = svc_update(&d.state, d.thesis, C::SpellLanguages(Some(vec![]))).await.unwrap();
    assert_eq!(off.spell_languages, Some(vec![]));
    assert!(std::fs::read_to_string(&path).unwrap().contains("spell_languages = []"));
}

#[tokio::test(flavor = "multi_thread")]
async fn general_settings_change_leaves_every_thesis_toml_identical() {
    let d = demo();
    let before: Vec<(std::path::PathBuf, Vec<u8>)> = d
        .state
        .store
        .all_projects()
        .unwrap()
        .into_iter()
        .map(|p| {
            let path = p.path.join(tw_core::project::MANIFEST_FILE);
            let bytes = read(&path);
            (path, bytes)
        })
        .collect();
    // Same persistence as Settings › General: only settings.toml changes.
    let mut settings = d.state.settings();
    settings.editor.spell_languages = vec!["de_DE".into()];
    settings.general.new_project_engine = Some(tw_core::project::EngineKind::Latex);
    settings.general.new_project_backup = false;
    tw_core::fsutil::write_toml_atomic(&d.state.paths.settings(), &settings).unwrap();
    *d.state.settings.write().unwrap() = settings;

    // The demo thesis's own override still wins; other projects follow the general value.
    assert_eq!(active_languages(&d.state, d.thesis), vec!["de_DE".to_string()]);
    assert_eq!(
        active_languages(&d.state, d.bachelor),
        vec!["de_DE".to_string()],
        "project without override reads the general setting"
    );
    for (path, bytes) in before {
        assert_eq!(read(&path), bytes, "general change touched {}", path.display());
    }
}

#[test]
fn new_projects_start_with_the_language_spell_override() {
    use crate::services::projects::writing_for_new_project;
    let general = vec!["en_US".to_string()];
    assert_eq!(writing_for_new_project(Language::De, &general).spell_languages, Some(vec!["de_DE".into()]));
    assert_eq!(
        writing_for_new_project(Language::EnDe, &general).spell_languages,
        Some(vec!["en_US".into(), "de_DE".into()])
    );
    assert_eq!(writing_for_new_project(Language::En, &general).spell_languages, None);
    assert_eq!(writing_for_new_project(Language::De, &["de_DE".into()]).spell_languages, Some(vec!["de_DE".into()]));
    assert_eq!(
        writing_for_new_project(Language::EnDe, &["de_DE".into()]).spell_languages,
        Some(vec!["en_US".into(), "de_DE".into()])
    );
    assert_eq!(writing_for_new_project(Language::En, &["de_DE".into()]).spell_languages, Some(vec!["en_US".into()]));
    // Spelling is off for all projects: a new project does not turn it back on.
    assert_eq!(writing_for_new_project(Language::En, &[]).spell_languages, None);
    assert_eq!(writing_for_new_project(Language::De, &[]).spell_languages, None);
    assert_eq!(writing_for_new_project(Language::EnDe, &[]).spell_languages, None);
}

async fn install_dicts(state: &AppState) {
    let progress: components::ProgressFn = Arc::new(|_| {});
    let results = state.components.install(&["dict:en_US".into(), "dict:de_DE".into()], progress).await;
    for (id, r) in results {
        assert!(r.is_ok(), "install {id}: {:?}", r.err());
    }
}

const SPELL_FILE: &str = "spell-test.typ";

async fn spell_words(state: &AppState, id: ProjectId, text: &str) -> Vec<String> {
    let root = state.store.require_project(id).unwrap().path;
    std::fs::write(root.join(SPELL_FILE), text).unwrap();
    let ranges = vec![crate::commands::outline::TextRange { from: 0, to: text.len() as u32 }];
    crate::services::write::spell::spell_check(state, id, SPELL_FILE, ranges)
        .await
        .unwrap()
        .into_iter()
        .map(|m| m.word)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn project_spell_languages_override_the_general_setting_and_back() {
    if std::env::var_os("TW_COMPONENTS_MANIFEST").is_none() {
        eprintln!("skipped: set TW_COMPONENTS_MANIFEST (dev manifest with dict:en_US and dict:de_DE)");
        return;
    }
    let d = demo();
    install_dicts(&d.state).await;

    // The demo Exposé has its own German spell check (Issue 13 §4 / board 20J).
    let german: ProjectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3D5".parse().unwrap();
    assert_eq!(svc_get(&d.state, german).await.unwrap().spell_languages, Some(vec!["de_DE".into()]));
    assert_eq!(
        crate::services::write::spell::spell_status_for(&d.state, german).await.unwrap().active,
        vec!["de_DE".to_string()]
    );
    let words = spell_words(&d.state, german, "The adaptive retrieval works.\n").await;
    assert!(!words.is_empty(), "German dictionary must flag an English sentence");
    assert!(words.iter().any(|w| w.eq_ignore_ascii_case("the") || w.eq_ignore_ascii_case("works")), "{words:?}");

    // The main thesis has no override and follows the general setting (default English).
    assert_eq!(svc_get(&d.state, d.thesis).await.unwrap().spell_languages, None);
    assert_eq!(active_languages(&d.state, d.thesis), d.state.settings().editor.spell_languages);
    let words = spell_words(&d.state, d.thesis, "Die Vergleichsverfahren works.\n").await;
    assert!(words.iter().any(|w| w == "Vergleichsverfahren"), "English dictionary must flag a German word: {words:?}");
    assert!(!words.iter().any(|w| w == "works"), "English dictionary accepts English: {words:?}");

    // Clearing the override brings the general setting back.
    svc_update(&d.state, german, C::SpellLanguages(None)).await.unwrap();
    assert_eq!(active_languages(&d.state, german), d.state.settings().editor.spell_languages);
    let words = spell_words(&d.state, german, "Die Vergleichsverfahren works.\n").await;
    assert!(words.iter().any(|w| w == "Vergleichsverfahren"), "{words:?}");

    // And the other way round: an English override on a German-only general setting.
    {
        let mut s = d.state.settings();
        s.editor.spell_languages = vec!["de_DE".into()];
        *d.state.settings.write().unwrap() = s;
    }
    assert_eq!(active_languages(&d.state, d.thesis), vec!["de_DE".to_string()]);
    svc_update(&d.state, d.thesis, C::SpellLanguages(Some(vec!["en_US".into()]))).await.unwrap();
    let words = spell_words(&d.state, d.thesis, "The Vergleichsverfahren works.\n").await;
    assert!(words.iter().any(|w| w == "Vergleichsverfahren"), "{words:?}");
    assert!(!words.iter().any(|w| w == "works"), "{words:?}");

    // Empty override = spell check off only in this project.
    svc_update(&d.state, d.thesis, C::SpellLanguages(Some(vec![]))).await.unwrap();
    assert!(spell_words(&d.state, d.thesis, "The Vergleichsverfahren works.\n").await.is_empty());
}

async fn svc_get(state: &AppState, id: ProjectId) -> AppResult<crate::commands::project_settings::ProjectSettings> {
    get(state, id).await
}
