# Windows launch checklist (run once, with an agent)

Issue 8 ends with a reviewed branch and an installer built by CI. This list takes it to a public Windows release.
Run the steps in order. Stop and fix a step before moving on. Mac 0.9.0 ships first (`07-launch-checklist.md`).

## 0 · Merge

- [ ] Mac 0.9.0 is published, `main` is merged into the Issue 8 branch, and all checks are green there:
      `ci.yml` and `platform-check.yml` with `[screens] [installer] [arm]` in the last commit message.
- [ ] Pull request into `main`, owner review, merge. The README then offers a Windows download, so do steps 1 to 4 soon
      after the merge.

## 1 · A Windows PC

Everything below needs a real Windows 11. A VM on the Mac works: UTM or Parallels with Windows 11 ARM.

- [ ] Download the `installer-windows-x64` artifact of the last `platform-check` run and install it like a user.
      SmartScreen shows **Windows protected your PC**: **More info**, **Run anyway**.
- [ ] Frame: drag the window by the toolbar, double-click it, hover the maximize button (Snap Layouts), snap with
      Win+←/→, resize at all edges, drag between two monitors with different scaling.
- [ ] Keys: `Ctrl+K`, `Ctrl+S`, `Alt+←`, `F10` for the menu, `Ctrl+W` closes a small window, `AltGr` characters
      (`@ { [ ] } \ ~`) on a German keyboard type into the editor.
- [ ] Onboarding: install Typst, then LaTeX. Create a project, write, cite, export a PDF, make a milestone, connect
      GitHub (the browser opens, the token is in the Credential Manager), back up.
- [ ] Clone that project on the Mac, change it, back up, pull it on Windows. History shows no changed line endings.
- [ ] Fonts and icons look right at 100 %, 125 %, 150 % and 200 % scaling.
- [ ] Note the times: cold start, first preview, keystroke to preview (budgets: `08-windows.md` §7).

## 2 · Components

- [ ] Release the components again so that the Windows engines and the fixed Mac TeX pack are in the manifest:
      `git tag components-<yyyy.m.n>` and push it. Approve the `release` environment.
- [ ] `components.json` lists the engine for `win-x64` and `win-arm64`, and one Windows TeX pack.

## 3 · First test release

The updater reads `releases/latest`, so a test release is a normal release with an `-rc` version.

- [ ] `cargo xtask release <version>-rc.1 --dry-run`, then `--push`. Approve the `release` environment for each job.
- [ ] The draft holds the DMG, the `.app.tar.gz`, two `-setup.exe` with `.sig` (x64, arm64), the two
      `PaperWriter-windows-*.exe` copies, `latest.json` with four platforms and `SHA256SUMS`.
- [ ] `gh attestation verify PaperWriter_<version>_x64-setup.exe --repo EdTechStack/paper-writer` passes.
- [ ] Publish it as latest. Install it on the Windows PC from the release page.

## 4 · Auto-update test

- [ ] Release `-rc.2`. The installed rc.1 finds it (**Settings › General › Check Now**) and shows **Restart to Update**.
- [ ] Type a sentence, click **Restart to Update** at once. The app closes, installs without questions, and comes back
      as rc.2 with the sentence saved.
- [ ] The Mac app updates from rc.1 to rc.2 as well.
- [ ] Uninstall from **Settings › Apps**: projects in `Thesis` stay; the checkbox removes the application data.

## 5 · Code signing (SignPath Foundation, free for open source)

Terms: https://signpath.org/terms.html. SignPath asks for a project that is already released, so apply after step 3.

- [ ] Every member of the GitHub organization uses two-factor authentication.
- [ ] README and website get a section **Code signing policy** with the text below.
- [ ] Send the application at https://signpath.org/apply with the text below.
- [ ] After approval, in SignPath: project `paper-writer`, signing policy `release-signing`, GitHub as trusted build
      system, artifact configuration = a zip with one `*-setup.exe`, product name `Paper Writer`.
- [ ] In the GitHub environment `release`: secret `SIGNPATH_API_TOKEN`, variable `SIGNPATH_ORGANIZATION_ID`. The Windows
      job of `release-app.yml` signs from then on; every release waits for your approval in SignPath.
- [ ] Remove the SmartScreen steps from README, release notes and guide once Windows trusts the certificate.

Code signing policy (README and website):

```markdown
## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

- Committers and reviewers: [EdTechStack members](https://github.com/orgs/EdTechStack/people)
- Approvers: [EdTechStack owners](https://github.com/orgs/EdTechStack/people?query=role%3Aowner)

Privacy: this program will not transfer any information to other networked systems unless specifically requested by the
user. The connections it makes are listed under [Privacy](#privacy).
```

Check the privacy sentence against the terms before publishing: the daily update check is on by default and can be
turned off in Settings.

Application text:

```text
Project: Paper Writer
Repository: https://github.com/EdTechStack/paper-writer
License: MIT OR Apache-2.0
Website: https://edtechstack.github.io/paper-writer/

Paper Writer is a free desktop app for students who write a thesis or paper in Typst or LaTeX. It has a live preview, a
research library with notes and highlights, citations, version history and an optional backup to the user's own GitHub
repository. There is no paid tier, no account and no telemetry.

We would like to sign the Windows installers (NSIS, x64 and ARM64). They are built only by GitHub Actions from a
protected version tag in the public repository (.github/workflows/release-app.yml), with pinned actions and a build
provenance attestation. A maintainer approves every release. The installer works per user, needs no administrator
rights, changes no system settings and has an uninstaller that keeps the user's documents.

Most of our users are students on their own laptops. An unsigned installer shows a SmartScreen warning that many of them
rightly do not want to skip.
```

## 6 · Public release and announcement

- [ ] Release the real version, publish it, check the download links in the README.
- [ ] Website and `ROADMAP.md`: Windows moves from "coming" to a download button.
- [ ] Post in **Announcements**, and correct the pinned welcome and bug-report posts (they say macOS only):

```markdown
# Paper Writer for Windows

Paper Writer now runs on Windows 11, on x64 and ARM64. It is the same app as on the Mac, and a project moves between
both through its GitHub backup.

Download: https://github.com/EdTechStack/paper-writer/releases/latest

Windows asks once before it runs the installer: **More info**, then **Run anyway**. The installer needs no
administrator rights.

Something looks wrong? **Help › Report a Bug…** fills in your version and system.
```
