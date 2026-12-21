//! Autosave and library batching policies (Issue 4 §4). Pure state machines over a
//! caller-supplied clock (`Instant`), so tests drive them with a fake clock.
//!
//! Each area has its own pending state: Writing, Notes and Papers are committed
//! independently, so a notes edit never waits for a paper annotation.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use vcs::Area;

/// Commit an area after 5 min of editing since its first uncommitted change…
pub const ACTIVE_MAX: Duration = Duration::from_secs(5 * 60);
/// …or after 10 s without changes in that area (owner decision, 4c finding 6).
pub const IDLE: Duration = Duration::from_secs(10);
/// Library/import activity becomes one commit after 2 min idle.
pub const LIBRARY_IDLE: Duration = Duration::from_secs(2 * 60);
/// Reading-progress-only paper changes are saved at most this often.
pub const PROGRESS: Duration = Duration::from_secs(30 * 60);
/// Retry delays after the 1st, 2nd, 3rd+ failed autosave (a failure never spins).
pub const RETRY: [Duration; 3] = [Duration::from_secs(30), Duration::from_secs(120), Duration::from_secs(600)];

/// Delay before the next scheduled autosave after `failures` failures in a row.
pub fn retry(failures: u32) -> Duration {
    RETRY[(failures.max(1) as usize - 1).min(RETRY.len() - 1)]
}

#[derive(Debug, Clone, Copy, Default)]
struct Pending {
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Pending {
    fn note(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = Some(now);
    }

    fn due(&self, now: Instant) -> bool {
        self.due_at().is_some_and(|at| now >= at)
    }

    /// When this area becomes due (5 min after the first change or 10 s idle).
    fn due_at(&self) -> Option<Instant> {
        match (self.first, self.last) {
            (Some(first), Some(last)) => Some((first + ACTIVE_MAX).min(last + IDLE)),
            _ => None,
        }
    }
}

/// Per-area changes waiting for an autosave.
#[derive(Debug, Clone, Default)]
pub struct AutosavePolicy {
    areas: [Pending; 3],
    last_progress: Option<Instant>,
    /// A failed autosave holds every area back until this instant.
    hold: Option<Instant>,
    failures: u32,
}

impl AutosavePolicy {
    /// An edit / file change happened in `area`.
    pub fn note_change(&mut self, area: Area, now: Instant) {
        self.areas[area.index()].note(now);
    }

    /// A change that is not tied to one area (a legacy caller): Writing.
    pub fn note_path_change(&mut self, path: &str, now: Instant) {
        if let Some(area) = Area::of(path) {
            self.note_change(area, now);
        }
    }

    pub fn pending(&self, area: Area) -> bool {
        self.areas[area.index()].first.is_some()
    }

    pub fn pending_any(&self) -> bool {
        Area::ALL.into_iter().any(|a| self.pending(a))
    }

    /// Areas due now (5 min since the first change, or 10 s idle), in commit order.
    /// A failed autosave holds every area back until its retry time.
    pub fn due(&self, now: Instant) -> Vec<Area> {
        if self.hold.is_some_and(|h| now < h) {
            return Vec::new();
        }
        Area::ALL.into_iter().filter(|a| self.areas[a.index()].due(now)).collect()
    }

    /// An autosave attempt failed: the work is still pending, so retry after a
    /// backoff instead of spinning on a deadline that has already passed.
    pub fn failed(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        self.hold = Some(now + retry(self.failures));
    }

    /// An autosave attempt succeeded: forget the backoff.
    pub fn succeeded(&mut self) {
        self.failures = 0;
        self.hold = None;
    }

    /// When `area` becomes due (scheduler wake-up).
    pub fn due_at(&self, area: Area) -> Option<Instant> {
        self.areas[area.index()].due_at()
    }

    /// An autosave of `area` took everything pending there.
    pub fn committed(&mut self, area: Area) {
        self.areas[area.index()] = Pending::default();
    }

    pub fn committed_all(&mut self) {
        for a in Area::ALL {
            self.committed(a);
        }
    }

    /// Reading-progress-only changes may be committed now (at most every 30 min).
    pub fn progress_allowed(&self, now: Instant) -> bool {
        self.last_progress.is_none_or(|t| now.saturating_duration_since(t) >= PROGRESS)
    }

