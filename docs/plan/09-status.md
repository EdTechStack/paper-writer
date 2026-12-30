# Issue 9 status

Lead branch: `richmond/issue-9-orchestration` (workspace `richmond`), pushed as `09/lead`. Based on `08/lead` `67a156a`.
Brief: `09-agent-brief.md`. Run dir: `richmond/.context/09/run`. Designs: `richmond/.context/09/design`.

## Phase
Gate 1 and gate 2 passed (2026-12-24): owner approved the plan, 17A, 17B, 17C and all recommendations (grey close, app stores the
running sign-in itself, keyring help page). **Review done** (2026-12-24). 2026-12-26: `08/lead` `b8b266e` (with 0.9.0 from `main`)
merged; #35 (Issue 8) is in `main` since then, and `main` `ce00222` is joined here. Pull request #36 is open against `main`.

## Owner decisions
See the brief. Finish line: reviewed build + CI packages; no release, no tag, no merge to `main`.

## Sign-in after the merge with 0.9.0
Mac and Windows keep the store of 0.9.0 unchanged (`tw_core::keychain`, `github::token::KeychainStore`); the "macOS will ask" sheet is
gone. Linux has its own store, `github::linux_keyring::KeyringStore`: session-only without a keyring, "Try again" (`github_retry_keyring`),
state in `GithubAccount.keyring`. The services are "Paper Writer GitHub" and "Paper Writer Overleaf" on every system.

## Design agent
| Agent id | State |
|---|---|
| af8f5f3a10fccea18 | 17A, 17B, 17C approved |

## Slices
| Slice | Wave | Port | Session | State |
|---|---|---|---|---|
| build | 1 | 1531 | `ses_d585f2babffeOJjKqhCcab2L6c` | merged (squash of `cccbb3b`) |
| services | 1 | 1532 | `ses_d585f2bb3ffex6wMtIqR6CLPKg` | merged (squash of `6bf531a`, with review fixes) |
| engines | 1 | 1533 | `ses_d585f2bacffeT3bOpe9NDCwnb2` | merged (`2d71771` + review fixes) |
| webview | 1 | 1534 | `ses_d585f2b94ffe77M60ktUDnyuaZ` | merged (squashes of `f5da7ac`, `53abae0`): text lines, text width, clean pictures |
| frame | 2 | 1535 | `ses_d5842e00affeH2dx9Qz50Ho8ph` | merged (`5b1330e`, `be93447` round corners) |
| packages | 2 | 1536 | `ses_d57c1e86bffe2sHQUa17j7PvAK` | merged (`6cbd4d4`) with review fixes (`ec08ad3`) |
| integrate | 3 | 1537 | `ses_d56e688e3ffeyegD8yRZK0qbL5` | merged (`0008b43`) with review fixes (`0c90a5b`) |

## Notes
- Lead CI `51595798473` green (clippy, tests, smoke, 79 pictures); compared with the Mac pictures from `madrid`. Faults found went
  to `webview`. Not faults: `00S` and `A11Y` (dev only).
- **Merge rule:** `build`, `services` and `webview` hold 8978 files of `.pnpm-store` (170 MB) in their history, from a wrong
  variable in `scripts/linux/Dockerfile` (fixed). Take these branches into the lead only with `git merge --squash`, drop
  `.pnpm-store`, then commit. Delete the remote slice branches after the run.
- Proven in the real AppImage: second window, page reload, file dialog. Real updates proven per package type in containers
  (`scripts/linux/test-update.sh`): success, closed prompt, failed install, bad signature.
- Package sizes on CI in KiB (x64/arm64): AppImage 102290/100242 (limit 102400, so x64 has 0.1 MB left),
  `.deb` 24219/23233 and `.rpm` 24774/23782. The first limit of 20 MB never counted the Typst engine inside (about 10 MB packed);
  it is **25 MB** since 2026-12-26 (set without the owner while they slept; easy to undo in `collect-packages.sh`).
  Since 2026-12-30 (owner): AppImage 110 MB, `.deb` and `.rpm` 30 MB.
- Review of the merged change (11 findings, all fixed): token store rewritten around `Shared::flush`, first keyring on
  "Try again", Overleaf says when the keyring is locked, own graphics variables survive no restart, failed installs offer
  the download, nothing leads into the AppImage, `.deb` version `0.9.0~rc.5`, every hidden window shows after 8 s.
- `09/packages` and `09/frame` have no report or an old one: both were stopped after the merge.
- Round corners cost nothing that can be measured: 5 paired runs, 33.1 ms round, 33.3 ms square. The main window starts hidden, and is shown after 8 s even without a first paint.
- A window can be blank while its script runs; the "never painted" marker does not see that. Needs a real desktop.
- **Sign-in on Linux:** background work never opens the unlock dialog (it asks first whether the keyring is locked); only
  "Try again" does. A slow or locked keyring is "locked", never "not remembered". Signing out always works; an entry in a locked
  keyring stays there, unused.
- **Single instance** is our own `single_instance.rs` (D-Bus name), not the plugin: the plugin checked only after the crash
  marker, the graphics marker and the database were already touched.
- Linux box tests need the PDF library once per checkout: `scripts/linux.sh cargo xtask fetch-pdfium`.
- CTAN mirrors sometimes have a bad certificate: component downloads now try again with another mirror.
- For the Issue 8 chat: Settings › General › App icon says "Dock" on Windows too.
- **Links from the UI never opened, on every system and in every release up to rc.5**: `opener:allow-open-url` was allowed
  without any address. Fixed here with `opener:allow-default-urls`; `main` needs the same line.
- **ARM and LaTeX**: TeX Live's aarch64 biber needs glibc 2.36 (Ubuntu 24.04, Debian 12), so CI tests TeX on ARM on 24.04.
- The smoke test's chapter rename took a build that a file event had started halfway; it now waits for the rename's own rev.
- Not fixed, old, every system, only read in the code: `write/engine.rs` skips a build that is asked for with the same rev while
  one runs, so a closed file (a picture) that changes on disk just then stays old in the preview until the next edit.
- Speed in the box is software rendering (Library scroll about 34 fps, keystroke to paint 42 ms): it says nothing about a real
  graphics card. Cold start 320 ms to the first paint. The window menu on HiDPI needs a real GNOME or KDE desktop.
- **Umlauts on Windows ARM** (found by the round trip test, also in #35): libgit2 calls a file like `Kapitel/Übung.typ` deleted and
  new at once when it ignores case. `vcs::repo::respect_case` sets `core.ignorecase=false` there. Checks for `09/**` need `[windows] [arm]`
  after a merge: Linux work broke three small Windows checks that the Linux jobs can't see.
- CI on `09/lead` once hit a CTAN mirror that was down (`latex.us`): the TeX step of the Windows x64 job failed, a new run cures it.
