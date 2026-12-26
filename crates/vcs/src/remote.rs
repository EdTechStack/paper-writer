//! Remote, fetch and push (Issue 1 §8.3, Issue 4 §4.1). Owner: slice `sync` (with
//! `sync.rs`, `clone.rs`).
//!
//! Push = `main` + `milestone/*` tags over HTTPS; the GitHub token reaches libgit2 only
//! through the in-memory credential callback (never a URL, config or log).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use git2::{Cred, CredentialType, FetchOptions, ObjectType, PushOptions, RemoteCallbacks, Repository};
use tw_core::{AppError, AppResult};

use crate::milestone::TAG_PREFIX;
use crate::{DEFAULT_BRANCH, REMOTE, git_err};

/// `refs/remotes/origin/main`: what GitHub had at the last fetch/push.
pub const TRACKING_REF: &str = "refs/remotes/origin/main";
/// Remote milestone tags stay out of `refs/tags/` so a fetch never moves a local tag.
pub const REMOTE_TAGS_PREFIX: &str = "refs/remotes/origin/tags/";

/// Which host the plain-language network errors are about. GitHub is the default
/// (and keeps its exact copy); Overleaf uses a personal token with user `git`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteHost {
    GitHub,
    Overleaf,
}

impl RemoteHost {
    fn label(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::Overleaf => "Overleaf",
        }
    }
}

/// HTTPS credentials for fetch/push. `Debug` never prints the secret.
#[derive(Clone)]
pub struct Credentials {
    username: String,
    secret: String,
    host: RemoteHost,
}

impl Credentials {
    /// GitHub App user access token (Keychain, refreshed by `github`) → basic auth
    /// `x-access-token:<token>`.
    pub fn github_token(token: impl Into<String>) -> Self {
        Self { username: "x-access-token".into(), secret: token.into(), host: RemoteHost::GitHub }
    }

    /// Overleaf Git access: user `git`, the personal token as the password.
    pub fn overleaf_token(token: impl Into<String>) -> Self {
        Self { username: "git".into(), secret: token.into(), host: RemoteHost::Overleaf }
    }

    pub(crate) fn host(&self) -> RemoteHost {
        self.host
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials").field("username", &self.username).field("secret", &"<redacted>").finish()
    }
}

/// Create or update `origin` (and make `main` track it).
pub fn set_remote(root: &Path, url: &str) -> AppResult<()> {
    if url.contains('@') && url.starts_with("http") {
        // Never persist credentials inside a remote URL.
        return Err(AppError::invalid("Remote URLs must not contain credentials"));
    }
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    if repo.find_remote(REMOTE).is_ok() {
        repo.remote_set_url(REMOTE, url).map_err(git_err("Could not update the remote"))?;
    } else {
        repo.remote(REMOTE, url).map_err(git_err("Could not add the remote"))?;
    }
    let mut cfg = repo.config().map_err(git_err("Could not open git config"))?;
    cfg.set_str(&format!("branch.{DEFAULT_BRANCH}.remote"), REMOTE).map_err(git_err("Could not write git config"))?;
    cfg.set_str(&format!("branch.{DEFAULT_BRANCH}.merge"), &format!("refs/heads/{DEFAULT_BRANCH}"))
        .map_err(git_err("Could not write git config"))?;
    Ok(())
}

/// "Only on this Mac": drop `origin` (and its tracking ref).
pub fn remove_remote(root: &Path) -> AppResult<()> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    if repo.find_remote(REMOTE).is_ok() {
        repo.remote_delete(REMOTE).map_err(git_err("Could not remove the remote"))?;
    }
    if let Ok(mut cfg) = repo.config() {
        let _ = cfg.remove(&format!("branch.{DEFAULT_BRANCH}.remote"));
        let _ = cfg.remove(&format!("branch.{DEFAULT_BRANCH}.merge"));
    }
    if let Ok(mut r) = repo.find_reference(TRACKING_REF) {
        let _ = r.delete();
    }
    Ok(())
}

pub fn remote_url(root: &Path) -> AppResult<Option<String>> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    Ok(repo.find_remote(REMOTE).ok().and_then(|r| r.url().ok().map(str::to_string)))
}

