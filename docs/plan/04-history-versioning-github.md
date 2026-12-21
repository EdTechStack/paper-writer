# Issue 4 (revised): Saving, History & GitHub Backup

> Read `00-overview.md` first. Requires Issues 1, 2, 2b, 3 and 3b merged.
> **Revised 2026-11-22 after the owner rethought versioning.** This file replaces the first Issue 4 plan. PR #9
> (`pangyo/issue-4-implement`) and the Issue 4b branches (`issue-4b/*`) built the first plan; most of their
> machinery is reused (§15), but the model changes. Where this file and PR #9 / `04b-owner-review-fixes.md` disagree,
> this file wins. Update the overview in the same PR (§5.2, glossary).
>
> **Goal.** The user never thinks about saving. Everything is saved and kept in history on its own. ⌘S is only for
> the bigger moments (**milestones**). Writing, notes and papers each have their **own history**, so the user can take
> their writing back to an earlier state without touching their notes or highlights, and the other way round. Every
> project is backed up to **its own private GitHub repository**: the writing, the paper list, highlights, margin
> notes, paper notes and notes. **PDFs are not uploaded** (they stay on the Mac).

**Two phases, in this order** (as in 2b): (1) update the designs in Paper (§14) and **stop for owner approval**;
(2) implement with the approved artboards as the spec.

---

## 0. How it feels to the user

- You type. It is saved. There is no "unsaved" state, no dot in the window, no ⌘S needed. (Files are already on disk
  500 ms after typing since Issue 2; this issue adds history on top.)
- While you work, the app quietly keeps **autosaves**: one point in history about ten seconds after you pause. You
  can go back to any of them.
- When something matters ("Chapter 2 done", "Sent to supervisor"), you press **⌘S** and give it a name. That's a
  **milestone**: `v1`, `v2`, … Autosaves after a milestone are labelled `v24.1`, `v24.2`, … (4b numbering, kept).
- History has three tabs: **Writing**, **Notes**, **Papers**. Each one shows only its own changes. Milestones appear
  in all three as landmarks ("how my notes looked when I sent the draft to my supervisor").
