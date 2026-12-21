# Issue 4c: owner review fixes (after testing Issue 4 revised)

The owner tested the Issue 4 revised build (lead branch `pretoria/history-redesign-remove-sharing`) on 2026-11-23.
This batch fixes what they found. Same lead branch; slices `04c/<slice>`.

Rules: read `CLAUDE.md`, `docs/plan/00-overview.md`, `docs/plan/04-history-versioning-github.md` and
`docs/plan/04-agent-brief.md` ("Shared rules", approved artboards). Plain language in the UI. Fix root causes in the
layer that owns the behaviour; no demo-only special cases. Every fix gets a regression test (Rust or vitest). Demo
data is seeded in the backend. Commit + push after every step that compiles.

## Findings (owner's words, then what we do)

### History (slice `history-fix`)
1. "In the history the notes overview on the left looks different from the designs; the background should be white
   as well." → The changed-notes list in History → Notes (05F, node `1AVI-0`) sits on the white content background
   like the artboard, not a grey panel. Match 05F exactly (background, row style, selected row).
2. "When at paper highlight changes and you want to switch to e.g. 2 added papers nothing changes, except the papers
   break a bit and you cannot switch between papers." → In History → Papers, every changed paper (annotated, added,
   removed) must be reachable and switching must always work: the "Tessera · 1 of 3" switcher (05G `1BBA-0`) and the
   added/removed view (05H `1BYN-0`). Reproduce: select v22.3, switch papers, then select v22.2 "Added 2 papers" and
   back. No broken layout, the switcher always updates the page and cards.
3. "Remove the clock icon in the top of every screen, I changed my mind." → Remove the History clock button from the
   Write, Notes, Library and Reader toolbars (and its tests/deep-link checks). Sidebar "History" and the ⌘K entries
   stay. Paper artboards 03A/07A/01A/02A are updated the same way.
4. "In the history the position of margin notes is sometimes off." → In History → Papers, margin cards line up with
   their highlight on the page (same placement logic as the Reader, 02A), also after switching papers, scrolling and
   resizing.

### Writing (slice `write-perf`)
5. "When writing more than one sentence of Typst text it often completely freezes for a second." → Reproduce in the
   demo (Write, Chapter 3, type 2–3 sentences at normal speed). Profile (UI main thread, IPC, compile, disk save,
   autosave/vcs ticker, watcher, spell check, outline, word count) and fix the root cause. Typing must never block:
   keystroke → preview stays within the Issue 2 budget (p95 ≤ 50 ms debug), no frame > 100 ms while typing. Add a
   regression test or perf probe that would catch the stall.
6. "Generally can the saving happen after like 10 s after finished writing something?" (owner chose: the history
   autosave point) → Autosave idle threshold 60 s → **10 s** for every area (`app::services::vcs::policy`); the 5 min
   cap while changes keep coming, the import batch rule, progress throttling and flush on close/quit stay. Disk save
   stays immediate (~500 ms). Update spec §4 text and the policy tests.

### Notes (slice `paper-notes`)
7. "The paper notes seem not to save as notes but creating a separate note saves." (owner: the edit never shows up
   in History → Notes) → Paper notes become Notes-area data. Move each paper's note (summary, open questions,
   relevance, used-in, any other `PaperNote` field) out of `library/papers/<key>.toml` into one note file per paper
   under `notes/` (e.g. `notes/papers/<citekey>.md`, front matter `paper = "<citekey>"` + the structured fields, body
   markdown), owned by `crates/notes`. Reader left panel, Notes screen and citations read/write it there; the UI looks
   the same. One-time migration in `vcs::migrate` (own `migrate` commit, idempotent) moves existing paper notes; the
   demo seed writes the new files. Paper-note edits now appear in History → Notes ("Edited paper note: Abernathy et al.
   2020") and restore with Notes; Papers history no longer lists them. Update spec §1.2 table and `Area` docs.

### Reader (slice `reader`)
8. "When zooming in the paper reader the margin notes flicker and move rapidly. Once you stop they are fine." →
   Margin cards follow the page smoothly during pinch/⌘-scroll zoom (no flicker, no jumping, no relayout storm):
   position them from the same transform as the page (or freeze + animate to the final layout), throttled to frames.

## Slices
| Slice | Findings | Branch | Owns |
|---|---|---|---|
| `history-fix` | 1, 2, 3, 4 | `04c/history-fix` | `ui/src/features/history/**`, the 4 clock-button lines + their tests |
| `write-perf` | 5, 6 | `04c/write-perf` | write/preview/engine/vcs-policy code on the stall path, `services/vcs/policy.rs` |
| `paper-notes` | 7 | `04c/paper-notes` | `crates/notes`, `crates/library` PaperNote removal, `vcs::migrate` step, notes/reader paper-note IPC + UI wiring, demo seed |
| `reader` | 8 | `04c/reader` | `ui/src/features/reader/**` margin-card layout |

`history-fix` and `reader` both place margin cards: `reader` owns the shared placement code if one exists;
`history-fix` reuses it (merge `origin/04c/reader` when it lands) instead of copying.

## Round 2 (owner, 2026-11-23 evening)
9. "The freezes still happen, not only in Typst but also when writing notes and margin notes in papers. An older build
   from Issue 3 has the same issue but much less often. Typing Typst also felt more responsive in the older build."
   → App-wide input stalls (all three editors) that got worse since Issue 3, plus worse keystroke-to-paint latency in
   the Typst editor. Slice `freeze`: measure first (both builds, same probe), find every cause, fix at the root.
   Targets (debug build, demo data): no main-thread task > 100 ms and no frame gap > 100 ms during 60 s of typing in
   each editor (Write, Note body, Reader margin note), including an autosave and a backup push in that window;
   keystroke → editor paint p95 ≤ 33 ms; no worse than the Issue 3 build on the same probe.
