# Linux launch checklist (run once, with an agent)

Issue 9 ends with a reviewed branch and AppImage, `.deb` and `.rpm` packages built by CI. This list
takes it to a public Linux release. Run the steps in order. Stop and fix a step before moving on.
No tag or release is made by the agents; the owner does steps 3 to 5.

## 0 · Merge

- [ ] `platform-check.yml` with `[packages] [arm]` in the last commit message is green on `09/lead`:
      Linux clippy, tests, smoke, pictures and the packages job (x64 and arm64) pass.
- [ ] The package job proved install, `--smoke` under Xvfb, reinstall and uninstall in Ubuntu 24.04,
      Ubuntu 26.04, Debian 12 and Fedora containers; projects and settings stayed.
- [ ] Pull request into `main`, owner review, merge. The README then offers the Linux downloads, so do
      steps 1 to 4 soon after the merge.

## 1 · Linux machines

Everything below needs a real Linux desktop. VMs on the Mac work: UTM or Parallels with Ubuntu 24.04
(GNOME, Wayland) and Fedora KDE (or Kubuntu, X11), on arm64 or x64.

- [ ] Install each format from the release page: `.deb` on Ubuntu, `.rpm` on Fedora, AppImage on both.
- [ ] AppImage on Ubuntu 24.04/26.04: install `libfuse2t64` first; on 22.04 and Debian 12 `libfuse2`.
- [ ] Frame: window buttons follow GNOME (close only) and KDE (minimize, maximize, close), also with
      the layout on the left; drag, double-click, resize at every edge, tiling, Wayland and X11.
- [ ] Keys: `Ctrl+K`, `Ctrl+S`, `Alt+←`, app menu, `AltGr` characters on a German keyboard.
- [ ] Onboarding: Typst compiles at once (the engine is inside the package); install LaTeX, create a
      project, write, cite, export a PDF, make a milestone.
- [ ] GitHub sign-in with a keyring: token stays after a quit; see [Keyring on Linux](../user/linux-keyring.md).
      Without a keyring: quiet notice, session only, no token in a plain file, **Try again** saves it
      after installing GNOME Keyring or KWallet without signing in again.
- [ ] Safe graphics switch works and auto-detection logs its choice.
- [ ] Preview window and reload show the page inside the AppImage (the AppImage environment check).
- [ ] Note start times, scaling at 125 % and 150 %, and the package sizes (AppImage ≤ 100 MB, deb/rpm ≤ 20 MB).

## 2 · Components

- [ ] Publish a components release so `components.json` lists the Linux Typst engine and TeX Live packs
      for x86_64 and aarch64: `git tag components-<yyyy.m.n>` and push it, or run
      `release-components.yml` with `publish: true`. Approve the `release` environment.
- [ ] The Linux app already ships the Typst engine; TeX Live still downloads as a component.

## 3 · First test release

The updater reads `releases/latest`, so a test release is a normal release with an `-rc` version.
Signing uses the existing secrets in the `release` environment (`TAURI_SIGNING_PRIVATE_KEY` and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`); never add or print secrets.

- [ ] `cargo xtask release <version>-rc.1 --dry-run`, then `--push`. Approve the `release` environment
      for the Mac, Windows and Linux jobs.
- [ ] The draft holds the DMG and `.app.tar.gz`, the two Windows `-setup.exe`, and for Linux both
      architectures: AppImage (+ `.AppImage.tar.gz` and `.sig`), `.deb` (+ `.sig`) and `.rpm` (+ `.sig`),
      `latest.json` with `darwin-*`, `windows-*` and `linux-x86_64-*` / `linux-aarch64-*` entries
      (AppImage, deb, rpm), and `SHA256SUMS`.
- [ ] `gh attestation verify <file> --repo EdTechStack/paper-writer` passes for a Linux package.
- [ ] `desktop-file-validate` and `appstreamcli validate` pass on the installed desktop entry and
      AppStream file (also checked in CI).
- [ ] Publish the draft as latest. Install rc.1 on the Linux machines from the release page.

## 4 · Auto-update test

- [ ] Release `-rc.2`. On an installed rc.1, open **Settings › General › Check Now**; the row shows
      **Restart to Update** (or **Download** if `pkexec` is missing, which is the intended fallback).
- [ ] Type a sentence, click **Restart to Update** at once. On `.deb` and `.rpm` the system password
      prompt appears; the app closes, installs, and comes back as rc.2 with the sentence saved.
- [ ] Cancel the password prompt once. The app comes back as rc.1 quietly, with no error screen.
- [ ] The AppImage updates in place without a password and comes back as rc.2 with the sentence saved.
- [ ] After updating, open the Preview window and reload the page; both still show the page.
- [ ] Uninstall: `sudo apt remove paper-writer` / `sudo dnf remove paper-writer` / delete the AppImage.
      Projects in `~/Thesis` and settings in `~/.local/share/paper-writer` stay.
- [ ] The Mac and Windows apps update from rc.1 to rc.2 as before.

## 5 · Public release and announcement

- [ ] Release the real version, publish it, check the Linux download links and steps in the README.
- [ ] Website and `ROADMAP.md`: Linux moves from "coming" to a download button (AppImage, `.deb`,
      `.rpm`); the downloads row and platform switcher say available.
- [ ] Post in **Announcements**, and correct the pinned welcome and bug-report posts:

```markdown
# Paper Writer for Linux

Paper Writer now runs on Linux, on x64 and ARM64: Ubuntu 24.04 and later, Debian 12 and Fedora.
It is the same app as on the Mac and Windows, and a project moves between them through its GitHub
backup.

Download: https://github.com/EdTechStack/paper-writer/releases/latest

On Ubuntu and Debian use the `.deb` (recommended on Ubuntu); on Fedora the `.rpm`; or the AppImage
anywhere. The AppImage needs `libfuse2t64` on Ubuntu 24.04 and later (`libfuse2` on 22.04 and
Debian 12). Updates install in place with your password.

If sign-in is not remembered, install GNOME Keyring or KWallet; see the guide:
https://edtechstack.github.io/paper-writer/docs/linux-keyring/

Something looks wrong? **Help › Report a Bug…** fills in your version and system.
```