- "Restore" in the Writing tab brings back your writing only. Your notes and papers stay exactly as they are. Same
  for Notes (one note or all notes) and Papers (one paper's highlights and notes, or the whole paper list).
- If GitHub is connected, everything is backed up a couple of minutes after it changes. On another Mac, you open the
  project from GitHub and get your writing, notes and highlights back. PDFs download again from their source (arXiv,
  DOI) or you point to the file once.

---

## 1. Decisions (and why)

### 1.1 One GitHub repository per project
Each project folder is one git repository with one GitHub repository (as in Issues 1 and 4). We keep it this way.

A single repository for all projects (`projects/<slug>/…` folders) was considered. It would not cause git conflicts
(each project writes only its own folder), and it would save the one-time GitHub step for each new project. It loses
on everything else:
- **Sharing is per repository on GitHub.** Inviting your supervisor to one thesis would show them every project.
- **Independence.** A project's history, size, archive, deletion, "make public" and "open on another Mac" all stay
  separate. One repository means cloning every project to read one, and every push waits for every other project.
- **The plain git view stays simple.** A project repository on github.com looks like a normal Typst project.

Cost: a new project needs the GitHub access step once (the existing 11F′ flow: create the repository, give the
app access to it; the app waits and continues automatically). People make only a few projects per degree, so
this is fine. The step never blocks creating a project (§9.4).

### 1.2 Three areas with their own history, in one repository
Every file in a project belongs to exactly one **area**:

| Area | Files | On GitHub |
|---|---|---|
| **Writing** | `thesis.toml`, `main.typ`, `template.typ`, `chapters/**`, `figures/**`, every other project file not listed below | yes |
| **Notes** | `notes/**`: notes, paper notes (`notes/papers/<citekey>.md`) | yes |
| **Papers** | `library/papers/*.toml` (paper list, metadata, reading state, highlights, margin notes), `library/collections.toml`, `refs.bib` (generated from the library) | yes |
| *(never committed)* | `library/pdf/**`, `exports/`, `.thesis/`, `.DS_Store`, files over 50 MB | no |

The area map lives in one place (`crates/vcs/src/area.rs`, `Area::of(path)`); everything else asks it.

**Rule: a commit only ever touches one area.** Autosaves are made per area, so the single git history is three
interleaved timelines. Each History tab is `git log -- <area paths>`. Restore writes only the paths of one area
(§7). This gives the separation the owner asked for with plain git: one branch (`main`), one push, readable on
github.com, where commit subjects start with the area ("Writing: Revised §3.1", "Papers: Annotated Abernathy et al.
2020", "Notes: New note: Tessera critique").

Rejected: two or three repositories per project (two or three GitHub setup steps and pushes per project, and
milestones could not capture the whole project at once); separate branches per area (a branch per area needs its own
checkout; github.com shows one branch by default; merging between them is meaningless). Moving files into
`writing/` and `research/` folders was also rejected: the path map already gives the separation, and moving would
break every path from Issues 2–3 for no user-visible gain.

Two files needed a fix so the rule holds:
- **`thesis.toml [[collections]]` moves to `library/collections.toml`** (same `CollectionDef` schema). Collections are
  Papers data; in `thesis.toml` every new collection would land in the Writing history.
- **`thesis.toml` is restored key by key.** Restoring Writing brings back `[outline]`, `[engine]`, `[template]`,
  `title`, `short_title`, `language`, `page_limit`, `due`, `field`, `[[export.presets]]`. It keeps the current `id`,
  `kind`, `status`, `created` and `[vcs]` (project identity and backup settings are never rolled back). Done with
  `toml_edit` in `tw_core::project` (`Manifest::restore_writing_from(old)`), which owns the format.

### 1.3 PDFs stay on the Mac
PDFs are large binary files: GitHub warns at 50 MB per file, repositories get slow from 1 GB, and git keeps every
version forever. So `library/pdf/` is **gitignored**. The paper's `.toml` (which *is* backed up) already records the
PDF's `sha`, page count, DOI, arXiv id and URL. That is enough to get the same file back on another Mac (§8).

Everything the user *made* is backed up: the paper list and metadata, collections, reading state, highlights (with
text, colour, page, position and text anchor), margin notes, paper notes, notes, the writing, figures and the
bibliography.

### 1.4 Autosave is the normal case; ⌘S makes a milestone
- Two kinds of history points only: **autosave** (automatic, per area, unnamed, labelled `vN.k`) and **milestone**
  (⌘S, named, `vN`, project-wide). The first plan's middle tier, the numbered "version", is gone. One more kind of
  point would mean one more decision for the user.
- A milestone is an annotated git tag `milestone/vN` on the commit that is current after all pending changes have
  been autosaved. Because every commit holds the whole project, a milestone captures writing, notes and papers at
  that moment. Restoring from it is still per area.
- ⌘S is "Save Milestone…" everywhere in the project (menu `version.save` keeps its id).

### 1.5 Backup is quiet and nearly continuous
One switch, "Back up to GitHub" (on by default when connected). Changes are pushed about 2 minutes after the last
commit, right after every milestone, and on quit. The first plan's "Hourly / On every version / Off" choice is
dropped: users should not have to choose a schedule.

### 1.6 A second backup later (cloud), without building it now
The owner may later add a cloud backup that does not use GitHub. To keep that open, without building
abstractions for it now:
- **History is local git and does not depend on where it's backed up.** A project with no backup ("Only on this
  Mac") has the full history.
- **Backup is only "send the repository somewhere".** All GitHub-specific code stays in `crates/github` and
  `crates/vcs/src/remote.rs`. The status model (`BackupStatus`) and the UI talk about "backup", not git.
- The paper `.toml` records everything needed to fetch a PDF by `sha`, so a later cloud backup can carry PDFs.
  `// LATER(cloud-backup): …` notes mark these spots. Don't add a provider trait until a second provider exists.

---

## 2. What is in the repository

```
masters-thesis/                 (one GitHub repo per project)
├── thesis.toml                 Writing (identity + [vcs] never rolled back)
├── main.typ, template.typ      Writing
├── chapters/, figures/         Writing
├── refs.bib                    Papers (generated, committed with the Papers change that caused it)
├── notes/*.md                  Notes
├── library/
│   ├── papers/*.toml           Papers
│   ├── collections.toml        Papers (moved from thesis.toml)
│   └── pdf/                    gitignored: stays on this Mac
├── exports/, .thesis/          gitignored
└── .gitignore                  generated: exports/, .thesis/, library/pdf/, .DS_Store (+ large files, §9.1)
```

`tw_core::project::GITIGNORE` gains `library/pdf/`. `vcs` never stages ignored paths even if `.gitignore` was edited.

---

## 3. History model (`crates/vcs`)

### 3.1 Commits
Every commit is on `main`, touches one area and carries trailers (any git tool still works):

| Kind | Made by | Subject example | Trailers |
|---|---|---|---|
| `autosave` | autosave policy (§4) | `Writing: Revised §3.1 Sequence vs. token` | `Thesis-Area`, `Thesis-Kind`, `Thesis-Words: +88/-0`, `Thesis-Files` |
| `autosave` | ″ | `Papers: Annotated Abernathy et al. 2020` | `Thesis-Area: papers`, `Thesis-Papers`, `Thesis-Highlights: +3`, `Thesis-Margin-Notes: +1` |
| `autosave` | ″ | `Notes: Edited 3 notes` | `Thesis-Area: notes`, `Thesis-Notes: 01JC…,01JD…` |
| `import` | bulk import (Issue 3) | `Papers: Imported 12 papers from Zotero` | `Thesis-Count`, `Thesis-Source` |
| `progress` | reading progress only (§4) | `Papers: Reading progress` | hidden in History |
| `restore` | restore (§7) | `Writing: Restored Chapter 3 from v23` | `Thesis-Restore-Of: <sha>`, `Thesis-Restore-Label: v23` |
| `sync` | merge with GitHub (§9.2) | `Synced with GitHub` | merge commit, the only multi-area commit |
| `migrate` | one-time migration (§13) | `Moved collections to library/collections.toml` | the only other multi-area commit |

- Subjects come from `crates/typst-tools::summarize` (Writing; first plan's rules: "Drafted Table 3.1 and §3.1",
  "Started Chapter 4: Evaluation", "Added 2 citations to Chapter 3", "Updated title page", "Updated document parts",
  fallback "Edited Chapter 3") and from small summarizers for Notes ("New note: <title>", "Edited <title>", "Edited 3
  notes", "Deleted note: <title>", "Edited paper note: <short ref>") and Papers ("Added 2 papers", "Removed 1 paper",
  "Annotated <short ref>", "Annotated Tessera + 2 papers", "Updated collections"). ≤ 48 characters.
- Author identity as before (profile name + GitHub noreply email if connected, else `<name> <local@paper-writer>`).
- Commits are built with `git2` straight from disk after flushing open buffers, staging only the area's changed
  paths. `.git/index.lock` older than 60 s with no git process is removed on startup.

### 3.2 Milestones
- Annotated tag `milestone/vN`; tag message = title, optional note, and when made from an export
  `Thesis-Export: exports/<file>.pdf`, `Thesis-Export-Sha`, `Thesis-Export-Pages`.
- `N` = highest existing milestone + 1. The project's first commit ("Create thesis") is tagged `milestone/v1` at
  creation (Issue 1's `init` gains the tag).
- Two Macs can both make `v25` while offline. Before pushing, an unpushed milestone whose number exists on GitHub for
  another commit is renumbered to the next free number (it was never visible to anyone else). Pushed tags are never
  moved or deleted.

### 3.3 Labels
- Milestone: `v24`. Every other visible point in a tab: `v24.k`, where `k` counts **that tab's** points after `v24`.
  So in Writing `v24.2` is the second writing autosave after v24; Notes has its own `v24.1`, `v24.2`, … Labels show
  with the tab context everywhere (rows, compare chips, restore sheet, toasts: "Writing restored to v23.2").
- Labels are derived from history order (commit time, ties by topology), cached in `app.db` (`history` table from
  PR #9, plus `area`). A sync merge can insert another Mac's points in between; labels after them may shift. Milestone
  numbers never shift.

---

## 4. Autosave policy (`app::services::vcs::policy`, reused with per-area state)

- Each area has its own pending state (changed paths from the DocumentStore, library/notes services and the watcher,
  mapped with `Area::of`).
- An area is committed when it has changes and **10 s passed without changes in that area**, or **5 min passed since
  its last commit** while changes keep coming, or on project close / project switch / app quit (5 s budget), or right
  before a milestone, restore, export or sync. Reader sessions therefore become one "Annotated …" point.
- **Reading progress only** (`[reading]` page/percent/seconds_read/last_opened in a paper file, nothing else) is
  committed as kind `progress` at most every 30 min and on close, and is hidden in History. A real Papers change
  includes any pending progress silently. Queue order and read state (`unread | in_progress | done`) are real
  changes.
- Never blocks typing: runs on the blocking pool, ≤ 50 ms for typical changes. Autosave never fails loudly: errors are
  logged, retried at the next trigger, and shown only as the backup indicator turning orange after repeated failures.

---

## 5. Save Milestone (⌘S)

- Popover anchored to the toolbar (or the History "Save Milestone…" button): title field prefilled with a
  suggestion and selected (typing replaces it), optional note, and a summary line of everything since the last
  milestone: "v25 · Writing +412 −36 words · 2 notes · 3 highlights". ↩ saves, Esc cancels.
- Saving: flush, autosave every area with pending changes, tag `milestone/v25`, push now if backup is on. Toast
  "Saved v25 · Backing up…" → "Backed up".
- Nothing changed in any area since the last milestone: "No changes since v24", button disabled.
- The suggestion uses the Writing summary when writing changed, else Notes/Papers ("Organised reading notes").

---

## 6. History view (05A, 05F, 05G, 05H)

- Toolbar: "History" + "24 milestones · backed up to GitHub 4 min ago" (or "· not backed up yet · Set up", "· backup
  failed · Retry", "· only on this Mac"); segmented **Writing | Notes | Papers** (the first plan's "Everything" tab is
  dropped); primary "Save Milestone…".
- **Timeline** (as in 05A and 4b): day groups, the 1 px line, node icons. Milestones: black circle with flag, title,
  `v22` + "PDF · 38 pp" pill when it has an export. Autosave rows: grey dot, subject, `v24.1`, stats ("+88 words",
  "3 highlights", "2 notes"). More than 3 autosaves in a row collapse ("5 autosaves · +240 words", expandable). 100
  commits per page, rendered from the `app.db` cache on revisit.
- **Compare** (row vs. the previous point in the same tab by default; ⌘-click a second row; base chip opens a picker):
  - Writing: Rendered | Source diff from PR #9 (`typst-tools::diffmark`, separate engine session, cache by commit
    pair, Source fallback when the marked source does not compile), change navigation pill, "Chapter 3 · page 23".
  - Notes: changed notes list + text diff of the selected note (05F, approved in 4b).
  - Papers: changed papers, added/removed papers tabs, Changes | Paper toggle (05G, 05H, approved in 4b).
- Primary compare action: "Restore v23…" (opens §7 for the current tab).

---

## 7. Restore (05B)

Restore always works on **one area** (the History tab you are in), never on the others.

| Tab | Choices in the sheet | What comes back |
|---|---|---|
| Writing | whole writing (default) or "Only Chapter 3 (`03-retrieval.typ`)" (default when the comparison touches one chapter) | Writing paths; `thesis.toml` key by key (§1.2) |
| Notes | this note (default when one is selected, paper notes included) or all notes | the note file(s); deleted notes come back ("Bring back") |
| Papers | this paper (its metadata, highlights, margin notes) or the whole paper list | the paper file(s), `library/collections.toml`, regenerated `refs.bib`; removed papers come back with their PDF if it is still on this Mac, else in the "PDF not on this Mac" state (§8) |

- Sheet copy for Writing: eyebrow "HISTORY", title "Restore your writing to v23?", body "Your writing goes back to how
  it was on 5 Nov, 11:02. Notes and papers stay as they are. Your current text is kept in history, so you can undo
  this anytime." Row "Compared with now · −412 words · −1 table · −2 citations". Buttons Cancel / **↺ Restore v23**.
  Notes and Papers use the same layout with their own sentence ("Your highlights and notes on Abernathy et al. 2020 go
  back…"). This stays the app's only confirmation dialog.
- Process (atomic, one blocking task, spinner on the button):
  1. Flush and autosave the area ("Before restoring v23"): this is the undo point.
  2. Write the chosen paths from the target commit (deleted files removed, re-created files created).
  3. Reload affected open buffers and views (editor cursor at the first change; library and notes refresh through
     their existing `*://changed` events).
  4. Commit kind `restore` ("Writing: Restored Chapter 3 from v23").
  5. Toast "Writing restored to v23 · Undo". Undo restores the "Before restoring" point the same way (no second
     safety point).
- Links between areas stay valid: note anchors into chapters are text-quote anchors and re-resolve (an anchor that
  no longer matches shows "Not found in the text", as in Issue 3); a citation to a paper that is no longer in the
  library shows as a broken key in Citations (Issue 3 health check). Restore never deletes anything in another area
  to "fix" links.

---

## 8. PDFs on another Mac

- `PaperFile.attachments[]` keeps `sha`, `label`, `pages`, `primary`, plus new optional `source_url` (where it was
  downloaded from) and `file_name` (original file name). Import fills them.
- A paper whose PDF is missing (fresh clone, or the file was deleted) shows everywhere as **"PDF not on this Mac"**:
  Library row badge, Reader placeholder with **Download again** (when `source_url`, arXiv or an open-access DOI via
  Unpaywall is known) and **Choose File…**. Library toolbar: "Download missing PDFs (12)" runs them in the
  background (`import://progress`).
- Highlights, margin notes and the paper note are shown in the Reader's side panels even without the PDF.
- A chosen or downloaded file with the **same sha** is used as is. A **different** file (another arXiv version) is
  accepted after "This is a different version of the PDF. Highlights are placed by their text." Highlights are
  re-placed by their text anchor (`text` + `anchor.prefix/suffix`) on the new text layer. Rects and page are rewritten.
  Highlights that can't be found stay listed with "Not found in this PDF". The attachment's `sha` is updated (a
  normal Papers autosave).
- Full-text search (Issue 3) indexes a PDF when it arrives.

---

## 9. GitHub backup & sync (`crates/vcs::remote`, `crates/github`, reused from PR #9)

### 9.1 Backup (push)
- `thesis.toml [vcs] backup = true | false` (replaces `auto_backup`; default `true` when a remote exists).
- Push `main` + `milestone/*` over HTTPS with the Keychain token: 2 min after the last commit (debounced), right
  after a milestone, on quit (5 s budget), and on "Back up now". Retry with backoff (1, 5, 15 min); offline → queued.
- Status `BackupStatus { last_push_at, ahead_by, state: Idle | Pushing | Failed { reason } | NotConnected |
  LocalOnly }` on `vcs://status`: History subtitle, Settings › Sync & Backup, sidebar footer cloud glyph (grey idle,
  accent pushing, orange failed).
- Files over 50 MB are never committed: they are added to `.gitignore` under a Paper Writer header with a notice
  ("big-dataset.csv is too large to back up (120 MB)").

### 9.2 Pull / two Macs
- On project open and before each push: autosave pending changes, then `fetch`.
- Remote ahead, nothing new locally → fast-forward, reload views.
- Both changed → 3-way merge. Different files merge cleanly (writing on one Mac and annotating on the other is the
  common case and never conflicts). Commit "Synced with GitHub".
- Same file changed on both:
  - `.typ` / `.md` / `.bib`: line-level 3-way merge; real conflicts go to the conflict review sheet (side by side,
    word-level, Keep mine / Keep theirs / Keep both). Never conflict markers in the user's files.
  - `library/papers/*.toml`, `library/collections.toml` and note front matter: **merged by structure**: highlights
    and questions by `id`, fields one by one. Only the same field of the same item changed on both Macs is a conflict
    (shown in the same sheet).
- **Open from GitHub** (home "New Project" menu + onboarding "Open an existing project"): repositories the app can
  access that contain `thesis.toml` → clone into `~/Thesis/<name>` → register → open; missing PDFs show §8.

### 9.3 Settings › Sync & Backup (10B)
GitHub account row (Issue 1); Repository (github.com link, "Change…"); **Back up to GitHub** switch with "Backed up
4 min ago" and "Back up now"; "What's backed up: your writing, notes, highlights and paper list. PDFs stay on this
Mac."; "Only on this Mac" explanation when not connected; advanced: "Show project folder in
Finder". The "Save a version when you export a PDF" toggle is removed (§11).

### 9.4 New projects
Creating a project never waits for GitHub. If GitHub is connected, the New Project sheet's backup row ("Back up to
github.com/lena/<slug>", on by default) runs the 11F′ steps (create the repository, give access) right after the
project opens, in a small sheet with "Later". "Later" keeps full local history; History and Sync & Backup show "not
backed up yet · Set up". When access arrives, the whole history and all milestones are pushed.

---

## 10. Sharing: not in the app (owner decision 2026-11-22)

Sharing is left out completely for now. With one repository per project, an invited collaborator would see the
whole project, including notes and highlights. Remove what PR #9 built for it: "Invite supervisor" and the
collaborators list (Settings), home **"Shared with me"** (sidebar item, filter, cards), the read-only banner and
local-only notes for shared projects, `crates/github/src/sharing.rs`, `tw_core::project::share` (`.thesis/share.toml`),
their commands, events, tests and demo data, and the "shared with 2" project card meta. Students send their
supervisor PDFs (Export, Supervisor review preset). Sharing can come back later as its own issue.

---

## 11. Export integration (Issue 2's `ExportHooks`)
- Before every export: autosave all areas, so the PDF always matches a history point. The export sheet shows "built
  from v24.3" (the Writing label). The `version_on_export` setting and its onboarding toggle are removed.
- "Save as milestone" in the export sheet (06A): makes `milestone/vN` with the export path/sha/pages. The History
  milestone shows "PDF · 42 pp" (opens the file if still in `exports/`, else "Re-export from v22", compiled from a
  temporary worktree).
- **Supervisor review** preset (09A): marks changes since the last milestone (dropdown "changes since v22") with
  diffmark + `tw-mode=review`. Writing only.
- Capability flags `vcs.milestones` (the first plan's `vcs.versions` is folded into it).
- A final-submission milestone offers "Mark project as submitted" (`thesis.toml status = "submitted"`, 00B chip).

---

## 12. Other surfaces
- Sidebar "History" badge = latest milestone (`v24`).
- ⌘K: "Save Milestone", "Compare with last milestone", "Restore…", "Back up now".
- Copy: everywhere the UI says "version" for the old tier, it now says "milestone". Onboarding 11A "Every version
  saved / Go back to any earlier draft" stays (true for autosaves). 11E/11F lose the export toggle; 11F's "Back up
  automatically · Every hour while you work" becomes "Back up automatically · A few minutes after you change
  something".

---

## 13. Migration (projects created by PR #9 builds)
Runs once per project on open, in `vcs::migrate`, each step its own commit (kind `migrate`), never rewriting history:
1. Stop tracking PDFs: `.gitignore` gains `library/pdf/`; `git rm --cached -r library/pdf` ("Papers: Stopped backing
   up PDF files · they stay on this Mac"). Old commits on GitHub still contain the PDFs (there are no real users yet;
   no history rewrite).
2. Move `[[collections]]` from `thesis.toml` to `library/collections.toml`.
3. Tag every old `Thesis-Kind: version` commit that has no milestone tag as `milestone/v<its Thesis-Version>`.
4. `[vcs] auto_backup = "off"` → `backup = false`, otherwise `true`; drop `version_on_export`.
Old mixed-area commits still show in every tab they touch (tabs are path filters), so nothing disappears.

---

## 14. Design first (Paper, file "Thesis App")
Update, then stop for owner approval with before/after screenshots:
- 05A History: tabs **Writing | Notes | Papers**, milestone/autosave rows only, "Save Milestone…", subtitle states.
- 05B Restore: area-scoped copy for Writing; Notes and Papers variants (one artboard each).
- 05F / 05G / 05H: tab labels and labels as §3.3.
- Save Milestone popover (Issue 4's existing popover artboard): "Save Milestone" wording, the area summary line.
- 10B Sync & Backup: §9.3.
- 06A / 09A rows: "built from v24.3", "Save as milestone".
- 11E / 11F copy (§12).
- 00B and the home sidebar: remove "Shared with me" (§10).
- **New:** Reader "PDF not on this Mac" placeholder; Library row badge + "Download missing PDFs"; "different
  version of the PDF" notice; New Project backup row + post-create GitHub sheet (reuse 11F′ layout).

---

## 15. What to reuse from PR #9 / Issue 4b

| Keep | Change | Drop |
|---|---|---|
| `crates/vcs` commit/trailers/history cache, `remote` push + backoff, `sync` + `merge3`, `clone`, `restore` path checkout; `typst-tools::diffmark` + summarize; rendered/source compare; 4b Notes/Papers compare panes and sub-labels; backup status + sidebar glyph; conflict sheet; Open from GitHub; large-file exclusion | per-area pending state and commits (`area.rs`), milestone = ⌘S, labels per tab, restore per area + `thesis.toml` key-level, structural merge for paper/note TOML, push cadence, settings pane, export hook (autosave instead of version) | "version" kind and its numbering, "Everything" tab, hourly/on-version backup choice, `version_on_export`, PDFs in git, all sharing (§10) |

Implement on top of the 4b lead branch (`issue-4b/lead` after the history slice merges), so PR #9 + 4b + this
revision land together.

---

## 16. Demo seed
- Rebuild the Master's thesis history with areas: the 4b demo sequence (`04b-owner-review-fixes.md` on `issue-4b/lead`) becomes milestones v19 "Drafted
  §2.5", v20 "Chapter 2 complete", v21 "Organised reading notes", v22 "Sent to supervisor" (PDF · 38 pp), v23
  "Compared Lattice-Seq with Tessera", v24 "Drafted Table 3.1 and §3.1"; the in-between events become autosaves in their
  area (Papers: imported 12 from Zotero, annotated Abernathy, removed Halloran 2023, added 2, annotated Tessera + 2; Notes:
  Retrieval budget per query, Meeting with Prof. Weber, Tessera critique, edited 3 notes; Writing: 13:10 +88). The
  v23→v24 Writing diff still reproduces 05A exactly.
- `library/pdf/` present on disk but untracked; one demo paper without its PDF to show §8.
- Local bare repository as the fake GitHub (`$TW_DEMO_DIR/remote.git`), "backed up to GitHub 4 min ago".

---

## 17. Acceptance criteria
- [ ] Typing, annotating and editing notes for a few minutes creates autosaves; **every commit touches one area**
      (test asserts it over the whole demo history and a scripted session); nothing ever asks the user to save.
- [ ] ⌘S creates `milestone/vN` with a sensible suggestion; labels `vN.k` per tab are correct.
- [ ] Restore Writing to v23 leaves `notes/**` and `library/**` byte-for-byte unchanged; Undo returns the writing to
      the exact pre-restore bytes. Same for Notes (one note / all) and Papers (one paper / all), with the other two
      areas unchanged. `thesis.toml` keeps `id`, `status`, `[vcs]`.
- [ ] `library/pdf/` never appears in any commit; the GitHub repository contains writing, notes, paper files,
      collections and `refs.bib`.
- [ ] Fresh clone on a "second Mac" (second data dir): writing, notes, highlights present; missing PDFs show §8;
      "Download again" restores an arXiv PDF with the same sha; a different PDF version re-places highlights by text.
- [ ] Two clones: writing on one and annotating on the other sync cleanly; both adding highlights to the same paper
      merges without conflict; the same paragraph edited on both opens the conflict sheet; offline milestone numbers
      are renumbered before push.
- [ ] Backup pushes ~2 min after changes, immediately after a milestone, on quit, and after reconnecting; status
      texts correct. Real GitHub manual pass (owner account) for push, clone and Open from GitHub.
- [ ] PR #9-era project migrates (§13) without losing anything; old history visible.
- [ ] Budgets: autosave ≤ 50 ms, milestone ≤ 150 ms (local), History first paint ≤ 100 ms cached. Report numbers.
- [ ] Screens of §14 match the approved Paper artboards (`.context/screens/issue-4/`).
- [ ] Tests: area map; per-area autosave policy (fake clock); progress-only commits; labels; milestone numbering +
      renumbering; restore per area + undo; `thesis.toml` key-level restore; structural TOML merge; migration; push
      to a local bare remote; summarize/diffmark snapshots from PR #9 still pass.

## 18. Risks & notes
- Never rewrite pushed history; collapsing autosaves is UI only.
- `git log -- <paths>` on long histories: rely on the `app.db` cache (area stored per commit) rather than path
  filtering at read time.
- Text re-anchoring of highlights across PDF versions is best-effort; never drop a highlight that can't be placed.
- `git2` HTTPS push in a signed build is re-verified in Issue 5.
