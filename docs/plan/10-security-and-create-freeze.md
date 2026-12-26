# Issue 10: Security alerts and the frozen app after creating a project

> Read `00-overview.md` first. Starts from `main` at v0.9.0. Added 2026-12-25 (owner). Numbered 10 because Issues 8
> (Windows) and 9 (Linux) are planned; it lands **before** both. No new or changed screens, so no Paper work.

## Goal (plain words)
- After creating a project, the app is usable at once. No restart.
- GitHub shows **0 open** Dependabot alerts (27 today) and **0 open** code scanning alerts (8 today), by fixing
  them, not by dismissing them.
- The app looks and behaves exactly as before.

## Owner decisions (2026-12-25, gate 1 passed)
| # | Decision | Why |
|---|---|---|
| S1 | **Tauri 2.12 → 2.13 in this issue.** | The only way to close the `glib` alert (#13). It also moves `wry`/`tao` (window and webview), so every screen is compared before and after (§6). |
| S2 | **`git2`, `rusqlite` and `quick-xml` too**, as the last slice, one commit each. | GitHub does not list them, but `deny.toml` ignores their advisories and fixed releases exist. `git2` 0.22 brings libgit2 2.0 and carries history and backup: highest risk. |
| S3 | **Everything stays on this branch: no push, no PR, no release.** | Order of merges: Windows (Issue 8) and Linux (Issue 9) first, then this branch, which also takes the alerts those two bring (§7). The version number is open. |
| S4 | The orchestrator runs on **Opus 5.6 high**, in every repo. | Changed in both copies of the `orchestrate-issue` skill. |

---

## 1. Bug: nothing is clickable after creating a project

### Cause (reproduced 2026-12-25)
1. Create closes the New Project sheet, which starts its exit animation (`spring.sheet`, 0.42 s).
2. With GitHub connected and backup on, `create()` in `NewProjectSheet.tsx` opens the "Back up this project" sheet
   as soon as the project list is refetched, usually inside those 0.42 s.
3. `Sheet.tsx` keeps a sheet in `sheetStack` while it is *mounted*, so the leaving sheet counts as "covered" by the
   new one and gets `move(sheet, { scale: 0.98, … })`. That interrupts the exit animation.
4. An interrupted animation's `finished` may never settle (noted in `design/motion/core.ts`). `createPresence`
   unmounts only when it settles, so the empty, invisible full-window layer (`.layer`, `pointer-events: auto`)
   stays and takes every click until a restart.

Evidence: a test with two sheets fails when the second opens during the first one's exit and passes otherwise.
Leaving exiting sheets out of the stack makes it pass (tried, then reverted). The owner's log fits: LaTeX project
created 20:46:32 UTC, backup started at once, app restarted 20:47:51.

The path does not depend on the engine: by the code, **Typst projects are affected too**. It was reported for LaTeX.
Not yet confirmed in the running app; that is an acceptance step below.

### Tasks
- [ ] `ui/src/components/Sheet.tsx`: a sheet leaves `sheetStack` when its exit starts (`presence.exiting()`), and the
      "covered" effect never animates an exiting sheet. Reopening during the exit puts it back.
- [ ] `ui/src/components/lib/presence.ts`: while exiting, the element gets `pointer-events: none`; reopening removes
      it. A leaving layer must never take clicks, whatever happens to its animation. This covers every overlay.
- [ ] Tests: the two-sheet case in `Sheet.test.tsx` (second sheet opens during the exit, then closes: no
      `[data-overlay-layer]` left); pointer events in `presence.test.tsx` (exit and reopen); the A10 nested-sheet
      behaviour (parent dims, then returns) stays covered.
- [ ] Test the real flow in the New Project tests: GitHub connected, backup on, Create, then "Later" → no layer left.
      Run it for LaTeX and Typst.

## 2. Dependabot: 27 alerts
"Resolves" = tried in a scratch copy on 2026-12-25; it says nothing yet about compiling or behaviour.

### Rust (11 alerts)
| Package | Alerts | Now → target | Notes |
|---|---|---|---|
| `zip` | #14–16, #18–23 (3 advisories × 3 manifests; critical, high, medium) | 2.6.1 → ≥ 9.0.5 | Resolves. Direct in `crates/app` and `crates/templates`. |
| `cookie` | #17 (medium) | 0.18.2 → ≥ 0.18.3 | Resolves, lockfile only. Comes in through Tauri. |
| `glib` | #13 (medium) | 0.18.5 → ≥ 0.20 | Resolves to 0.22.11 only when the whole Tauri family moves together (S1). |

- [ ] `zip`: adapt `services/overleaf.rs`, `services/export.rs` and `templates/src/import.rs` to the new API. Our code
      reads entry by entry and never calls `extract()`, but **Overleaf and template import do read zips from
      outside**. Keep every existing check: symlinks, absolute paths, `..`, entry count and size limits.
- [ ] Add a test per importer for a zip whose local header name differs from the central directory name (#14/#18/#21):
      it is refused, or only the checked name is written, and nothing lands outside the target folder.
- [ ] Tauri: move `tauri`, `tauri-build`, the plugins, `wry`, `tao` and the npm packages `@tauri-apps/api`/`cli`
      together. `tauri-specta` stays at `=2.0.0-rc.26` (it resolves). Regenerate bindings; explain any diff.

### npm `ui/` (6 alerts, all development only)
| Package | Alerts | Now → target | How |
|---|---|---|---|
| `vite` | #11 (critical) | 8.3.6 → ≥ 8.3.7 | Direct. |
| `cross-spawn` | #6 (critical), #9, #10 (high) | 7.0.6 → ≥ 7.1.1 | Inside eslint's range: lockfile update. |
| `minimatch` | #5, #7 (medium) | 10.2.6 → ≥ 11.0.8 | Newer eslint allows 11; override only what still pins 10. |

- [ ] Also `parse5` (→ ≥ 8.1.1) and `ws` (→ ≥ 8.23.0): GitHub does not list them for `ui/`, `pnpm audit` does.

### npm `site/` (10 alerts; build time of the website)
| Package | Alerts | Now → target | How |
|---|---|---|---|
| `domutils` | #24–29 (2 high, 4 medium) | 3.2.2 → ≥ 4.1.0 | Through astro → svgo → css-select: update, else override. |
| `css-what` | #1–3 (medium) | 7.0.0 → ≥ 8.1.0 | svgo asks for `^7`: override. |
| `parse5` | #4 (high) | 7.3.0 → ≥ 8.1.1 | `babel-plugin-jsx-dom-expressions` asks for `^7.1.2`: override. Version 8 is ESM only, so the build must prove it. |

- [ ] Prefer updating the parent. Where that is not enough, add an override in that folder's `pnpm-workspace.yaml`,
      scoped to the parent, with a comment saying why and when it can go.
- [ ] `.github/dependabot.yml`: add `/site`. It is missing, so the website never gets routine updates.

## 3. Code scanning: 8 alerts
| Alerts | Where | What CodeQL says | Fix |
|---|---|---|---|
| #5–8 (critical) | `services/import_tests.rs` 88, 167, 176, 186 | Hard-coded salt | False alarm: a test helper's parameter is *named* `salt` but only makes the PDF text unique. Rename it (`variant`). |
| #4 (high) | `ui/…/sync/ConflictSheet.tsx:44` | Incomplete tag removal | `prose()` removes `<label>` once; repeat until nothing changes. The result is shown as text, not HTML. |
| #3 (high) | `site/…/docs/markdown.ts:44` | Incomplete tag removal | `plainText()`: the same. |
| #1 (high) | `site/…/docs/markdown.ts:33` | Double unescaping | `decodeEntities()`: decode `&amp;` **last**, so `&amp;lt;` becomes `&lt;`, not `<`. |
| #2 (high) | `ui/…/ZoomValue.tsx:13` | Only the first `%` is replaced | `parsePercent()`: replace all. |

- [ ] A small test for each behaviour change (#1–4). Dismiss nothing.

## 4. Ignored Rust advisories (S2)
- [ ] After §2, remove the `zip` and `cookie` entries from `deny.toml` (0367, 0368, 0369, 0429, 0545, 0548, 0594).
- [ ] `rusqlite` 0.37 → 0.44 (0459). Resolves. Check that an existing 0.9.0 database opens and migrates.
- [ ] `git2` 0.20 → 0.22 (0183, 0184, 0706). Resolves. Check init, autosave, restore, push and a repository made by 0.9.0.
- [ ] `quick-xml` 0.38 → ≥ 0.41 in `crates/library` (0194, 0195). `citationberg` 0.7.0 (through Typst's `hayagriva`)
      still requires 0.38, so **both entries stay**, with that reason.
- [ ] `chrono` (0543, unmaintained) stays: there is no fixed release.
- [ ] Correct the comment above the list. It says none is reachable from untrusted input and that zip reads only our
      own exports; both importers read outside files.

## 5. Slices (disjoint files)
| Slice | Outcome | Owns | Needs |
|---|---|---|---|
| `freeze` | §1 | `Sheet.tsx`, `lib/presence.ts`, their tests, New Project tests | — |
| `npm` | §2 npm | `ui/` and `site/` `package.json`, lockfiles, `pnpm-workspace.yaml`; `dependabot.yml` | — |
| `codeql` | §3 | the five files in §3 and their tests | — |
| `rust` | §2 Rust, first task of §4 | `Cargo.toml`s, `Cargo.lock`, `deny.toml`, `overleaf.rs`, `export.rs`, `templates/src/import.rs`, bindings | — |
| `rust-extra` | rest of §4 | the same Cargo files, `crates/{store,library,vcs}` | `rust` merged |

`rust` needs newer `@tauri-apps/*` packages: `npm` makes that change, so only one slice touches the lockfiles.

## 6. Done when
- [x] Rust, UI and site checks pass, and `cargo deny check` passes with the shorter ignore list.
- [x] `pnpm audit` reports 0 in `ui/` and `site/`; the website builds.
- [x] Every deep-link snapshot matches the baseline from `main`; each difference is explained.
- [x] In the running app (demo world, account remembered): create a LaTeX and a Typst project with backup on, press "Later",
      then click the sidebar, editor and toolbar. No restart needed.
- [x] A release build starts, and update check, folder dialogs and Keychain sign-in still work (Tauri update).
- [x] `CHANGELOG.md`, Unreleased: the freeze under Fixed, the updates under Security.

## 7. Later, on this same branch (after Issues 8 and 9 are in `main`)
`main` with both (`ff1a8a5`) was merged here on 2026-12-26; results in `10-status.md`.
- [x] Merge `main`. Expect conflicts in `Cargo.toml`/`Cargo.lock`, `deny.toml`, `export.rs`, `overleaf.rs`.
- [x] Linux pins `gtk = "0.18"`, `cairo-rs = "0.18"` and `webkit2gtk = "=2.0.2"` to match Tauri 2.12; Tauri 2.13 links
      gtk 0.19 and webkit2gtk 3. Move the pins and the code that uses them (`--snapshot`, window buttons), else `glib`
      0.18 comes back with alert #13. Check the Windows pins (`webview2-com` 0.39, `windows` 0.62) the same way.
- [x] Read the alerts again and fix what Windows and Linux brought.
- [ ] Then PR, merge, and check: 0 open alerts on both GitHub pages (they only close after the merge and the next
      CodeQL run); Dependabot PRs #16, #23, #25, #26 closed as superseded, #28 rebased or closed.

## Not in this issue
Windows and Linux work, new features, and dependency updates without an advisory (typescript 6, `@types/node` 26,
solid-js).
