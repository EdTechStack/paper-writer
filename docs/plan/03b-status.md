# Issue 3b: status

Each slice keeps its section current (done · in progress · next · blockers) and commits it on `issue-3b/<slice>`
(pushed to origin). Lead branch: `bangkok/issue-3b`.

## Lead log
- 2026-11-18: design approved; plan updated; slices `tables`, `reader`, `notes` launched.

- 2026-11-18: all slices merged (7dce41c). fmt, clippy -D warnings, cargo test --workspace, UI typecheck / 490 tests / lint 0 errors green. PR opened.

## tables
- Branch `issue-3b/tables` (port 1481). Status: **done** (merged lead + `issue-3b/reader` at the end; UI checks green).
- B1: click selects, double-click/↩ opens (reader `openPaper`), Select mode (button, ⌘/⇧-click, ⇧-arrows, ⌘A; Esc/Done
  leave), glass batch bar Open (`openPapers`) · Cite · Add to collection · Export BibTeX (00G: Open · Add to project… ·
  Export BibTeX); toolbar Filter/Grid/Inspector removed; grid view + 01G deleted; header sorting on every column
  (client-side, `ui/src/features/tables/sort.ts`), CITED IN by first chapter, uncited last; 01E relevance and 01B
  recently added until a header is clicked; inspector < 1280 px collapses (`tables/narrow.ts`); buttons right-aligned.
- B7: Citations same model (08C Select mode, Copy cite keys · Copy BibTeX glass bar), search field, inspector always on,
  sortable Reference/Year/Used in (default ↑)/Status. B3: no Cite in library/reading inspectors; Reading "Continue".
- Deep links: 01A 01I (new) 01B 01E 00G 08A 08B 08C (new); 01G removed. Snapshots in .context/screens/issue-3b/.
- Notes sidebar icon: done by `notes` (design/icons/nav.tsx), nothing left for tables.

## reader
- Branch `issue-3b/reader` (port 1482). Status: **done** (lead + notes + tables merged in; PaperNoteEditor mounted).
- API: `openPapers(projectId, citekeys, { origin? })` / `openPaper` (replaces the list) / `openList()` in `~/features/reader`.
- B2 root cause: `body` sets `-webkit-user-select: none`; the text layer only had unprefixed `user-select: text`
  (WebKit ignores it) → nothing selectable, so Highlight/Comment never fired (Area needs no selection). ⌥-drag now
  builds its own selection (WebKit starts none while ⌥ is held).
- E2E: `scripts/e2e-reader.sh` (`--screen 02A-e2e`) drags with real NSEvents (`dev_native_drag`, `--screen` only)
  at 100 % and 200 %: pill, 4 colors, Add note, Quote, Comment tool, ⌥-drag → PASS. It brings the window to the front.
- Layout 02A/02C (floating cards, page scrolls under them, zoom 50–200 %), open papers (popup, ‹ 1 of N ›, ⌃⇥, ⌘W),
  Cite button + `cite.insert` ⇧⌘C removed, Paper pane 03H/03K (why-line, picker, margin-note column).
- Contract changes (additive): commands `dev_native_drag`, `dev_e2e_result`; action id `cite.insert` removed.
- Deep links: 02A, 02B, 02C, 03H, 03K, 02A-e2e. Kept: soft page shadow (owner asked for a visible page edge;
  Paper's 02A/02C page has none).

## notes
- Branch `issue-3b/notes` (port 1483). Status: **done** (B4 component ready; mounting it is the `reader` slice's step).
- Done: speech-bubble Notes icon; B5 `PaperHighlights` (07A, 03D); 03J `PaneNote`; deep link 03J; event `window://open-paper`.
- **B4 for `reader`**: `import { PaperNoteEditor } from "~/features/notes/PaperNoteEditor"`; in `PaperNotePanel` replace
  the Summary + Open questions blocks with `<PaperNoteEditor projectId citekey={props.detail.row.citekey} note={note()}
  onPatch={(p) => props.store.updateNote(p)} />` (root `display: contents`: Summary, Open questions as a `- [ ]`
  checklist, spacer, floating 270 format bar). `formatBar={false}` + `<FormatBar variant="panel" view>` to place the bar yourself.
- Snapshots `.context/screens/issue-3b/{07A,03D,03B,03J}.png` match Paper. Known differences: demo Abernathy paper has
  24 highlights (Paper shows 6); Paper's sidebar artboards still draw the old Notes icon (owner decision: bubble everywhere).
- Checks: typecheck, 470 UI tests, lint 0 errors, cargo fmt + clippy -p app clean, bindings regenerated.
