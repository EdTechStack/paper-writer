//! The Tauri `AppHandle` as the [`Notifier`] for background work: emits typed events.

use tauri::{AppHandle, Runtime};
use tauri_specta::Event;

use crate::events::{
    BlocksChanged, ComponentsChanged, FsChanged, ProjectsChanged, ResearchEvent, VcsStatus, WriteEvent,
};
use crate::state::Notifier;

pub struct TauriNotifier<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> Notifier for TauriNotifier<R> {
    fn projects_changed(&self) {
        crate::probe::event("projects://changed");
        if let Err(e) = ProjectsChanged.emit(&self.0) {
            tracing::warn!("emit projects://changed failed: {e}");
        }
    }
    fn fs_changed(&self, event: FsChanged) {
        crate::probe::event("fs://changed");
        if let Err(e) = event.emit(&self.0) {
            tracing::warn!("emit fs://changed failed: {e}");
        }
    }
    fn vcs_status(&self, event: VcsStatus) {
        tracing::info!(project = %event.project_id, state = %event.state, "vcs status");
        if let Err(e) = event.emit(&self.0) {
            tracing::warn!("emit vcs://status failed: {e}");
        }
    }
    fn components_changed(&self) {
        if let Err(e) = ComponentsChanged.emit(&self.0) {
            tracing::warn!("emit components://changed failed: {e}");
        }
    }
    fn write_event(&self, event: WriteEvent) {
        let h = &self.0;
        crate::probe::event(match &event {
            WriteEvent::Compiled(_) => "engine://compiled",
            WriteEvent::ProjectWarnings(_) => "engine://project-warnings",
            WriteEvent::EngineStatus(_) => "engine://status",
            WriteEvent::PackageProgress(_) => "engine://package-progress",
            WriteEvent::OutlineChanged(_) => "outline://changed",
            WriteEvent::DocExternal(_) => "doc://external",
            WriteEvent::DocPatched(_) => "doc://patched",
            WriteEvent::DocSaved(_) => "doc://saved",
            WriteEvent::ExportProgress(_) => "export://progress",
            WriteEvent::ExportFinished(_) => "export://finished",
        });
        let r = match event {
            WriteEvent::Compiled(e) => e.emit(h),
            WriteEvent::ProjectWarnings(e) => e.emit(h),
            WriteEvent::EngineStatus(e) => e.emit(h),
            WriteEvent::PackageProgress(e) => e.emit(h),
            WriteEvent::OutlineChanged(e) => e.emit(h),
            WriteEvent::DocExternal(e) => e.emit(h),
            WriteEvent::DocPatched(e) => e.emit(h),
            WriteEvent::DocSaved(e) => e.emit(h),
            WriteEvent::ExportProgress(e) => e.emit(h),
            WriteEvent::ExportFinished(e) => e.emit(h),
        };
        if let Err(e) = r {
            tracing::warn!("emit write event failed: {e}");
        }
    }
    fn history_changed(&self, event: crate::commands::history::HistoryChanged) {
        crate::probe::event("vcs://history");
        if let Err(e) = event.emit(&self.0) {
            tracing::warn!("emit vcs://history failed: {e}");
        }
    }
    fn blocks_changed(&self) {
        crate::probe::event("blocks://changed");
        if let Err(e) = BlocksChanged.emit(&self.0) {
            tracing::warn!("emit blocks://changed failed: {e}");
        }
    }
    fn research_event(&self, event: ResearchEvent) {
        let h = &self.0;
        crate::probe::event(match &event {
            ResearchEvent::LibraryChanged(_) => "library://changed",
            ResearchEvent::ImportProgress(_) => "import://progress",
            ResearchEvent::NotesChanged(_) => "notes://changed",
            ResearchEvent::NotesWindow(_) => "window://notes",
        });
        let r = match event {
            ResearchEvent::LibraryChanged(e) => e.emit(h),
            ResearchEvent::ImportProgress(e) => e.emit(h),
            ResearchEvent::NotesChanged(e) => e.emit(h),
            ResearchEvent::NotesWindow(e) => e.emit(h),
        };
        if let Err(e) = r {
            tracing::warn!("emit research event failed: {e}");
        }
    }
    fn backup_status(&self, event: crate::commands::sync::BackupStatusEvent) {
        crate::probe::event("vcs://backup");
        if let Err(e) = event.emit(&self.0) {
            tracing::warn!("emit vcs://backup failed: {e}");
        }
    }
}
