# Issue 10 status

Lead branch: `sydney/latex-project-ui-freeze-and-security-alerts` (workspace `sydney`). Brief: `docs/plan/10-agent-brief.md`.
Run dir: `sydney/.context/10/run`. Baseline snapshots of `main`: `sydney/.context/10/baseline`.

## Phase
Gate 1 passed (2026-12-25). No gate 2 (no visible change). Review done (2026-12-26), nothing pushed. Next: plan §7, after
Windows (Issue 8) and Linux (Issue 9) are in `main`.

## Slices
| Slice | Wave | State | Branch |
|---|---|---|---|
| freeze | 1 | merged (6a38db8) | `10/freeze` |
| npm | 1 | merged (d961481) | `10/npm` |
| codeql | 1 | merged (0456648) | `10/codeql` |
| rust | 1 | merged (b00b4f2) | `10/rust` |
| rust-extra | 2 | merged (4cf397e) | `10/rust-extra` |

## Owner decisions
See the plan. Most important: no push, no PR, no release. Windows and Linux merge first; this branch comes after and
also takes the alerts they bring.

## Review results (2026-12-26)
- **Freeze, real app:** New Project with backup, then "Later". Old app (v0.9.0): an empty sheet layer stays over the whole
  window and takes every click, for LaTeX and Typst. New app: sidebar, toolbar, editor and preview are free for both.
- **Alerts:** all 27 Dependabot ranges are fixed in the lockfiles. CodeQL run locally: JS default suite 4 → 0; for Rust
  only `hard-coded-cryptographic-value` was run, 4 → 0. GitHub closes the alerts only after the merge to `main`.
- **Rust:** clippy, fmt, `cargo deny` pass; 1008 tests passed, 1 failed: `rendered_latex_diff_of_the_seminar_paper` has a
  50 ms limit and took 63 ms under load; alone it passes 3 of 3.
- **UI:** typecheck and lint pass, 1003 tests pass. **Site:** check, tests, build, docs links pass. `pnpm audit`: 0 in both.
- **Screens:** 75 old/new pairs. Differences are compile times, blinking cursors, folder paths, window focus (gone when run
  one at a time) and the 05K toast (missing when the snapshot is late; the old app does it too).
- **Release build (arm64, own app id):** starts and renders; as version 0.8.0 it found, verified and installed the
  published 0.9.0. The folder dialog opens (debug build). Keychain round trip and an anonymous HTTPS fetch pass.
- **Review fixes (6fbc08f):** reading the git status no longer writes the index (new libgit2 default); a sheet reopened
  while closing keeps its place in the stack.

Not checked: sign-in and push with a real GitHub account, choosing a folder in the dialog, the universal (Intel) build.
Found, not part of this issue: `paper-writer --demo --smoke` fails on `main` too (citation key that the demo data no
longer has).
