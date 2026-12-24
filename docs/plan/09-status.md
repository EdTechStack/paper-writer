# Issue 9 status

Lead branch: `richmond/issue-9-orchestration` (workspace `richmond`), pushed as `09/lead`. Based on `08/lead` `67a156a`.
Brief: `09-agent-brief.md`. Run dir: `richmond/.context/09/run`. Designs: `richmond/.context/09/design`.

## Phase
Gate 1 passed (2026-12-24): owner said "go" to all recommendations. Gate 2 passed (2026-12-24): owner approved 17A, 17B, 17C and all recommendations (grey close, app stores the running
sign-in itself, keyring help page). All slices except `integrate` are merged.

## Owner decisions
See the brief. Finish line: reviewed build + CI packages; no release, no tag, no merge to `main`.

## Pulled in from `main`
`main` `59d7a62` (0.9.0-rc.5: Mac 0.9.0 fixes and the new Keychain sign-in store, #31) is merged directly. The "macOS will
ask" step is limited to the Mac here; the Issue 8 branch needs the same when it merges `main`.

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
| integrate | 3 | 1537 | `ses_d56e688e3ffeyegD8yRZK0qbL5` | running since 2026-12-24 18:40; task in `.context/09/run/prompts/integrate.md` |

## Notes
- Lead CI `51595798473` green (clippy, tests, smoke, 79 pictures); compared with the Mac pictures from `madrid`. Faults found went
  to `webview`. Not faults: `00S` and `A11Y` (dev only).
- **Merge rule:** `build`, `services` and `webview` hold 8978 files of `.pnpm-store` (170 MB) in their history, from a wrong
  variable in `scripts/linux/Dockerfile` (fixed). Take these branches into the lead only with `git merge --squash`, drop
  `.pnpm-store`, then commit. Delete the remote slice branches after the run.
- For `integrate`: test in a real AppImage that a second window (Preview) and a reloaded page still work after
  `scrub_appimage_env()`; and one real update per package type, with a throwaway key.
- Package sizes on CI (x64/arm64): AppImage 107/105 MB before the stronger packing (limit 100; expected 98/96 after),
  `.deb` 23.6/22.7 and `.rpm` 24.2/23.2 (limit 20). The 20 MB never counted the Typst engine inside (about 10 MB packed):
  **owner decision open** (proposal: 25 MB). Until then the size step of the packages job is red; the tests after it still run.
- Review of the merged change (11 findings, all fixed): token store rewritten around `Shared::flush`, first keyring on
  "Try again", Overleaf says when the keyring is locked, own graphics variables survive no restart, failed installs offer
  the download, nothing leads into the AppImage, `.deb` version `0.9.0~rc.5`, every hidden window shows after 8 s.
- `09/packages` and `09/frame` have no report or an old one: both were stopped after the merge.
- Round corners: the middle of nine paired runs is 4–5 % slower than square (noisy box, limit 10 %). `integrate` measures once
  more on a quiet Mac. The main window starts hidden, and is shown after 8 s even without a first paint.
- A window can be blank while its script runs; the "never painted" marker does not see that. Needs a real desktop.
- **Sign-in on Linux:** background work never opens the unlock dialog (it asks first whether the keyring is locked); only
  "Try again" does. A slow or locked keyring is "locked", never "not remembered". Signing out always works; an entry in a locked
  keyring stays there, unused.
- **Single instance** is our own `single_instance.rs` (D-Bus name), not the plugin: the plugin checked only after the crash
  marker, the graphics marker and the database were already touched.
- Linux box tests need the PDF library once per checkout: `scripts/linux.sh cargo xtask fetch-pdfium`.
- CTAN mirrors sometimes have a bad certificate: component downloads now try again with another mirror.
- For the Issue 8 chat: Settings › General › App icon says "Dock" on Windows too.