    pub fn progress_committed(&mut self, now: Instant) {
        self.last_progress = Some(now);
    }
}

/// What the user did in the reader / library since the last library commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    /// Highlight created/edited/deleted on a paper.
    Highlight { citekey: String },
    /// Paper note (headline/summary/questions) edited.
    PaperNote { citekey: String },
    /// Paper metadata / collections / reading state changed.
    Paper { citekey: String },
    /// Bulk import started (`source`: "zotero" | "bibtex" | "folder" | …).
    Import { count: u32, source: String, collections: Vec<String> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportInfo {
    pub count: u32,
    pub source: String,
    pub collections: Vec<String>,
}

/// Batched library activity → one "Annotated …" or "Imported …" commit.
#[derive(Debug, Clone, Default)]
pub struct LibraryBatch {
    last: Option<Instant>,
    pub papers: BTreeSet<String>,
    pub highlights: u32,
    pub notes: u32,
    pub import: Option<ImportInfo>,
}

impl LibraryBatch {
    pub fn note(&mut self, now: Instant, a: Activity) {
        self.last = Some(now);
        match a {
            Activity::Highlight { citekey } => {
                self.highlights += 1;
                self.papers.insert(citekey);
            }
            Activity::PaperNote { citekey } => {
                self.notes += 1;
                self.papers.insert(citekey);
            }
            Activity::Paper { citekey } => {
                self.papers.insert(citekey);
            }
            Activity::Import { count, source, collections } => {
                let i = self.import.get_or_insert_with(Default::default);
                i.count += count;
                i.source = source;
                for c in collections {
                    if !i.collections.contains(&c) {
                        i.collections.push(c);
                    }
                }
            }
        }
    }

    /// A file under `library/` changed (watcher): keeps the batch open.
    pub fn touch(&mut self, now: Instant) {
        self.last = Some(now);
    }

    pub fn pending(&self) -> bool {
        self.last.is_some()
    }

    pub fn due(&self, now: Instant) -> bool {
        self.due_at().is_some_and(|at| now >= at)
    }

    /// When the batch closes (2 min after the last library activity).
    pub fn due_at(&self) -> Option<Instant> {
        self.last.map(|l| l + LIBRARY_IDLE)
    }

    /// Take the batch (after committing it).
    pub fn take(&mut self) -> LibraryBatch {
        std::mem::take(self)
    }
}

/// Areas the scheduler commits now. A pending library batch (a long import) holds
/// its Papers commit back until [`LIBRARY_IDLE`], so one import stays one commit.
pub fn due_areas(policy: &AutosavePolicy, library: &LibraryBatch, now: Instant) -> Vec<Area> {
    let mut areas = policy.due(now);
    if library.pending() && !library.due(now) {
        areas.retain(|a| *a != Area::Papers);
    }
    areas
}

/// Earliest instant the scheduler has work (no pending change = no timer).
pub fn next_due(policy: &AutosavePolicy, library: &LibraryBatch) -> Option<Instant> {
    let mut next: Option<Instant> = None;
    for area in Area::ALL {
        let Some(at) = policy.due_at(area) else { continue };
        // A pending library batch holds the Papers commit back until it closes.
        let at = match (area, library.due_at()) {
            (Area::Papers, Some(lib_at)) if library.pending() => at.max(lib_at),
            _ => at,
        };
        next = Some(next.map_or(at, |n| n.min(at)));
    }
    match (next, policy.hold) {
        // A failed autosave: wake at the retry, not at the past deadline.
        (Some(at), Some(hold)) => Some(at.max(hold)),
        (None, _) => None,
        (at, None) => at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_area_commits_after_its_own_idle_seconds() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        p.note_change(Area::Writing, t0);
        p.note_change(Area::Notes, t0 + Duration::from_secs(20));
        assert!(p.due(t0 + Duration::from_secs(9)).is_empty());
        assert_eq!(p.due(t0 + Duration::from_secs(10)), vec![Area::Writing]);
        p.committed(Area::Writing);
        assert!(!p.pending(Area::Writing));
        // Notes is still waiting; its own 10 s start at 20 s.
        assert_eq!(p.due(t0 + Duration::from_secs(29)), Vec::<Area>::new());
        assert_eq!(p.due(t0 + Duration::from_secs(30)), vec![Area::Notes]);
        p.committed(Area::Notes);
        assert!(!p.pending_any());
    }

    #[test]
    fn area_commits_after_five_minutes_of_continuous_typing() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        let mut due_at = None;
        for i in 0..36u64 {
            let now = t0 + Duration::from_secs(i * 10);
            p.note_change(Area::Papers, now);
            if due_at.is_none() && p.due(now).contains(&Area::Papers) {
                due_at = Some(i * 10);
                p.committed(Area::Papers);
            }
        }
        assert_eq!(due_at, Some(300), "first autosave exactly at 5 min");
        assert!(!p.due(t0 + Duration::from_secs(350)).contains(&Area::Papers));
        assert!(p.due(t0 + Duration::from_secs(410)).contains(&Area::Papers));
    }

    #[test]
    fn writing_and_notes_do_not_wait_for_each_other() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        p.note_change(Area::Writing, t0);
        p.note_change(Area::Notes, t0 + Duration::from_secs(30));
        p.committed(Area::Writing);
        assert!(p.pending(Area::Notes));
        p.note_path_change("library/papers/a.toml", t0 + Duration::from_secs(31));
        assert!(p.pending(Area::Papers));
        p.note_path_change("exports/x.pdf", t0 + Duration::from_secs(32));
        assert!(!p.pending(Area::Writing), "never-committed paths are ignored");
    }

