//! Project-open hook for the one-time PR #9 migration (Issue 4 §13). All logic lives
//! in [`vcs::migrate`]; this only serializes it with other git writes in the
//! background and refreshes History.

use tw_core::ProjectId;

use super::{Ctx, after_commit, author_now};
use crate::services::blocking;
use crate::state::AppState;

/// Run `vcs::migrate` in the background (no-op for new / already migrated projects).
pub fn on_open(state: &AppState, id: ProjectId, root: std::path::PathBuf) {
    // Shared read-only projects are never rewritten (sharing is removed by `unshare`).
    if tw_core::project::Project::open(&root).map(|p| p.read_only()).unwrap_or(false) {
        return;
    }
    let ctx = Ctx::with_root(state, id, root);
    let pv = state.vcs.project(id);
    crate::services::write::spawn(async move {
        let out = {
            let ctx = ctx.clone();
            let pv = pv.clone();
            blocking(move || {
                let _g = pv.git_lock();
                let out = vcs::migrate(&ctx.root, &author_now(&ctx))?;
                if out.changed()
                    && let Some(head) = vcs::head_id(&ctx.root)
                {
                    after_commit(&ctx, &pv, &head, vcs::Kind::Migrate);
                }
                Ok(out)
            })
            .await
        };
        if let Err(e) = out {
            tracing::warn!(project = %id, error = %e, "project migration failed");
        }
    });
}
