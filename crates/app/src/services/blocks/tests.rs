//! Service tests: checks read the open buffer, saving emits `blocks://changed`,
//! demo blocks are listed, rendering uses the open cursor, delete + undo.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::cli::Cli;
use crate::commands::write::DocChange;
use crate::events::{FsChanged, VcsStatus};
use crate::state::Notifier;
use templates::blocks::{BlockDraft, BlockEntry, BlockPlacement, BlockSaveOutcome, BlockSaveRequest, BlockSyntax};
use tw_core::Paths;

#[test]
fn project_languages_map_to_tags_for_quote_forms() {
    use tw_core::project::Language;
    assert_eq!(language_tag(Language::En), "en");
    assert_eq!(language_tag(Language::De), "de");
    assert_eq!(language_tag(Language::EnDe), "en+de");
}

#[derive(Default)]
struct Events(AtomicUsize);

impl Notifier for Events {
    fn projects_changed(&self) {}
    fn fs_changed(&self, _: FsChanged) {}
    fn vcs_status(&self, _: VcsStatus) {}
    fn blocks_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn check_reads_the_open_buffer_then_save_render_delete_and_undo() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    tw_demo::seed(&paths, &store).unwrap();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let events = Arc::new(Events::default());
    state.set_notifier(events.clone());

    let project: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let session = state.write.get(&state, project).unwrap();
    let file = "chapters/03-retrieval.typ";
    let snapshot = session.open_doc(file).await.unwrap();
    let prefix = "Plain block from buffer. ";
    session.edit(file, snapshot.rev, vec![DocChange { from: 0, to: 0, insert: prefix.into() }]).await.unwrap();

    // The text comes from the open buffer, not from the file on disk.
    let disk = std::fs::read_to_string(session.root().join(file)).unwrap();
    assert!(!disk.contains("Plain block from buffer."));
    let check = super::check(
        &state,
        BlockCheckRequest { project_id: project, file: file.into(), from: 0, to: prefix.encode_utf16().count() as u32 },
    )
    .await
    .unwrap();
    assert!(check.complete);
    assert_eq!(check.syntax, BlockSyntax::Plain);
    assert_eq!(check.text, "Plain block from buffer.");
    assert_eq!(check.suggested_name, "Plain block from buffer");

    // Save → event; list holds the four demo blocks plus the new one.
    let outcome = super::save(
        &state,
        BlockSaveRequest {
            draft: BlockDraft {
                name: "Buffer block".into(),
                syntax: BlockSyntax::Plain,
                language: "en".into(),
                text: check.text,
                fields: vec![],
            },
            id: None,
            on_clash: None,
        },
    )
    .await
    .unwrap();
    let block = match outcome {
        BlockSaveOutcome::Saved { block, .. } => block,
        other => panic!("expected Saved, got {other:?}"),
    };
    assert_eq!(events.0.load(Ordering::SeqCst), 1);
    assert_eq!(block.name, "Buffer block");
    let entries = super::list(&state).await.unwrap();
    let blocks: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            BlockEntry::Block { block, .. } => Some(block.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(blocks.len(), 5, "{blocks:?}");
    for name in
        ["Author bio", "Methods: participants", "Declaration of originality", "Experience certificate", "Buffer block"]
    {
        assert!(blocks.contains(&name), "{blocks:?}");
    }

    // Render at cursor 0 of the open buffer: the line has text → inline.
    let rendered = super::render(
        &state,
        BlockRenderRequest { block_id: block.id.clone(), project_id: project, file: file.into(), cursor: 0 },
    )
    .await
    .unwrap();
    assert_eq!(rendered.placement, BlockPlacement::Inline);
    assert_eq!(rendered.text, "Plain block from buffer.");

    // Delete moves the file away; undo restores the same file and content.
    let file_name = entries
        .iter()
        .find_map(|e| match e {
            BlockEntry::Block { file, block: b } if b.id == block.id => Some(file.clone()),
            _ => None,
        })
        .unwrap();
    let block_path = state.paths.blocks().join(&file_name);
    let before = std::fs::read(&block_path).unwrap();
    let deleted = super::delete(&state, block.id.clone()).await.unwrap();
    assert_eq!(events.0.load(Ordering::SeqCst), 2);
    assert!(!block_path.exists());
    assert_eq!(deleted.file, file_name);
    let restored = super::undo_delete(&state, deleted.token.clone()).await.unwrap();
    assert_eq!(events.0.load(Ordering::SeqCst), 3);
    assert_eq!(restored, block);
    assert_eq!(std::fs::read(&block_path).unwrap(), before);
    // A second undo with the same token is refused.
    assert!(super::undo_delete(&state, deleted.token).await.is_err());
    session.stop_engine().await;
}
