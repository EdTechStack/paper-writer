# Contributing to Paper Writer

Thanks for helping. Paper Writer is a calm, native Mac, Windows and Linux app for writing a
thesis or paper in Typst or LaTeX. It is free and open source under
`MIT OR Apache-2.0`.

## Before you write code

- **Questions and ideas:** start in
  [Discussions](https://github.com/EdTechStack/paper-writer/discussions).
  Propose features under **Ideas** before opening a pull request.
- **Bugs:** open a [bug report](https://github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml).
- **Security:** never open a public issue. Use
  [private vulnerability reporting](https://github.com/EdTechStack/paper-writer/security/advisories/new).
- **Big changes:** open an issue or a Discussion first so we can agree on the
  shape. Small fixes can go straight to a pull request.

The project is planned in public in [`docs/plan/`](docs/plan/): every issue has
an overview, an agent brief and a status page. Paper designs live in Paper; the
plan docs and the code are the source of truth.

## Development setup (macOS)

Requirements: macOS 14 or later, Xcode command line tools, Rust (pinned in
`rust-toolchain.toml`), Node 24, pnpm 12, and `pdfium` fetched by a script.

```sh
source ~/.cargo/env
pnpm -C ui install
scripts/fetch-pdfium.sh
scripts/dev.sh --demo          # start the app with the fictional demo world
```

`scripts/dev.sh` starts Vite on `$TW_DEV_PORT` (default 1420) and runs the
Tauri app. Give each parallel worktree its own port.

| What | Command |
|---|---|
| Run app (demo world) | `scripts/dev.sh --demo` |
| Snapshot screens | `scripts/snap.sh 00B 00C 11A` |
| Regenerate IPC bindings | `cargo bindings` |
| Rust checks | `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` |
| UI checks | `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint` |

### Windows

Requirements: Windows 11, the Visual Studio C++ build tools, Rust, Node 24 and
pnpm 12. The scripts are written for `sh`; these commands work in PowerShell:

```powershell
pnpm -C ui install
cargo xtask fetch-pdfium
pnpm -C ui exec tauri dev -- -- --demo
```

No Windows PC? From a Mac, `cargo xwin clippy --workspace --all-targets --target
x86_64-pc-windows-msvc` checks the Windows code (`cargo install cargo-xwin`,
`brew install llvm`, and `cargo xtask fetch-pdfium --target win-x64` once), and
`VITE_TW_PLATFORM=windows scripts/snap.sh 00B` shows the Windows look. On branches
the workflow `platform-check.yml` runs the tests on a real Windows machine;
`[screens]`, `[installer]` and `[arm]` in the commit message add screenshots of
every screen, the installer test and ARM64.

### Linux

Requirements: Ubuntu 22.04 or later (or Debian 12+), Rust, Node 24, pnpm 12, and the system packages
in `scripts/linux/apt-build.txt` and `scripts/linux/apt-tools.txt`. `scripts/linux/install-deps.sh`
installs them on Ubuntu/Debian.

```sh
scripts/linux/install-deps.sh
pnpm -C ui install
cargo xtask fetch-pdfium
pnpm -C ui exec tauri dev -- -- --demo
```

On a Mac, `scripts/linux.sh <command>` runs the same commands in an Ubuntu 24.04 Docker box (target
folder, vendor, components, `node_modules` and `dist` are separate Docker volumes). Build the three
packages with:

```sh
./ui/node_modules/.bin/tauri build --bundles appimage,deb,rpm \
  --config crates/app/tauri.linux.package.conf.json
```

`scripts/linux/test-package.sh` installs the packages in Ubuntu, Debian and Fedora containers and
checks `--smoke`, reinstall and uninstall. The release workflow signs the updater artifacts; local
package builds need no signing key. On `09/**` branches, `platform-check.yml` builds the packages
with `[packages]` in the commit message (`[arm]` adds aarch64).

## Pull request checklist

- The change does one thing and has a clear title.
- Every behaviour change has a test (Rust or vitest).
- `cargo fmt --all`, clippy, the tests of the touched crates and the UI checks
  pass.
- Run `cargo bindings` if you changed an IPC type; never edit
  `ui/src/ipc/bindings.ts` by hand.
- UI changes include before/after screenshots or a snapshot.
- The relevant plan doc under `docs/plan/` is updated.
- No generated files, no secrets, no personal data.
- The pull request template is filled in.

No CLA and no DCO sign-off are required. By contributing you agree that your
contribution is licensed under the same `MIT OR Apache-2.0` terms.

## Add a university template

Templates are the most likely contribution. A template is a small Typst or
LaTeX project under `templates/` plus metadata. To propose one:

1. Open a **University template** Discussion with the university name, a link
   to the official template and its license.
2. Check that the license allows redistribution. Most university templates are
   MIT, LPPL or CC-BY; if a license forbids redistribution we cannot ship it.
3. If you can, open a pull request that adds the template with an
   `LICENSE-upstream.md` or `SOURCE.md` file naming the author, the source link
   and the license.
4. Keep university logos out unless the license explicitly allows them.

## Working with agents

Parts of Paper Writer are built with AI agents following the plan docs. Agent
instructions live in [`CLAUDE.md`](CLAUDE.md) and `.claude/skills/`. They are
public on purpose: they show how the project is made. By contributing you agree
to follow the same rules: one step at a time, tests first, no TODOs, no personal
paths or secrets.
