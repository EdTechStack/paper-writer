//! Milestones: annotated tags `milestone/vNN` on a version commit. Tag message =
//! title (+ note) + `Thesis-Export*` trailers (the PDF the supervisor saw).

use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use git2::{ObjectType, Oid};
use tw_core::AppResult;

use crate::history::resolve_in;
use crate::repo::{open, signature};
use crate::trailers::{self, Trailers};
use crate::{Author, git_err};

pub const TAG_PREFIX: &str = "milestone/";

pub fn milestone_tag(version: u32) -> String {
    format!("{TAG_PREFIX}v{version}")
}

/// The next free milestone number: highest tag (or legacy numbered version) + 1.
pub fn next_number(root: &Path) -> AppResult<u32> {
    let repo = open(root)?;
    let highest = crate::history::milestone_numbers(&repo).into_values().max().unwrap_or(0);
    Ok(highest + 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MilestoneInfo {
    pub title: String,
    pub note: Option<String>,
    /// Project-relative export path (`exports/Thesis_v22_review.pdf`).
    pub export: Option<String>,
    pub export_sha: Option<String>,
    pub export_pages: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Milestone {
    /// `milestone/v22`.
    pub tag: String,
    pub version: Option<u32>,
    /// Tagged commit id.
    pub commit: String,
    pub title: String,
    pub note: Option<String>,
    pub export: Option<String>,
    pub export_sha: Option<String>,
    pub export_pages: Option<u32>,
    pub time: DateTime<Utc>,
}

/// Tag `rev` (a version commit) as `milestone/v<version>`. Idempotent: an existing tag
/// is returned unchanged (tags are pushed; never rewritten).
pub fn create_milestone(
    root: &Path,
    rev: &str,
    version: u32,
    info: &MilestoneInfo,
    author: &Author,
) -> AppResult<Milestone> {
    let repo = open(root)?;
    let name = milestone_tag(version);
    if let Some(m) = milestones(root)?.into_iter().find(|m| m.tag == name) {
        return Ok(m);
    }
    let id = resolve_in(&repo, rev)?;
    let target = repo
        .find_object(Oid::from_str(&id).map_err(git_err("Invalid commit"))?, Some(ObjectType::Commit))
        .map_err(git_err("Version not found"))?;
    let t = Trailers {
        export: info.export.clone(),
        export_sha: info.export_sha.clone(),
        export_pages: info.export_pages,
        ..Default::default()
    };
    let message = trailers::format(&info.title, info.note.as_deref(), &t);
    let sig = signature(&repo, author)?;
    let time = Utc.timestamp_opt(sig.when().seconds(), 0).single().unwrap_or_default();
    repo.tag(&name, &target, &sig, &message, false).map_err(git_err("Could not save the milestone"))?;
    tracing::info!(tag = %name, commit = %id, "milestone created");
    Ok(Milestone {
        tag: name,
        version: Some(version),
        commit: id,
        title: info.title.clone(),
        note: info.note.clone().filter(|n| !n.trim().is_empty()),
        export: info.export.clone(),
        export_sha: info.export_sha.clone(),
        export_pages: info.export_pages,
        time,
    })
}

/// Every `milestone/*` tag, newest version first.
pub fn milestones(root: &Path) -> AppResult<Vec<Milestone>> {
    let repo = open(root)?;
    let names = repo.tag_names(Some(&format!("{TAG_PREFIX}*"))).map_err(git_err("Could not read milestones"))?;
    let mut out = Vec::new();
    for name in names.iter().flatten() {
        let Ok(r) = repo.find_reference(&format!("refs/tags/{name}")) else { continue };
        let Ok(commit) = r.peel_to_commit() else { continue };
        let (message, time) = match r.peel(ObjectType::Tag).ok().and_then(|o| o.into_tag().ok()) {
            Some(tag) => {
                let t = tag.tagger().map(|s| s.when().seconds()).unwrap_or(commit.time().seconds());
                (tag.message().ok().flatten().unwrap_or_default().to_string(), t)
            }
            // A lightweight tag: title from the commit.
            None => (commit.summary().ok().flatten().unwrap_or_default().to_string(), commit.time().seconds()),
        };
        let msg = trailers::parse(&message);
        out.push(Milestone {
            tag: name.to_string(),
            version: name.strip_prefix(TAG_PREFIX).and_then(|v| v.trim_start_matches('v').parse().ok()),
            commit: commit.id().to_string(),
            title: msg.title,
            note: (!msg.body.is_empty()).then_some(msg.body),
            export: msg.trailers.export,
            export_sha: msg.trailers.export_sha,
            export_pages: msg.trailers.export_pages,
            time: Utc.timestamp_opt(time, 0).single().unwrap_or_default(),
        });
    }
    out.sort_by(|a, b| b.version.cmp(&a.version).then(b.time.cmp(&a.time)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{author, repo};

    #[test]
    fn init_is_milestone_v1_and_numbering_continues() {
        let (_t, dir) = repo();
        let all = milestones(&dir).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].tag, "milestone/v1");
        assert_eq!(all[0].title, "Create thesis");
        assert_eq!(next_number(&dir).unwrap(), 2);
    }

    #[test]
    fn milestone_is_an_annotated_tag_with_export_trailers() {
        let (_t, dir) = repo();
        let info = MilestoneInfo {
            title: "Sent to supervisor".into(),
            note: Some("Chapters 1–3".into()),
            export: Some("exports/Thesis_v1_review.pdf".into()),
            export_sha: Some("abc123".into()),
            export_pages: Some(38),
        };
        let m = create_milestone(&dir, "v1", 2, &info, &author()).unwrap();
        assert_eq!(m.tag, "milestone/v2");
        assert_eq!(m.version, Some(2));
        assert_eq!(m.title, "Sent to supervisor");
        assert_eq!(m.note.as_deref(), Some("Chapters 1–3"));
        assert_eq!(m.export_pages, Some(38));
        assert_eq!(m.commit, crate::head_id(&dir).unwrap());
        let repo = git2::Repository::open(&dir).unwrap();
        let tag = repo.find_reference("refs/tags/milestone/v2").unwrap().peel(ObjectType::Tag).unwrap();
        let msg = tag.as_tag().unwrap().message().unwrap().unwrap().to_string();
        assert!(msg.contains("Thesis-Export: exports/Thesis_v1_review.pdf"));
        assert!(msg.contains("Thesis-Export-Pages: 38"));
        // Idempotent; never rewritten.
        let again =
            create_milestone(&dir, "v1", 2, &MilestoneInfo { title: "Other".into(), ..Default::default() }, &author())
                .unwrap();
        assert_eq!(again.title, "Sent to supervisor");
        assert_eq!(milestones(&dir).unwrap().len(), 2);
    }
}
