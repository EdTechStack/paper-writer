//! `ExportHooks` implementation (Issue 4 §11): autosave all areas before an export,
//! "built from v24.3" (Writing label), "Save as milestone" with the exported PDF
//! (path/sha/pages), `next_version`, `diff_base`. `review_diff` belongs to slice `diffmark`.

use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use vcs::Kind;

use super::{after_commit, autosave_all, last_version};
use crate::commands::export::ExportRecordDto;
use crate::services::export::{ExportHooks, HookCtx};

pub struct VersioningHooks;

fn has_repo(root: &Path) -> bool {
    root.join(".git").exists()
}

fn sha256_file(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(hex::encode(h.finalize()))
}

impl ExportHooks for VersioningHooks {
    fn before_export(&self, ctx: &HookCtx, _preset_name: &str, _milestone: bool) -> Option<String> {
        if !has_repo(ctx.root()) {
            return None;
        }
        let pv = ctx.state.project(ctx.vcs.project_id);
        if let Err(e) = autosave_all(&ctx.vcs, &pv, true) {
            tracing::warn!(error = %e, "autosave before export failed");
        }
        if let Some(head) = vcs::head_id(ctx.root()) {
            *ctx.prepared_commit.lock().expect("prepared commit") = Some(head);
        }
        vcs::latest_label(ctx.root(), vcs::Area::Writing).ok().flatten().map(|l| format!("built from {l}"))
    }

    fn after_export(&self, ctx: &HookCtx, record: &ExportRecordDto, milestone: Option<&str>) {
        let Some(title) = milestone else { return };
        let root = ctx.root();
        let prepared = ctx.prepared_commit.lock().expect("prepared commit").clone();
        let Some(commit) = prepared.or_else(|| vcs::head_id(root)) else {
            tracing::warn!("milestone requested but the project has no history");
            return;
        };
        let path = Path::new(&record.path);
        let rel =
            path.strip_prefix(root).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or(record.path.clone());
        let info = vcs::MilestoneInfo {
            title: title.to_string(),
            note: None,
            export: Some(rel),
            export_sha: sha256_file(path),
            export_pages: record.pages,
        };
        let pv = ctx.state.project(ctx.vcs.project_id);
        let r = vcs::next_number(root).and_then(|n| {
            vcs::create_milestone(root, &commit, n, &info, &super::author_now(&ctx.vcs)).map(|m| m.commit)
        });
        match r {
            Ok(commit) => after_commit(&ctx.vcs, &pv, &commit, Kind::Autosave),
            Err(e) => tracing::warn!(error = %e, "milestone on export failed"),
        }
    }

    fn review_diff(&self, ctx: &HookCtx, base: &str) -> Option<Vec<(String, String)>> {
        match crate::services::diff::review_overlays(ctx.root(), base) {
            Ok(r) => Some(r.overlays),
            Err(e) => {
                tracing::warn!(error = %e, base, "review diff unavailable; exporting without marks");
                None
            }
        }
    }

    fn next_version(&self, ctx: &HookCtx) -> Option<u32> {
        if !has_repo(ctx.root()) {
            return None;
        }
        vcs::next_number(ctx.root()).ok()
    }

    fn diff_base(&self, ctx: &HookCtx, diff_against: &str) -> Option<String> {
        let root = ctx.root();
        if !has_repo(root) {
            return None;
        }
        match diff_against.trim() {
            "last-milestone" => last_version(root).ok()?.map(|(v, _)| format!("v{v}")),
            "last-version" => last_version(root).ok()?.map(|(v, _)| format!("v{v}")),
            v if v.starts_with('v') && v[1..].parse::<u32>().is_ok() => Some(v.to_string()),
            _ => None,
        }
    }

    fn built_from(&self, ctx: &HookCtx) -> Option<String> {
        if !has_repo(ctx.root()) {
            return None;
        }
        vcs::latest_label(ctx.root(), vcs::Area::Writing).ok().flatten().map(|l| format!("built from {l}"))
    }

    fn milestones_available(&self, ctx: &HookCtx) -> bool {
        has_repo(ctx.root())
    }
}