/// Credential callback: one try with the token, then give up (libgit2 would loop).
pub(crate) fn callbacks<'a>(credentials: Option<&'a Credentials>) -> RemoteCallbacks<'a> {
    let mut attempts = 0;
    let mut cbs = RemoteCallbacks::new();
    cbs.credentials(move |_url, _user, allowed| {
        attempts += 1;
        let host = credentials.map(Credentials::host).unwrap_or(RemoteHost::GitHub).label();
        match credentials {
            Some(c) if attempts == 1 && allowed.contains(CredentialType::USER_PASS_PLAINTEXT) => {
                Cred::userpass_plaintext(&c.username, &c.secret)
            }
            Some(_) if attempts > 1 => Err(git2::Error::from_str(&format!("{host} rejected the stored token"))),
            _ => Err(git2::Error::from_str(&format!("No {host} credentials available"))),
        }
    });
    cbs
}

/// Map a libgit2 network error to plain language: sign-in problem, offline, or other.
pub(crate) fn net_err(e: git2::Error, what: &str) -> AppError {
    net_err_for(e, what, RemoteHost::GitHub)
}

/// Host-aware variant for the Overleaf clone (`net_err` keeps GitHub's exact copy).
pub(crate) fn net_err_for(e: git2::Error, what: &str, host: RemoteHost) -> AppError {
    let msg = e.message().to_string();
    let label = host.label();
    let auth = e.code() == git2::ErrorCode::Auth
        || (e.class() == git2::ErrorClass::Http && msg.contains("401"))
        || msg.contains("credentials")
        || msg.contains("token");
    if auth {
        let text = match host {
            RemoteHost::GitHub => "GitHub didn't accept the sign-in. Please reconnect GitHub.".to_string(),
            RemoteHost::Overleaf => "Overleaf didn't accept the sign-in. Please check your token.".to_string(),
        };
        return AppError::auth(text).with_detail(msg);
    }
    let lower = msg.to_ascii_lowercase();
    let offline = matches!(e.class(), git2::ErrorClass::Net | git2::ErrorClass::Os | git2::ErrorClass::Ssl)
        || ["resolve", "connect", "timed out", "network", "unreachable"].iter().any(|w| lower.contains(w));
    if offline {
        AppError::network(OFFLINE).with_detail(msg)
    } else if lower.contains("not found") || lower.contains("404") || lower.contains("does not appear to be a git") {
        let text = match host {
            RemoteHost::GitHub => "The backup repository wasn't found on GitHub".to_string(),
            RemoteHost::Overleaf => "The Overleaf project wasn't found".to_string(),
        };
        AppError::not_found(text).with_detail(msg)
    } else {
        AppError::network(format!("Couldn't {what} {label}")).with_detail(msg)
    }
}

/// Reason shown while the backup waits for the network.
pub const OFFLINE: &str = "You're offline. Backup continues when you're back online.";

/// Fetch `main` (into [`TRACKING_REF`]) and `milestone/*` tags. Blocking.
pub fn fetch(root: &Path, credentials: Option<&Credentials>) -> AppResult<()> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    let mut remote = repo.find_remote(REMOTE).map_err(|_| AppError::invalid("This project has no backup remote"))?;
    let mut opts = FetchOptions::new();
    opts.remote_callbacks(callbacks(credentials));
    opts.download_tags(git2::AutotagOption::None);
    let specs = [
        format!("+refs/heads/{DEFAULT_BRANCH}:{TRACKING_REF}"),
        format!("+refs/tags/{TAG_PREFIX}*:{REMOTE_TAGS_PREFIX}{TAG_PREFIX}*"),
    ];
    remote.fetch(&specs, Some(&mut opts), None).map_err(|e| net_err(e, "download from"))?;
    adopt_in(&repo)?;
    Ok(())
}

/// Copy fetched remote milestone tags into `refs/tags/` when the number is free (or
/// already the same tag). A local tag for the same number is never moved: it is an
/// offline milestone that `push` renumbers. Without this, milestones made on another
/// Mac never appear in History and labels ignore them.
pub fn adopt_remote_milestones(root: &Path) -> AppResult<Vec<String>> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    adopt_in(&repo)
}

