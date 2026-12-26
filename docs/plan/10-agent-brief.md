# Issue 10 brief

Plan with causes, targets and alert numbers: `docs/plan/10-security-and-create-freeze.md` (read it first; "§" below means
that file). Lead branch: `sydney/latex-project-ui-freeze-and-security-alerts`. Profile: `.claude/orchestrate.md`.

## Goal
The app no longer freezes after creating a project, and every open Dependabot and CodeQL alert is fixed at its cause.
Nothing else changes: same look, same behaviour, same file formats.

## Shared rules
- **Local only.** Commit on your branch. Never `git push`, never a PR, never touch GitHub.
- Fix, don't silence: no dismissals, no CodeQL config, no new `deny.toml` ignores, no loosened version checks.
- Only the packages named in your slice move, plus what they need. No other updates, even if a tool suggests them.
- Lockfiles and manifests have one owner: npm files → `npm`; Cargo files and `deny.toml` → `rust`, later `rust-extra`.
- Existing safety checks (zip limits, symlinks, path checks, atomic writes) stay. A new API may change how they are
  written, never what they refuse.
- Never weaken, skip or delete a test to get green. A test that must change is named in the report with the reason.
- No visible change, so no Paper work.
- Tests failing in your worktree: check the same test on the lead branch before you blame your change, and say so.

## Slices
### freeze (wave 1) — §1
- Owns: `ui/src/components/Sheet.tsx`, `ui/src/components/lib/presence.ts`, `ui/src/components/__tests__/Sheet.test.tsx`,
  `ui/src/design/__tests__/presence.test.tsx`, `ui/src/features/projects/__tests__/*`.
- Start from the failing reproduction in `.context/sheet-stuck-repro.test.tsx` (it uses real animations and time). It must
  fail before the fix and pass after it.
- Accept: all §1 tasks; tests for reopening during the exit; A10 (parent sheet dims and returns) still tested.

### npm (wave 1) — §2 npm
- Owns: `ui/package.json`, `ui/pnpm-lock.yaml`, `ui/pnpm-workspace.yaml`, the same three in `site/`, `.github/dependabot.yml`,
  and config files in `ui/`/`site/` if an update needs it.
- Also moves `@tauri-apps/api` and `@tauri-apps/cli` to 2.13 (for `rust`).
- Vite: stay on 8.3.x (≥ 8.3.7). Overrides are scoped to the parent and commented.
- pnpm's minimum release age may refuse a fresh version: take an older fixed one before adding an exclude.
- Accept: `pnpm audit` = 0 in both; `pnpm install --frozen-lockfile` works in both; `ui`: typecheck, test, lint, build;
  `site`: check, test, build, `python3 scripts/check-docs-links.py`.

### codeql (wave 1) — §3
- Owns: `crates/app/src/services/import_tests.rs`, `ui/src/features/sync/ConflictSheet.tsx`, `ui/src/components/ZoomValue.tsx`,
  `site/src/components/docs/markdown.ts`, and their tests.
- Accept: each rule's pattern is gone (say per alert why CodeQL no longer matches), a test per behaviour change,
  `cargo test -p app import`, `ui` and `site` tests.

### rust (wave 1) — §2 Rust, first task of §4
- Owns: root and crate `Cargo.toml`, `Cargo.lock`, `deny.toml`, `crates/app/src/services/{overleaf,overleaf_tests,export,export_tests}.rs`,
  `crates/templates/src/import.rs`, `ui/src/ipc/bindings.ts` (generated only), and app code that Tauri 2.13 forces to change.
- Order, one commit each: `zip` + importer tests, `cookie`, Tauri family, `deny.toml`.
- Accept: `cargo tree --target all -i glib` ≥ 0.20, `zip` ≥ 9.0.5 only once; clippy and tests for the workspace;
  `cargo deny check`; bindings unchanged or explained; `03A` and `00B` snapshots render.

### rust-extra (wave 2, needs `rust`) — rest of §4
- Owns: the same Cargo files, `crates/{store,library,vcs}/**`, and callers that the new APIs force to change.
- Order, one commit each: `quick-xml`, `rusqlite`, `git2`, `deny.toml` comment and entries.
- Data safety: a database and a repository written by 0.9.0 must open and keep working. Make both with the lead
  branch's old code first, keep them as small fixtures or build them in the test, and prove it with tests.
- Accept: as `rust`, plus the store, library and vcs suites and the backup push/restore tests.

## Review (orchestrator)
Snapshots of every deep link before (from `main`) and after; `/code-review high`; full checks; the freeze flow in the
running app; release build starts.
