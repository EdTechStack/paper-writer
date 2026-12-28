# Issue 14: agent brief

Issue file: `docs/plan/14-browser-import.md` (§1 "Results" and "Owner's try" are facts: build on them). Status: `docs/plan/14-status.md`.
Lead branch: `bangalore/issue-14-orchestration`.

## Goal
You look at a paper in the browser, click the Paper Writer icon once, and it is in your library with PDF and BibTeX entry. The panel follows the
page by itself. An opened PDF joins the paper you just looked at. If something is missing you drop the PDF or paste BibTeX. The app sets this up in
three steps with pictures. The run ends with a reviewed branch; no release, no store account.

## Owner decisions (2026-12-26/27, gate 1)
- **Icon click saves at once**, with Undo. While the panel is open it follows the page by itself, but it only shows: saving takes the icon or
  "Save this paper".
- **An opened PDF joins its paper** without a click, if that paper was just looked at. If that paper is already saved, the PDF is added at once.
- Project: the one opened last in the app; visible and changeable in the panel. New papers go to "To Read", as in Add Paper.
- Access to **all websites**, used only while the panel is open.
- Entry: DOI or arXiv id → our lookup → the page's own data → the PDF. Pasted BibTeX is taken as it is.
- App closed: the paper waits and is added at the next start, exactly once.
- **Chrome and Edge** on Mac, Windows, Linux; **Search** (macOS, `github.com/driceroland/Search`, Safari's engine) must work. Safari and Firefox: not now.
- Two old bugs (a PDF for a known paper is thrown away by `Pipeline::pdf`; LaTeX projects missing in Add Paper) are fixed by **another chat**. Don't
  touch them. A browser item still has to add its PDF to its paper: see slice `intake`.

## Shared rules
- Read order: `CLAUDE.md`, `.claude/orchestrate.md`, this brief, your sections of the issue file.
- **Push only your slice branch** (`14/<slice>`), last commit message with `[skip ci]` unless your slice says otherwise. No PRs, tags, releases.
- Issues 11, 12 and 13 run at the same time (overview §13.2). We own `library/src/import/**`, `services/import.rs`, Add Paper sheet. Settings belong
  to 13: we add **one section in one file**. `i18n/en`, `CHANGELOG.md`, `ROADMAP.md`: own lines only.
- **Machine is shared by four runs.** Each slice has its own target folder (`env.sh`), incremental builds off, 3 build jobs. Build only the crates you
  need (`-p`). Never `cargo clean` another folder.
- **Never touch real browsers.** No writes into a real `NativeMessagingHosts` folder, no registry writes, no start of the installed Chrome with the
  user's profile, no start of the installed Search. Tests get their roots as parameters and use temp folders. Tests against a real Chrome use a
  throwaway `--user-data-dir` (a helper registered in `<user-data-dir>/NativeMessagingHosts` is found there on the Mac).
- Robot checks on publisher sites are never worked around. Tests use saved small HTML pages written by us, not copies of publishers' pages.
- The throwaway code of step 0 is in the lead worktree: `/Users/juliusluckefahr/conductor/workspaces/paper-writer/bangalore/.context/14/spike` (read
  only): `ext/` (read.js, panel.js: page reading, joining, both PDF ways, port handling), `host/host.py`, `scenario.mjs` (drives real Chrome over the
  CDP pipe, `Extensions.loadUnpacked` + `Extensions.triggerAction`), `search_probe.py`. Take what works, write it properly.

### Contract (on the lead branch before wave 1; change it only through the orchestrator)
- **`crates/browser`** (package `browser`, no Tauri): `protocol.rs` (every message, both sides), `inbox.rs` (handover folder, results, state file, "app
  is running" lock), `ids.rs` (extension id from the key, id from a folder path for Search, the accepted callers), `connect.rs` (types only at first).
- **Messages**: request `{ protocol, seq, body }`, answer `{ re, body }`. `save` is answered by several `item` answers with the same `re`; the last one
  has `phase` `done`, `failed` or `waiting` (app closed). An `item` id is a ULID made by the panel and stays the same when a PDF or BibTeX
  comes later: that is how both land in one paper. Answers without a known `re` are ignored; `hello` is said again until it is answered (Search loses
  or returns the first messages). PDF pieces are at most 256 KB before base64.
- **`extension/src/protocol.ts` is generated** by `cargo bindings` together with `ui/src/ipc/bindings.ts`. Never edit it by hand.
- **Handover**: `<data>/browser/inbox/<request ulid>/{request.json,paper.pdf}`, first written in `<data>/browser/staging/`, then renamed. The app deletes
  the request after `<data>/browser/results/<item>.json` is written. `<data>/browser/state.json` = projects for the panel. `<data>/browser/seen/<browser>.json`
  = last `hello`. The helper never opens the database.
- **IPC** (`commands/browser.rs`, stubs exist): `browser_connections`, `browser_connect`, `browser_disconnect`, `browser_copy_address`, `browser_show_folder`,
  `browser_try`; events `BrowserChanged` (states changed) and `BrowserShowPaper` (panel's "Show in Paper Writer").
- **Extension model**: `extension/src/model.ts` has the state the panel draws (`PanelState`) and the actions it can call (`PanelActions`). Slice `reader`
  fills it, slice `panel` draws it. Neither imports the other's files.
- Names: helper `io.github.edtechstack.paperwriter`; extension id `fjhlbocfaobobhndogjbnaplkdfajkji` (public key in `ids.rs`; the private half does not exist).
- No database migration in this issue. Demo states live in `fixtures/demo` (`tw-demo`), never in the UI.

## Design (Paper file "Thesis App", page "Full Design")
One design agent, in this order, one new row at **y 24600**, starting at x 0 (rows of 11: 20880, 12: 22120, 13: 23360; check that the row is free, else
go further down). Codes `21A` to `21H`; check that they are unused. Never touch boards you did not make.

General: calm, native macOS feel, the app's tokens, plain words, no technical terms ("helper", "extension id", "native messaging" never appear). The panel is
**380 px wide** in the browser's own side panel area and must also hold at 320 and 480. It has no window buttons and no own title bar (the browser draws
"Paper Writer" above it). Light mode like all boards.

1. **21A Browser — Saved.** 1520×930 "Window": a neutral browser window (plain tab bar and address field, no real browser's logo) with a simple paper page
   (title "Attention Is All You Need", arXiv) and our panel docked on the right. Panel: title, "Vaswani, Shazeer, Parmar, et al. · 2017", two quiet
   check lines "Entry" and "PDF", "In *Adaptive Retrieval*" with a project menu, the cite key in mono, **Undo** and **Show in Paper Writer**.
   Below, always in the same place: the field for the rest, small and quiet when nothing is missing.
2. **21B Browser — Panel states.** One board with panel frames (380 wide) side by side, each with a small caption:
   found, not saved yet ("Save this paper" primary) · saving (Entry arrived, PDF still loading) · PDF missing ("Open the PDF in the browser and it is added by
   itself, or drop it here") · PDF open in this tab, added to its paper · entry missing ("Paste BibTeX, a DOI or a title") · a file dragged over the panel ·
   no paper on this page (empty field works alone) · already in your library (with and without "PDF added") · app closed ("Saved. Paper Writer adds it when
   it opens next." + "Open Paper Writer") · app not found ("Open Paper Writer once, then try again.") · page still loading · couldn't save (error, Try again) ·
   undone ("Removed" + Save again) · no project yet · browser must be restarted after an update · project menu open (8 projects, long names) ·
   very long title and 30 authors.
3. **21C Settings — Save papers from your browser.** From today's Settings › Library & PDFs board: a section "Save papers from your browser", one line what
   it does, one row per installed browser with its name: "Connect". Side frames for a row: not connected · connected ("Last used today") · no sign of
   life ("Nothing from Chrome since Monday. Is Developer mode still on?" + "Set up again") · menu with Disconnect · no supported browser installed ("Works with
   Chrome, Edge and Search") · app runs from the disk image ("Move Paper Writer to Applications first").
4. **21D Set up Chrome.** A sheet over Settings with **three steps**, each with a simple drawn picture of that place in Chrome (no screenshots, no logos):
   1 "Open the extensions page": the address `chrome://extensions`, button "Copy address", "Paste it into Chrome's address bar". (Chrome does not let us open it.)
   2 "Switch on Developer mode", top right; why: "Chrome needs this for extensions that don't come from its store."
   3 "Drag this folder onto the page": folder icon "Paper Writer for Chrome", button "Show in Finder".
   Bottom: quiet waiting line "Waiting for Chrome…". Plain privacy line: what it reads and when ("It reads the page only while the panel is open. Everything stays on
   this computer."). Side frames: connected ("Chrome is connected" + "Try it with this paper" + tip "Pin the icon") · Edge's pictures (`edge://extensions`, Developer
   mode at the left) · still waiting after a minute (what to check).
5. **21E Set up Search.** The same sheet for Search: 1 "Open Search's settings, then Extensions" · 2 "Click Load Unpacked" · 3 "Choose this folder": "Show in Finder",
   "Drag the folder into the window that opened, then click Load Extension".
6. **21F Onboarding — Bring your papers.** From that onboarding board: one more card "Save papers from your browser" in the same style, same height; connected state.
7. **21G Library — Two small links.** The empty library and the Add Paper sheet's footer, each with one quiet link "Save from your browser".
8. **21H Extension icon.** From the app icon `@_`: 128, 48, 32, 16 px, on light and dark browser toolbars; 16 px must be readable.

**Boards approved by the owner on 2026-12-28 (gate 2), with one change of words: "BibTeX" instead of "Entry"** everywhere the user reads it ("BibTeX and PDF found on
this page", "Saved without BibTeX", "with its PDF and BibTeX", "Already in your library. Its BibTeX was not changed."). The boards still show the old word. Icon: white tile as drawn. Row at y 24600, page "Full Design". PNGs: `/Users/juliusluckefahr/conductor/workspaces/paper-writer/bangalore/.context/14/design/<code>.png`,
side frames `-states`, `-left`, `-right`, `-sheet`; small icons `ext-16/32/48/128.svg`.
| Code | Title | Node | Slice |
|---|---|---|---|
| 21A | Browser — Saved | a3XUJ | panel |
| 21B | Browser — Panel states | a3XXO | panel |
| 21C | Settings — Save papers from your browser | a3YGF | app-ui |
| 21D | Set up Chrome (and Edge) | a3Z0K | app-ui |
| 21E | Set up Search | a3ZOB | app-ui |
| 21F | Onboarding — Bring your papers | a40BN | app-ui |
| 21G | Library — Two small links | a40ER | app-ui |
| 21H | Extension icon | a40TP | panel |

Words on Windows and Linux: "on this computer"; "Show in Finder" as elsewhere in the app. Keyboard focus rings are not drawn: use the app's.

## Slices
| Slice | Wave | Owns |
|---|---|---|
| `helper` | 1 | `crates/browser/src/host.rs` (+ `inbox.rs`, `protocol.rs` fixes), `crates/app/src/browser_helper.rs`, first lines of `crates/app/src/main.rs`, `SECURITY.md` |
| `intake` | 1 | `crates/library/src/import/**`, `crates/app/src/services/{import,browser_inbox}.rs`, one field in `state.rs`, one line in `lib.rs` setup |
| `connect` | 1 | `crates/browser/src/{connect,browsers,ids}.rs`, `crates/app/src/services/browser_connect.rs`, `crates/app/src/commands/browser.rs` |
| `reader` | 1 | `extension/**` except `extension/src/panel/**` and `extension/icons/**` |
| `panel` | 2 | `extension/src/panel/**`, `extension/icons/**`, `extension/panel.html` |
| `app-ui` | 2 | `ui/src/features/browser/**`, one line each in Settings › Library & PDFs, `BringYourPapers.tsx`, the empty library, `AddPaperSheet.tsx` footer; `fixtures/demo/src/states_browser.rs`; `ui/src/i18n/en` (own keys) |
| `packing` | 2 | `crates/app/tauri*.conf.json`, `crates/app/build.rs`, `scripts/**`, `.github/workflows/**`, `docs/user/**`, `site/**`, `CHANGELOG.md`, `ROADMAP.md`, uninstaller |

### helper (issue §2)
Outcome: the browser starts `paper-writer` as its helper and papers reach the inbox safely.
- `main.rs`: if the first argument is `chrome-extension://<accepted id>/`, run the helper and leave, **before** single instance, CLI parsing, logging to stdout,
  database and window. An unknown id: exit code ≠ 0, nothing written. Windows passes `--parent-window=…` as well; the program has no console there.
- Loop: 4-byte native-endian length + JSON, both ways. Limits: message size, text lengths, piece order, 200 MB PDF, `%PDF` check. Bad input → `error` answer or a
  clean end, never a panic, never a file outside `<data>/browser`. Ends when stdin closes; an unfinished PDF is deleted.
- `hello`: writes `seen/<browser>.json`; answers versions, whether the app runs, the projects of `state.json`. `save`, `undo`, `move`: write a request, then watch
  `results/<item>.json` and pass every change on; app not running → `waiting` at once. `show`: hands the request over and brings the app to the front, or starts it
  (`tw_core::process::launch_detached`; on the Mac `open` the bundle).
- Debug builds take the data folder from `TW_DEMO_DIR` if set; release builds never.
- Tests: framing, every limit, unknown caller, broken JSON, two helpers at once, quit in the middle, a run of the real binary with piped stdin/stdout.

### intake (issue §2)
Outcome: requests in the inbox become papers, exactly once.
- `services/browser_inbox.rs`: hold the "app is running" lock, write `state.json` when projects change (Typst **and** LaTeX, without archived and missing ones, last opened
  first), take what waited at the start, then watch the folder. One request at a time per item, in order. Runs after the first paint; demo worlds too.
- `save`: order of the entry: pasted BibTeX as it is; pasted DOI/title; DOI/arXiv from the page through our lookup; the page's own title, authors, year (marked "Check details");
  the PDF's text. The PDF of the browser first; if there is none, our free search as today. Reuse the existing pipeline, retry, `NEW` mark and progress events. New papers join
  "To Read". Offline: the entry from the page's data is not written; the item stays `waiting` and is retried like other imports.
- The same `item` again with a PDF or BibTeX → the same paper gets it. A paper that exists without a PDF gets the PDF (`outcome: pdf-added`); with a PDF → `already-there`, nothing
  is replaced. One function in `library` adds a PDF to a paper; the background download in `services/import.rs` uses it too. If the PDF's own DOI is a different one than the entry's:
  don't join, make it its own paper and say so in `message`.
- `undo` removes what this item added (whole paper, or only the PDF if the paper was there before). `move` puts the paper into another project (add there, remove here; if it exists there: `already-there`).
  `show` emits `BrowserShowPaper` and brings the window to the front.
- Write `results/<item>.json` after each step, delete old results after 7 days, leftovers in `staging` after a day. A crash between import and result must not make a second paper.
- Tests with the mock server the import tests use: every order above, both orders of PDF and BibTeX, app closed, crash in the middle, unknown project, undo, move, a LaTeX project.

### connect (issue §4)
Outcome: the app knows the browsers on this computer and can connect them.
- One table of browsers (`browsers.rs`): id, name, how to find it installed, where the registration goes per system, address of the extensions page. Chrome, Edge; Search only on the Mac: its
  registration goes to `~/Library/Application Support/Chromium/NativeMessagingHosts/` (Search reads that folder), and it needs the id made from the real path of the extension folder.
- `browser_connect`: put the extension into `<data>/browser/extension/Paper Writer for <browser>/` (one folder per browser, so ids and names are clear), write the registration atomically
  (Windows: file + `HKCU` key). `browser_disconnect`: remove both. Nothing is written before the click.
- Every start of the app: for connected browsers only, refresh the program path (app moved, updated, renamed AppImage: use `$APPIMAGE`) and replace the extension folder if its version differs. Never from
  the disk image or a translocated path: say `move-app-first`.
- State per browser from the registration + `seen/<browser>.json`: `not-connected`, `waiting` (registered, no hello yet), `connected`, `silent` (no hello for 14 days, or registered and the last hello is older than the
  last folder change by more than 14 days). Watch `seen/` and send `BrowserChanged`.
- The extension's files come from the app's resources; in dev from `extension/dist` (or `TW_EXTENSION_DIR`). Missing → clear error.
- `browser_try` opens an arXiv page in that browser; `browser_copy_address` copies the address; `browser_show_folder` reveals the folder.
- Every root is a parameter; tests on all three systems' layouts (`cfg` only at the seam, layout functions testable everywhere).

### reader (issue §3)
Outcome: the extension's brain, without its look. `extension/`: Manifest V3, TypeScript, Vite + Vitest + ESLint in the versions of `ui/`, own `package.json` and lockfile, output `extension/dist`.
- `manifest.json` from a small script: version = app version, fixed `key`, permissions `activeTab`, `scripting`, `sidePanel`, `storage`, `nativeMessaging`, `host_permissions` for `http` and `https`, shortcut for the
  action, minimum Chrome version. `background.ts`: click → open panel + "save this tab".
- `page.ts` (runs in the page): `citation_*`, Dublin Core, JSON-LD, address, `doi.org` links; PDF address from the tag, the `/doi/…` platform rule, the IEEE rule. A tab that is a PDF.
- `join.ts`: does this PDF belong to the paper just looked at? Same PII/DOI/arXiv id in the address, the page's own PDF link, `openerTabId`, `referrer`. The last paper survives a closed panel (`storage.session`).
- `pdf.ts`: open PDF: its own tab first, then the panel; else the panel first, then the page. Only a real `%PDF`. 200 MB limit.
- `client.ts`: the port: numbered messages, repeated `hello`, 256 KB pieces, reconnect, clear errors. A newer extension version in `hello` → `chrome.runtime.reload()` once (never in a loop).
- `session.ts`: implements `PanelActions`, holds `PanelState`: follow tabs (`onActivated`, `onUpdated`), save on click, save button, add a joined PDF by itself if its paper is saved, drop, paste, undo, move, show, page still loading.
- A plain test panel is enough to run it. Tests: page reading on ≥ 12 small HTML pages in the shapes of the publishers named in the issue §1, joining, client against a fake port, session flows.
  `extension/e2e/run.mjs`: from `scenario.mjs`, real Chrome with a throwaway profile, **local pages only**, with a small fake helper.

### panel (issue §3, boards 21A, 21B, 21H)
Outcome: the panel looks like the boards and works fully by keyboard and screen reader (`aria-live` for saving and saved; focus never lost when the page changes). Plain TypeScript + CSS with the app's tokens
(copied by the build from `ui/src/design`, not by hand). Every state of 21B from a fixture `PanelState`: `extension/dev/states.html` shows all; pictures of each state go to `.context/screens/14/`.

### app-ui (issue §4, boards 21C to 21G)
Outcome: the app's side as designed. `ui/src/features/browser/` has the section, the sheet and a card; the shared places get one line each. Deep links for every board and side state, states seeded by `tw-demo`. The sheet turns to
"connected" by itself through `BrowserChanged`. `BrowserShowPaper` opens the paper in the Library. Words with `{ mac, windows, linux }` forms where they differ. Works in the smallest window.

### packing (issue §5, §6)
Outcome: the extension is inside every package and checked on every change. Build it before the app bundle on all systems, version from the app, resources for Mac, Windows and all Linux packages (keep the size limits; the AppImage has 0.1 MB left:
measure, say it if it does not fit). CI: extension typecheck, test, lint, build; helper test on all systems. Windows uninstaller removes our registry keys and files; `.deb`/`.rpm`: a leftover file does no harm, document it. User
guide "Save papers from your browser" with "Which websites work?", privacy text (guide and website), changelog, roadmap. Push once with `[installer] [packages]` at the end.

## Waves
1. `helper`, `intake`, `connect`, `reader` (while the design is drawn).
2. After the owner approves the boards: `panel`, `app-ui`, `packing`.
3. Orchestrator: merge, `/code-review high`, all checks, a real run in Chrome (throwaway profile) and in a hidden Search copy.