fn adopt_in(repo: &Repository) -> AppResult<Vec<String>> {
    let mut adopted = Vec::new();
    let Ok(names) = repo.references_glob(&format!("{REMOTE_TAGS_PREFIX}{TAG_PREFIX}*")) else { return Ok(adopted) };
    for reference in names.flatten() {
        let Some(name) =
            reference.name().ok().and_then(|n| n.strip_prefix(&format!("{REMOTE_TAGS_PREFIX}{TAG_PREFIX}")))
        else {
            continue;
        };
        if name.trim_start_matches('v').parse::<u32>().is_err() {
            continue;
        }
        let Some(target) = reference.target() else { continue };
        let local = format!("refs/tags/{TAG_PREFIX}{name}");
        match repo.find_reference(&local) {
            Ok(existing) if existing.target() == Some(target) => continue,
            Ok(_) => continue, // offline milestone with the same number: push renumbers it
            Err(_) => {}
        }
        repo.reference(&local, target, false, "adopt remote milestone")
            .map_err(git_err("Could not keep a milestone"))?;
        adopted.push(format!("{TAG_PREFIX}{name}"));
    }
    if !adopted.is_empty() {
        tracing::info!(tags = ?adopted, "adopted milestones from GitHub");
    }
    Ok(adopted)
}

/// Milestone number → commit id, as last seen on GitHub. Fetched tags live outside
/// `refs/tags/`, so an offline milestone with the same number is never overwritten.
pub fn remote_milestones(repo: &Repository) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    let Ok(names) = repo.references_glob(&format!("{REMOTE_TAGS_PREFIX}{TAG_PREFIX}*")) else {
        return out;
    };
    for reference in names.flatten() {
        let Some(name) =
            reference.name().ok().and_then(|n| n.strip_prefix(&format!("{REMOTE_TAGS_PREFIX}{TAG_PREFIX}")))
        else {
            continue;
        };
        let Some(number) = name.trim_start_matches('v').parse::<u32>().ok() else { continue };
        if let Ok(commit) = reference.peel_to_commit() {
            out.insert(number, commit.id().to_string());
        }
    }
    out
}

/// Renumber local, not-yet-pushed milestones whose number is taken on GitHub by another
/// commit (two Macs both made `v25` offline). Pushed tags never move. Returns the renames.
pub fn renumber_unpushed_milestones(root: &Path) -> AppResult<Vec<(String, String)>> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    renumber_in(&repo)
}

fn renumber_in(repo: &Repository) -> AppResult<Vec<(String, String)>> {
    let remote = remote_milestones(repo);
    let mut local: Vec<(u32, String, String)> = Vec::new();
    if let Ok(names) = repo.tag_names(Some(&format!("{TAG_PREFIX}*"))) {
        for name in names.iter().flatten() {
            let Some(number) = name.strip_prefix(TAG_PREFIX).and_then(|n| n.trim_start_matches('v').parse().ok())
            else {
                continue;
            };
            let Ok(reference) = repo.find_reference(&format!("refs/tags/{name}")) else { continue };
            let Ok(commit) = reference.peel_to_commit() else { continue };
            local.push((number, name.to_string(), commit.id().to_string()));
        }
    }
    let mut next = local.iter().map(|(n, _, _)| *n).chain(remote.keys().copied()).max().unwrap_or(0) + 1;
    let mut renames = Vec::new();
    for (number, tag, commit) in local {
        let Some(theirs) = remote.get(&number) else { continue };
        if *theirs == commit {
            continue; // already on GitHub
        }
        let new_tag = crate::milestone::milestone_tag(next);
        next += 1;
        rename_tag(repo, &tag, &new_tag)?;
        renames.push((tag, new_tag));
    }
    if !renames.is_empty() {
        tracing::info!(renames = ?renames, "renumbered unpushed milestones");
    }
    Ok(renames)
}

fn rename_tag(repo: &Repository, old: &str, new: &str) -> AppResult<()> {
    let reference = repo.find_reference(&format!("refs/tags/{old}")).map_err(git_err("Could not read milestone"))?;
    let tag = reference.peel(ObjectType::Tag).ok().and_then(|o| o.into_tag().ok());
    match tag {
        Some(tag) => {
            let target = tag.target().map_err(git_err("Could not read milestone"))?;
            let sig = tag.tagger().ok_or_else(|| AppError::internal("Milestone has no tagger"))?;
            let message = tag.message().ok().flatten().unwrap_or_default().to_string();
            repo.tag(new, &target, &sig, &message, false).map_err(git_err("Could not renumber milestone"))?;
        }
        None => {
            let commit = reference.peel_to_commit().map_err(git_err("Could not read milestone"))?;
            repo.tag_lightweight(new, commit.as_object(), false).map_err(git_err("Could not renumber milestone"))?;
        }
    }
    repo.find_reference(&format!("refs/tags/{old}"))
        .and_then(|mut r| r.delete())
        .map_err(git_err("Could not renumber milestone"))?;
    Ok(())
}

