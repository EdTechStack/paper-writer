## What and why

<!-- One or two sentences. Link the issue or Discussion. -->

## Screenshots

<!-- For UI changes: before/after or a snapshot. Delete this section otherwise. -->

## Checks run

- [ ] `cargo fmt --all`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] Tests of the touched crates
- [ ] `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint` (UI changes)
- [ ] `cargo bindings` after an IPC type change
- [ ] Snapshots for a deep-link screen

## Plan

- [ ] The relevant `docs/plan/` page is updated.
- [ ] No TODOs, secrets or personal paths are added.
- [ ] The change is licensed under `MIT OR Apache-2.0`.
