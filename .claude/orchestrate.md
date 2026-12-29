# Orchestration profile: Paper Writer

Repo facts for `/orchestrate-issue`. The orchestrator, the design agent and every worker read this.
Commands, layout and snapshot basics are in `CLAUDE.md`.

## Plan
Plan files: `docs/plan`. Overview: `docs/plan/00-overview.md`. Issues are the files `docs/plan/<id>-*.md`.

## Contracts
IPC types + stub commands registered in `specta_builder()`, then `cargo bindings`; crate API stubs; UI registry
seams. Backend slices come before the UI slices that need them. Demo data is seeded in the backend (`tw-demo`).

## Env
```sh
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
export CARGO_TARGET_DIR=<abs lead worktree>/target   # one shared target for all slices (disk is tight)
export TW_COMPONENTS_MANIFEST=file://<abs lead worktree>/components/dist/dev-manifest.json   # run components/build-dev.sh there first
export TW_DEV_PORT=${PORT:-} TW_DEMO_DIR=/tmp/tw-demo-$ISSUE-${SLICE:-}
export WORK_PROCS="paper-writ"
# LaTeX work: export TW_TEX_ROOT=<dev TinyTeX, see docs/plan/06-status.md>
```
The shared target can pass 100 GB. Before a big run, prune `$CARGO_TARGET_DIR/debug/incremental` dirs older than
2 h (`find … -mmin +120`).

Windows cross checks from the Mac (Issue 8; `brew install llvm lld ninja`, `cargo install cargo-xwin`, both
`*-pc-windows-msvc` targets): add `export PATH="/opt/homebrew/opt/llvm/bin:$PATH" XWIN_ACCEPT_LICENSE=1`.

## Worktree setup
`pnpm -C ui install`, then `scripts/fetch-pdfium.sh`.

## Workers
- Never `cargo clean`, never a private `CARGO_TARGET_DIR`. Builds may wait on the shared lock. Bogus "missing field"
  from a workspace crate = stale artifact → `touch` that crate's sources.
- Snapshots: run `timeout 120 scripts/dev.sh --screen <code> --snapshot .context/screens/<issue>/<code>.png < /dev/null`
  directly; never pipe `snap.sh` into grep. Use a fresh `TW_DEMO_DIR` per screen (app start autosaves the demo tree).
- Demo data is seeded in the backend, never hard-coded in the UI. Every change gets a test (Rust or vitest).
  No TODOs (`// LATER(issue-N): …` only).
- Before finishing: `cargo fmt --all`; `cargo clippy -p <crates you touched> --all-targets -- -D warnings`; tests of
  touched crates (`--no-fail-fast`; PDFium timeouts in the shared target are not your bug, say so);
  `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`; `cargo bindings` if IPC types changed; snapshots of
  your deep links look like the artboards.

## Review
Logic in domain crates, thin `commands/*`, no hand-edited `ui/src/ipc/bindings.ts`.

## Checks
The Rust and UI checks from `CLAUDE.md`, with `cargo test --workspace --no-fail-fast`, a fresh `TW_DEMO_DIR`, and a
fresh `CARGO_TARGET_DIR` for the full test run (about 12 min; avoids PDFium timeouts).

## Run
- For the owner: `TW_DEV_PORT=<port> TW_DEMO_DIR=$(mktemp -d) scripts/dev.sh --demo`. The window opened and the log shows no panic.
- Every deep link of the issue: snapshot with a fresh `TW_DEMO_DIR` per screen, or `scripts/screens.sh <codes>`.

## Design
- Paper file "Thesis App" (`fileId` `01M6KMWEXRH83MJCS6E719RBDK`). All boards are on page "Full Design" (the
  "Consistency pass" boards of Issues 5a–7 were moved there; Issue 8 row at y 18400).
- Tokens and motion: `docs/plan/00-overview.md` §7–§8. Keep the 1520×930 "Window" frame and the presentation
  background; export the "Window" child. Codes + titles like `05F History — Notes`.
- Owner taste: plain-language labels, files hidden from users, calm native macOS feel, restraint over decoration.

## Gotchas
- `scripts/vite.sh` reuses any Vite already on the port, even one from another worktree. A stale Vite fails dynamic
  imports ("Importing a module script failed", every deep link shows Home): restart it before a full sweep.
- `cargo run` from many worktrees on the shared target rebuilds `app_lib` per worktree, so snapshots time out on the
  lock. With no Rust change: build once, copy `$CARGO_TARGET_DIR/debug/paper-writer` to `.context/<id>/bin/`, start
  `scripts/vite.sh` per worktree and run the copy directly (`TW_DEV_PORT` picks the Vite).
- DSSIM ≤ 0.02 is reachable only for simple screens. Text-heavy ones stay at 0.1–0.5 even when right: judge side by side.
- For a motion-only issue an interactive gate (Motion Lab) replaced Paper and worked.
- Vite pictures don't show release faults (CSP). Also run `cargo xtask snap --bundled` before the review ends.
- Tests with `TW_ENGINE_BIN` or `TW_TEX_ROOT` are skipped or thin without them. Set both once per issue, and compare
  failures with `main` before you blame the branch.
- Snapshots stop waiting after 8 s and shoot anyway: an empty picture can be a slow disk. Repeat it before you debug.
- A Tauri permission can look granted and still do nothing (`opener:allow-open-url` needs addresses). Click one web link in
  a real package before a release; the UI only logs the refusal to the console.
- CI caches need the architecture in the key (`runner.arch`): `runner.os` is `Linux` for x64 and ARM.
- A test that waits for "the next build" can catch one that a file event started. Wait for the rev of your own change.
- Linux: the box is `scripts/linux.sh`, real updates are `scripts/linux/{build-update-packages,test-update}.sh` (`CLAUDE.md`).
- libgit2 2.0 refreshes the index on every status read. Set `update_index(false)` on reads.
- Focus rings differ between parallel snapshot runs (only one window has focus): repeat such a screen alone.
- One target folder per slice (`cp -Rc target .context/tmp/target-<slice>`, then `touch` the worktree's Rust sources): a shared one
  mixes the crates of different worktrees. Touch the lead's sources after a merge too. Delete the clone and the worktree when the
  slice is merged; each clone grows to over 10 GB of its own.
- `sup.py` lives 2 h at most as a background command and the model service can fail for hours: read the worker's log time after
  every wake-up, not only the event.
- Finished workers can leave their Vite server running; it blocks removing the worktree. Stop only your own.
- Tauri command arguments must not be reserved words in JavaScript (`package`): the generated bindings break.
- To test a real update, build with `tauri build --config` and an own `identifier` + lower `version`, copy the app away and
  start it with a temporary `HOME` that has the migration marker (`migrate_legacy.rs`), else it moves Keychain items.
- One shared `target/` for many worktrees mixes their artifacts (foreign binary, odd test builds). Give the lead and every
  worker an own one: `cp -cR <lead target> <worktree>/.context/target`, deleted after the merge. Watch the disk.
- Snapshots: start Vite first and outside any pipe, warm it with one screen, then run two at a time. `--fresh` unpacks TeX
  again (≈600 MB and up to a minute per demo folder): use it once per folder and delete `/tmp/tw-demo-*` afterwards.
- A test that fails in every full run but passes alone is not "flaky" until you know why. Issue 12's was real.
- Long runs on a laptop: check `pmset -g batt` before heavy steps and commit before the battery is low.