/// Push `main` and every `milestone/*` tag to `origin`. Blocking: call from a
/// background task. A non-fast-forward rejection is a `Conflict` ("fetch and merge first").
pub fn push(root: &Path, credentials: Option<&Credentials>) -> AppResult<()> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    let mut remote = repo.find_remote(REMOTE).map_err(|_| AppError::invalid("This project has no backup remote"))?;
    // Two Macs may have made the same number offline; see §3.2.
    renumber_in(&repo)?;

    let mut tags = Vec::new();
    if let Ok(names) = repo.tag_names(Some(&format!("{TAG_PREFIX}*"))) {
        tags.extend(names.iter().flatten().map(str::to_string));
    }
    // Tags already on GitHub for the same commit are up to date; re-pushing them
    // would try to move an existing tag. Renumbering above handled the others.
    let remote_tags = remote_milestones(&repo);
    tags.retain(|tag| {
        let Some(number) = tag.strip_prefix(TAG_PREFIX).and_then(|n| n.trim_start_matches('v').parse::<u32>().ok())
        else {
            return false;
        };
        let Ok(commit) = repo.find_reference(&format!("refs/tags/{tag}")).and_then(|r| r.peel_to_commit()) else {
            return false;
        };
        remote_tags.get(&number) != Some(&commit.id().to_string())
    });
    let mut refspecs = vec![format!("refs/heads/{DEFAULT_BRANCH}:refs/heads/{DEFAULT_BRANCH}")];
    refspecs.extend(tags.iter().map(|t| format!("refs/tags/{t}:refs/tags/{t}")));

    let mut rejected: Option<String> = None;
    {
        let mut cbs = callbacks(credentials);
        cbs.push_update_reference(|refname, status| {
            if let Some(msg) = status {
                rejected = Some(format!("{refname}: {msg}"));
            }
            Ok(())
        });
        let mut opts = PushOptions::new();
        opts.remote_callbacks(cbs);
        let refs: Vec<&str> = refspecs.iter().map(String::as_str).collect();
        remote.push(&refs, Some(&mut opts)).map_err(|e| {
            if e.code() == git2::ErrorCode::NotFastForward {
                AppError::conflict(NOT_FAST_FORWARD).with_detail(e.message().to_string())
            } else {
                net_err(e, "back up to")
            }
        })?;
    }
    if let Some(r) = rejected {
        return Err(AppError::conflict(NOT_FAST_FORWARD).with_detail(r));
    }
    // libgit2 updates remote-tracking refs on push; make sure ours is exact.
    if let Ok(head) = repo.refname_to_id(&format!("refs/heads/{DEFAULT_BRANCH}")) {
        let _ = repo.reference(TRACKING_REF, head, true, "push");
    }
    for tag in &tags {
        if let Ok(id) = repo.refname_to_id(&format!("refs/tags/{tag}")) {
            let _ = repo.reference(&format!("{REMOTE_TAGS_PREFIX}{tag}"), id, true, "push");
        }
    }
    tracing::info!(path = %root.display(), refs = refspecs.len(), "pushed");
    Ok(())
}

/// Message of the `Conflict` error when GitHub has commits this Mac doesn't have.
pub const NOT_FAST_FORWARD: &str = "GitHub has newer changes";

/// What is (not) on GitHub, from the last fetch/push.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoteCounts {
    /// Local commits not on GitHub.
    pub ahead: u32,
    /// GitHub commits not merged here.
    pub behind: u32,
    /// `milestone/*` tags on GitHub.
    pub milestones: u32,
    /// GitHub has `main` at all.
    pub has_remote_main: bool,
}