    #[test]
    fn a_failed_autosave_backs_off_instead_of_spinning() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        p.note_change(Area::Writing, t0);
        let due = t0 + Duration::from_secs(10);
        assert_eq!(p.due(due), vec![Area::Writing]);
        p.failed(due);
        assert!(p.due(due).is_empty(), "no retry before the backoff");
        assert_eq!(next_due(&p, &LibraryBatch::default()), Some(due + retry(1)));
        assert_eq!(retry(1), Duration::from_secs(30));
        assert!(p.due(due + Duration::from_secs(29)).is_empty());
        assert_eq!(p.due(due + Duration::from_secs(30)), vec![Area::Writing], "retried after the backoff");
        // A second failure backs off further; success clears the hold.
        p.failed(due + Duration::from_secs(30));
        assert_eq!(retry(2), Duration::from_secs(120));
        assert_eq!(next_due(&p, &LibraryBatch::default()), Some(due + Duration::from_secs(150)));
        p.succeeded();
        assert_eq!(p.due(due + Duration::from_secs(31)), vec![Area::Writing], "still pending after a failure");
    }

    #[test]
    fn reading_progress_is_throttled_to_thirty_minutes() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        assert!(p.progress_allowed(t0));
        p.progress_committed(t0);
        assert!(!p.progress_allowed(t0 + Duration::from_secs(29 * 60)));
        assert!(p.progress_allowed(t0 + Duration::from_secs(30 * 60)));
    }

    #[test]
    fn an_import_batch_holds_papers_until_the_library_is_idle() {
        let t0 = Instant::now();
        let mut p = AutosavePolicy::default();
        let mut b = LibraryBatch::default();
        p.note_change(Area::Papers, t0);
        b.note(t0, Activity::Import { count: 40, source: "zotero".into(), collections: vec![] });
        // The area idle window passed, but the import is still open: no Papers commit.
        assert!(policy_due(&p, t0).contains(&Area::Papers));
        assert!(due_areas(&p, &b, t0 + Duration::from_secs(60)).is_empty());
        // Two minutes after the last import activity the batch closes as one commit.
        assert_eq!(due_areas(&p, &b, t0 + Duration::from_secs(120)), vec![Area::Papers]);
    }

    fn policy_due(p: &AutosavePolicy, t0: Instant) -> Vec<Area> {
        p.due(t0 + Duration::from_secs(60))
    }

    #[test]
    fn no_timer_is_armed_without_pending_changes() {
        let t0 = Instant::now();
        let (p, b) = (AutosavePolicy::default(), LibraryBatch::default());
        assert_eq!(next_due(&p, &b), None, "idle: the scheduler sleeps without a timer");
        let mut p = AutosavePolicy::default();
        p.note_change(Area::Writing, t0);
        assert_eq!(next_due(&p, &LibraryBatch::default()), Some(t0 + IDLE));
        // A pending import holds the Papers wake-up until the batch closes.
        let mut p = AutosavePolicy::default();
        let mut b = LibraryBatch::default();
        p.note_change(Area::Papers, t0);
        b.note(t0, Activity::Import { count: 2, source: "zotero".into(), collections: vec![] });
        assert_eq!(next_due(&p, &b), Some(t0 + LIBRARY_IDLE));
    }

    #[test]
    fn library_batches_two_minutes_idle() {
        let t0 = Instant::now();
        let mut b = LibraryBatch::default();
        b.note(t0, Activity::Highlight { citekey: "abernathy2020selecting".into() });
        b.note(t0 + Duration::from_secs(90), Activity::Highlight { citekey: "abernathy2020selecting".into() });
        b.note(t0 + Duration::from_secs(100), Activity::PaperNote { citekey: "abernathy2020selecting".into() });
        assert!(!b.due(t0 + Duration::from_secs(200)));
        b.touch(t0 + Duration::from_secs(150));
        assert!(!b.due(t0 + Duration::from_secs(269)));
        assert!(b.due(t0 + Duration::from_secs(270)));
        let taken = b.take();
        assert_eq!((taken.highlights, taken.notes, taken.papers.len()), (2, 1, 1));
        assert!(!b.pending());
        b.note(t0, Activity::Import { count: 12, source: "zotero".into(), collections: vec!["Retrieval".into()] });
        assert_eq!(b.import.as_ref().map(|i| i.count), Some(12));
    }
}
