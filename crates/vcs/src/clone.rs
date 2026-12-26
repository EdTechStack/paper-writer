//! Clone a project from GitHub (Issue 4 §4.2 "Open from GitHub").
//! Owner: slice `sync`.

use std::path::Path;

use git2::{FetchOptions, build::RepoBuilder};
use tw_core::{AppError, AppResult};

use crate::remote::{Credentials, RemoteHost, callbacks, net_err_for, set_remote};
use crate::{DEFAULT_BRANCH, REMOTE};

/// Download progress (`received`/`total` objects, bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloneProgress {
    Downloading { received: u32, total: u32, bytes: u64 },
    CheckingOut,
}

/// Clone `url` into `dest` (must not exist or be empty) on `main`, with `origin`
/// tracking set up like a project created here. Blocking.
pub fn clone(
    url: &str,
    dest: &Path,
    credentials: Option<&Credentials>,
    mut progress: impl FnMut(CloneProgress),
) -> AppResult<()> {
    if dest.exists() && std::fs::read_dir(dest).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(AppError::conflict(format!("{} already exists", dest.display())));
    }
    if url.contains('@') && url.starts_with("http") {
        return Err(AppError::invalid("Remote URLs must not contain credentials"));
    }
    let result = {
        let mut cbs = callbacks(credentials);
        let mut last = 0u32;
        cbs.transfer_progress(|p| {
            let received = p.received_objects() as u32;
            // At most ~100 events per clone.
            if received == p.total_objects() as u32 || received >= last + (p.total_objects() as u32 / 100).max(1) {
                last = received;
                progress(CloneProgress::Downloading {
                    received,
                    total: p.total_objects() as u32,
                    bytes: p.received_bytes() as u64,
                });
            }
            true
        });
        let mut fo = FetchOptions::new();
        fo.remote_callbacks(cbs);
        let mut builder = RepoBuilder::new();
        builder.fetch_options(fo);
        // Runs before the first checkout, so the files already land with these settings.
        builder.remote_create(|repo, name, url| {
            crate::repo::configure(repo)?;
            repo.remote(name, url)
        });
        builder.clone(url, dest)
    };
    let repo = match result {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(dest);
            let host = credentials.map(Credentials::host).unwrap_or(RemoteHost::GitHub);
            return Err(net_err_for(e, "download from", host));
        }
    };
    progress(CloneProgress::CheckingOut);
    // GitHub's default branch may have another name; Paper Writer works on `main`.
    if let Ok(head) = repo.head()
        && head.shorthand().ok() != Some(DEFAULT_BRANCH)
        && let Some(target) = head.target()
    {
        let commit = repo.find_commit(target).map_err(|e| AppError::internal(e.message().to_string()))?;
        repo.branch(DEFAULT_BRANCH, &commit, true).map_err(|e| AppError::internal(e.message().to_string()))?;
        repo.set_head(&format!("refs/heads/{DEFAULT_BRANCH}"))
            .map_err(|e| AppError::internal(e.message().to_string()))?;
    }
    drop(repo);
    set_remote(dest, url)?;
    // The tracking ref is what the backup status compares against.
    let repo = git2::Repository::open(dest).map_err(|e| AppError::internal(e.message().to_string()))?;
    if let Ok(id) = repo.refname_to_id(&format!("refs/remotes/{REMOTE}/{DEFAULT_BRANCH}")) {
        let _ = repo.reference(crate::remote::TRACKING_REF, id, true, "clone");
    } else if let Ok(id) = repo.refname_to_id(&format!("refs/heads/{DEFAULT_BRANCH}")) {
        let _ = repo.reference(crate::remote::TRACKING_REF, id, true, "clone");
    }
    // A clone carries GitHub's tags in `refs/tags/`; mirror them into the remote
    // namespace so "what is on GitHub" stays separate from local, unpushed tags.
    if let Ok(names) = repo.tag_names(Some(&format!("{}*", crate::milestone::TAG_PREFIX))) {
        for name in names.iter().flatten() {
            if let Ok(id) = repo.refname_to_id(&format!("refs/tags/{name}")) {
                let _ = repo.reference(&format!("{}{name}", crate::remote::REMOTE_TAGS_PREFIX), id, true, "clone");
            }
        }
    }
    tracing::info!(path = %dest.display(), "cloned");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::{push, remote_counts};
    use crate::testutil::{author, bare_repo, project};

    #[test]
    fn clone_from_local_bare_remote() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        let bare = tmp.path().join("remote.git");
        project(&a);
        crate::init(&a, &author()).unwrap();
        bare_repo(&bare);
        let url = tw_core::fsutil::file_url(&bare);
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();

        let b = tmp.path().join("Thesis/masters-thesis");
        let mut events = vec![];
        clone(&url, &b, None, |p| events.push(p)).unwrap();
        assert!(b.join("thesis.toml").is_file());
        assert!(b.join("chapters/01-introduction.typ").is_file());
        assert!(!b.join("exports").exists(), "ignored folders are not in the repository");
        assert_eq!(events.last(), Some(&CloneProgress::CheckingOut));
        assert_eq!(crate::remote_url(&b).unwrap().as_deref(), Some(url.as_str()));
        let c = remote_counts(&b).unwrap();
        assert_eq!((c.ahead, c.behind, c.milestones), (0, 0, 1));
        // A second clone into the same folder is refused.
        assert_eq!(clone(&url, &b, None, |_| {}).unwrap_err().kind, tw_core::ErrorKind::Conflict);
        // Bad URL leaves nothing behind.
        let c2 = tmp.path().join("Thesis/nope");
        assert!(clone(&tw_core::fsutil::file_url(&tmp.path().join("missing.git")), &c2, None, |_| {}).is_err());
        assert!(!c2.exists());
    }

    /// A project that moves between a Mac and a Windows PC: every byte arrives, paths over
    /// 260 characters too, and only what was edited counts as changed.
    #[test]
    fn a_clone_on_another_computer_has_the_same_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("a");
        project(&a);
        let long = format!("{0}/{0}/{0}/notes.md", "a-folder-with-a-really-long-name-".repeat(3));
        let files = [
            ("chapters/02-method.typ", "= Method\n\nÜber Größe\n"),
            // An adopted project from Windows, without a `.gitattributes`.
            ("chapters/03-crlf.tex", "\\section{Old}\r\nText\r\n"),
            (long.as_str(), "deep\n"),
        ];
        for (path, text) in files {
            let file = a.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        crate::init(&a, &author()).unwrap();
        let bare = tmp.path().join("remote.git");
        bare_repo(&bare);
        let url = tw_core::fsutil::file_url(&bare);
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();

        let b = tmp.path().join("b");
        clone(&url, &b, None, |_| {}).unwrap();
        for (path, text) in files {
            assert_eq!(std::fs::read_to_string(b.join(path)).unwrap(), text, "{path}");
        }
        let changed = || crate::commit::changed_paths(&b, &crate::Scope::All).unwrap();
        assert_eq!(changed(), Vec::<String>::new());
        std::fs::write(b.join("chapters/03-crlf.tex"), "\\section{New}\r\nText\r\n").unwrap();
        assert_eq!(changed(), ["chapters/03-crlf.tex"]);
    }
}