pub fn remote_counts(root: &Path) -> AppResult<RemoteCounts> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    let head = repo.head().ok().and_then(|h| h.target());
    let tracking = repo.refname_to_id(TRACKING_REF).ok();
    let mut out = RemoteCounts {
        has_remote_main: tracking.is_some(),
        milestones: remote_milestones(&repo).len() as u32,
        ..Default::default()
    };
    match (head, tracking) {
        (Some(h), Some(t)) => {
            let (a, b) = repo.graph_ahead_behind(h, t).map_err(git_err("Could not compare with GitHub"))?;
            out.ahead = a as u32;
            out.behind = b as u32;
        }
        (Some(h), None) => {
            let mut walk = repo.revwalk().map_err(git_err("Could not read history"))?;
            walk.push(h).map_err(git_err("Could not read history"))?;
            out.ahead = walk.count() as u32;
        }
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use git2::Signature;

    use super::*;
    use crate::init;
    use crate::testutil::{author, bare_repo, project};

    fn commit_for_test(root: &Path, title: &str) {
        let req = crate::CommitRequest {
            title: title.into(),
            trailers: crate::Trailers { kind: Some(crate::Kind::Autosave), ..Default::default() },
            author: author(),
            ..Default::default()
        };
        crate::commit(root, &req).unwrap().expect("something to commit");
    }

    #[test]
    fn push_main_and_milestone_tags_to_local_bare_repo_without_token_leak() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        let bare = tmp.path().join("remote.git");
        project(&dir);
        bare_repo(&bare);
        init(&dir, &author()).unwrap();
        // A milestone tag (annotated) and an unrelated tag that stays local.
        {
            let repo = Repository::open(&dir).unwrap();
            let head = repo.head().unwrap().peel(git2::ObjectType::Commit).unwrap();
            let sig = Signature::now("Lena Hoffmann", "lena@example.org").unwrap();
            repo.tag("milestone/v2", &head, &sig, "Sent to supervisor", false).unwrap();
            repo.tag("scratch", &head, &sig, "local only", false).unwrap();
        }
        let url = format!("file://{}", bare.display());
        set_remote(&dir, &url).unwrap();
        assert_eq!(remote_url(&dir).unwrap().as_deref(), Some(url.as_str()));
        let before = remote_counts(&dir).unwrap();
        assert_eq!((before.ahead, before.has_remote_main), (1, false));

        const TOKEN: &str = "gho_SUPERSECRETTOKEN1234567890";
        let creds = Credentials::github_token(TOKEN);
        assert!(!format!("{creds:?}").contains(TOKEN), "Debug must redact the token");
        push(&dir, Some(&creds)).unwrap();

        let remote = Repository::open_bare(&bare).unwrap();
        let local = Repository::open(&dir).unwrap();
        assert_eq!(remote.refname_to_id("refs/heads/main").unwrap(), local.refname_to_id("refs/heads/main").unwrap());
        assert!(remote.refname_to_id("refs/tags/milestone/v2").is_ok());
        assert!(remote.refname_to_id("refs/tags/scratch").is_err(), "only milestone tags are pushed");
        let after = remote_counts(&dir).unwrap();
        assert_eq!((after.ahead, after.behind, after.milestones), (0, 0, 2));

        // The token is nowhere on disk: not in either repo's files.
        for root in [&dir, &bare] {
            for entry in walk(root) {
                let bytes = std::fs::read(&entry).unwrap_or_default();
                assert!(
                    !bytes.windows(TOKEN.len()).any(|w| w == TOKEN.as_bytes()),
                    "token leaked into {}",
                    entry.display()
                );
            }
        }
        // Tracking config was written.
        let cfg = local.config().unwrap();
        assert_eq!(cfg.get_string("branch.main.remote").unwrap(), "origin");

        // Fetch works and removing the remote makes the project local-only.
        fetch(&dir, Some(&creds)).unwrap();
        remove_remote(&dir).unwrap();
        assert_eq!(remote_url(&dir).unwrap(), None);
    }

    #[test]
    fn rejects_credentials_in_remote_url() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir);
        init(&dir, &author()).unwrap();
        assert!(set_remote(&dir, "https://x-access-token:abc@github.com/a/b.git").is_err());
        assert!(push(&dir, None).is_err(), "no remote configured");
    }

    #[test]
    fn missing_remote_repository_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir);
        init(&dir, &author()).unwrap();
        set_remote(&dir, &format!("file://{}", tmp.path().join("nope.git").display())).unwrap();
        assert!(fetch(&dir, None).is_err());
    }

    #[test]
    fn offline_milestone_with_a_taken_number_is_renumbered_before_push() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("mac-a");
        let b = tmp.path().join("mac-b");
        let bare = tmp.path().join("remote.git");
        project(&a);
        init(&a, &author()).unwrap();
        bare_repo(&bare);
        let url = format!("file://{}", bare.display());
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();
        crate::clone::clone(&url, &b, None, |_| {}).unwrap();

        // Mac A reaches v2 and pushes it.
        std::fs::write(a.join("chapters/01-introduction.typ"), "= Intro from A\n").unwrap();
        commit_for_test(&a, "a");
        crate::create_milestone(
            &a,
            "HEAD",
            2,
            &crate::MilestoneInfo { title: "A v2".into(), ..Default::default() },
            &author(),
        )
        .unwrap();
        push(&a, None).unwrap();

        // Mac B is offline and makes its own v2 on another commit.
        std::fs::write(b.join("main.typ"), "= Hello from B\n").unwrap();
        commit_for_test(&b, "b");
        crate::create_milestone(
            &b,
            "HEAD",
            2,
            &crate::MilestoneInfo { title: "B v2".into(), ..Default::default() },
            &author(),
        )
        .unwrap();
        fetch(&b, None).unwrap();

        let renames = renumber_unpushed_milestones(&b).unwrap();
        assert_eq!(renames, vec![("milestone/v2".to_string(), "milestone/v3".to_string())]);
        let repo = Repository::open(&b).unwrap();
        assert!(repo.find_reference("refs/tags/milestone/v2").is_err(), "local v2 was moved");
        assert!(repo.find_reference("refs/tags/milestone/v3").is_ok());
        // GitHub's v2 is still there and is not touched.
        let remote = Repository::open_bare(&bare).unwrap();
        assert!(remote.find_reference("refs/tags/milestone/v2").is_ok());

        crate::sync::integrate(&b, &author()).unwrap();
        push(&b, None).unwrap();
        let remote = Repository::open_bare(&bare).unwrap();
        assert!(remote.find_reference("refs/tags/milestone/v2").is_ok());
        assert!(remote.find_reference("refs/tags/milestone/v3").is_ok());
    }

    #[test]
    fn fetch_adopts_milestones_made_on_another_mac() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("mac-a");
        let b = tmp.path().join("mac-b");
        let bare = tmp.path().join("remote.git");
        project(&a);
        init(&a, &author()).unwrap();
        bare_repo(&bare);
        let url = format!("file://{}", bare.display());
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();
        crate::clone::clone(&url, &b, None, |_| {}).unwrap();

        // Mac A makes v2 and backs it up; Mac B has not seen it yet.
        std::fs::write(a.join("chapters/01-introduction.typ"), "= Intro from A\n").unwrap();
        commit_for_test(&a, "a");
        crate::create_milestone(
            &a,
            "HEAD",
            2,
            &crate::MilestoneInfo { title: "A v2".into(), ..Default::default() },
            &author(),
        )
        .unwrap();
        push(&a, None).unwrap();

        fetch(&b, None).unwrap();
        let repo = Repository::open(&b).unwrap();
        let tag = repo.find_reference("refs/tags/milestone/v2").expect("adopted into refs/tags");
        let remote = Repository::open(&a).unwrap();
        assert_eq!(tag.target(), remote.find_reference("refs/tags/milestone/v2").unwrap().target());
        assert!(repo.find_reference("refs/remotes/origin/tags/milestone/v2").is_ok());

        // A second fetch is a no-op, not an error.
        fetch(&b, None).unwrap();
        assert!(repo.find_reference("refs/tags/milestone/v2").is_ok());
    }

    #[test]
    fn overleaf_credentials_use_git_and_never_print_the_token() {
        let creds = Credentials::overleaf_token("ov_secret_token");
        assert_eq!(creds.username, "git");
        assert_eq!(creds.secret, "ov_secret_token");
        assert_eq!(creds.host(), RemoteHost::Overleaf);
        assert!(!format!("{creds:?}").contains("ov_secret_token"));
        // GitHub stays as it was.
        let github = Credentials::github_token("gho_secret");
        assert_eq!(github.username, "x-access-token");
        assert_eq!(github.host(), RemoteHost::GitHub);
        assert!(!format!("{github:?}").contains("gho_secret"));
    }

    fn walk(root: &Path) -> Vec<std::path::PathBuf> {
        let mut out = vec![];
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { stack.push(p) } else { out.push(p) }
            }
        }
        out
    }
}
