# Issue 7: Open Source & First Release (macOS)

> Read `00-overview.md` first. Requires Issue 6 (LaTeX) merged. This is the old Issue 5c ("App Icon, Release &
> Docs", split out of Issue 5 on 2026-11-23). Order decided 2026-12-05 (owner): **LaTeX → open source + release
> on macOS → Windows (Issue 8) → Linux (Issue 9)**. Windows and Linux later add their builds to the pipeline
> built here. The Liquid Glass icon is **dropped**; the owner will redesign the icon later (§1).
> Goal: the first public release. Anyone finds a professional open-source repository, downloads the Mac app from
> GitHub Releases, installs it with documented steps, gets auto-updates, and can ask questions, report bugs,
> suggest features and contribute.

## Owner decisions
Already decided (2026-11-23, still valid):
- **No Apple Developer ID.** macOS builds are ad-hoc signed (`codesign -s -`), not notarized. Users allow the app
  once in System Settings › Privacy & Security › **Open Anyway**; README and release notes show the steps with
  screenshots. Engine/TeX components are verified by minisign only.
- **The source repo goes public** and holds code **and** releases (app, `latest.json`, `components.json`, engine
  builds, TeX component, fonts, templates). No separate releases repo, no `RELEASES_TOKEN`.
- Free keys needed: Tauri updater key (`owner-setup.md` step 4) and minisign component key (step 3).

To confirm at gate 1 (recommendation first):
| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| R1 | License | **MIT OR Apache-2.0** (dual, the Rust ecosystem norm, same family as Typst's Apache-2.0). | Maximises use and contributions; universities can adopt it. Alternative **GPL-3.0** if forks must stay open source; **AGPL-3.0** is unusual for a desktop app. Fonts keep OFL, templates their own licenses. Must be decided before the repo is public (re-licensing later needs every contributor's consent). |
| R2 | Where the repo lives | **Transfer to the `EdTechStack` organization** (e.g. `EdTechStack/paper-writer`) before going public; GitHub redirects the old URL. | An organization looks professional, already owns the GitHub App, and allows co-maintainers later. Alternative: keep `Enderjado/Thesis-App`. |
| R3 | Product name | **Paper Writer** (chosen 2026-12-09 after the name check; search noise accepted). | Renaming after launch breaks links, bundle id and keychain entries. |
| R4 | Windows signing (used in Issue 8) | **Apply to the SignPath Foundation** free code-signing program for open-source projects right after the repo is public, so it is approved by the time Issue 8 ships. | Free; needs an OSI license and a public repo. Microsoft's Artifact Signing is not open to individuals in the EU (Dec 2026). |
| R5 | Contributions | Welcome via pull requests; **no CLA**, no required DCO sign-off. | Lowest barrier; a CLA only matters for future re-licensing. |
| R6 | Website | README + GitHub Discussions + a small **GitHub Pages** landing page (download button, screenshots, FAQ) from `docs/site/`. | A link to share with students; no hosting cost. Alternative: README only. |
| R7 | Donations | Off for launch (no `FUNDING.yml`); can be added any time. | Owner's choice. |

---

## 1. App icon: redesign later (not in this issue)
> **Superseded 2026-12-09 by Issue 6c (`06c-app-icon.md`)**, which ships the new `@_` icons, the picker and
> `cargo xtask icons`. Issue 7 only uses that command for the DMG art, README and social preview. The release job
> needs Xcode 26+ (`actool`). The items below are kept for history.
- [ ] **No Liquid Glass icon.** The owner wants to redesign the app icon at a later stage; the "App Icon: Liquid
      Glass" artboard is no longer the target. This issue ships the **current** icon.
- [ ] Make the icon a one-file swap for the future redesign: one source SVG (`crates/app/icons/src/icon-1024.svg`)
      → every format by one cross-platform command (`cargo xtask icons`, replacing the macOS-only
      `scripts/make-icons.sh` that uses `qlmanage`/`sips`/`iconutil`): `.icns` now; `.ico` and the Linux PNG/SVG
      set are added by Issues 8/9 in the same command; DMG artwork, README/social-preview images,
      `ui/public/brand/app-icon.svg`.
- [ ] `LATER(icon-redesign)` is the only marker allowed for icon work. The redesign gets its own small issue
      (Paper first, owner approval) whenever the owner is ready.

## 2. Release pipeline (macOS now, built for three platforms)
- [ ] `release-app.yml` on tag `v*`: a job **matrix** with one row today (macOS universal: aarch64 + x86_64,
      ad-hoc signed incl. the PDFium dylib, `codesign --force --deep -s -`, DMG). Issues 8/9 add Windows and
      Linux rows without restructuring. Tauri updater artifacts signed with the updater key; `latest.json`;
      a **draft** GitHub Release with notes from `CHANGELOG.md` incl. the macOS "Open Anyway" steps. The owner
      publishes the draft (one click).
- [ ] `release-components.yml` publishes to this repo (no `RELEASES_REPO`/`RELEASES_TOKEN` anymore): engine builds,
      TeX component, fonts, templates, dictionaries, `components.json` + `.minisig`, under their own tag series
      (`components-YYYY.MM.N`), so an app release never re-uploads 100+ MB of components.
- [ ] Every release asset gets `SHA256SUMS` and a GitHub build-provenance attestation
      (`actions/attest-build-provenance`), so users can verify downloads.
- [ ] Hardened runtime off (needs a Developer ID); entitlements minimal; **no** sandbox in v1 (Typst packages,
      TeX, Zotero DB and git need broad file access; reasoning in `docs/ARCHITECTURE.md`).
- [ ] Updater: check on launch after 3 s idle, then daily; Settings › General "Update available, v1.1 · Restart to
      update" + subtle dot on the sidebar gear; never interrupts writing. Verify that an ad-hoc signed app can
      replace itself (quarantine/translocation); document the result.
- [ ] Versioning: SemVer, `0.x` until the owner calls it 1.0. One command cuts a release: `cargo xtask release
      <version>` (bumps `Cargo.toml`/`tauri.conf.json`/`package.json`, moves CHANGELOG "Unreleased", tags,
      pushes; CI does the rest).
- [ ] DMG: background from the design's soft blue gradient, app + Applications alias, window 600×400; universal DMG ≤ 40 MB (owner, 2026-12-23; was 18 MB, set for one architecture)
      (overview §3.1) checked in CI.

## 3. A professional open-source repository
### 3.1 Before flipping to public (one-way door: do it carefully)
- [ ] **Secret scan of the full git history** (`gitleaks detect` over all commits) and all branches. Any real
      secret → rotate it first; rewrite history only if a secret cannot be rotated (owner decides).
- [ ] Privacy scrub of tracked files: personal home paths, personal email addresses, private notes in
      `docs/plan`, `.claude/` skill files and `CLAUDE.md`. Keep the plan docs and agent guides public (they explain
      how the project is built) but replace personal paths with variables. The GitHub App Client ID is public by
      design (no secret).
- [ ] Delete stale branches; close or relabel stale PRs.
- [ ] Third-party license audit: `cargo about` (Rust) + `license-checker` (UI) + fonts (OFL) + templates (Münster
      MIT, ACL, IEEEtran LPPL) + TeX Live notice + PDFium (BSD) + libgit2 (GPLv2 with linking exception) →
      `THIRD_PARTY_NOTICES.md` and the in-app Acknowledgements; `cargo deny check licenses` in CI with an
      allow-list.
### 3.2 Community files (root or `.github/`)
- [ ] `LICENSE` (R1; `LICENSE-MIT` + `LICENSE-APACHE` if dual).
- [ ] `README.md` (public, non-technical first): one-line pitch, screenshot/GIF, features (Typst + LaTeX, research,
      history, GitHub backup, export), **Download for Mac** with first-start steps ("Open Anyway"), "Windows and
      Linux are coming" note, privacy ("no telemetry, nothing leaves your computer except …", overview §11),
      FAQ, links to Discussions, contributing, license, credits (Typst, TeX Live, Münster template by Florian
      Bohlken). Badges: CI, latest release, license.
- [ ] `CONTRIBUTING.md`: dev setup (macOS now; Issues 8/9 add Windows/Linux), everyday commands (from
      `CLAUDE.md`), how the project is planned (`docs/plan`, Paper designs, agent-built), propose features in
      Discussions › Ideas first, PR checklist, how to add a **university template** (the most likely community
      contribution).
- [ ] `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1; contact = a project address, not a private one).
- [ ] `SECURITY.md` + GitHub **private vulnerability reporting** on; supported versions = latest release.
- [ ] `SUPPORT.md`: questions → Discussions › Q&A; bugs → issue form; no support by email.
- [ ] `CHANGELOG.md` (Keep a Changelog; first entry = the first public release).
- [ ] `CITATION.cff` (researchers cite software they use; GitHub shows "Cite this repository").
- [ ] `.github/ISSUE_TEMPLATE/`: `bug_report.yml` (OS + version, app version from About, engine Typst/LaTeX, steps,
      expected/actual, log attachment + where logs are), `template_request.yml` ("Add my university's template":
      university, link to the official template, license), `config.yml` (blank issues off; Questions → Q&A,
      Ideas → Discussions Ideas, Security → private reporting).
- [ ] `.github/PULL_REQUEST_TEMPLATE.md` (what/why, screenshots for UI, checks run, plan doc updated).
- [ ] `.github/CODEOWNERS` (owner for everything; `docs/plan/` and `ui/src/design/` explicitly).
- [ ] `.github/dependabot.yml` (cargo, npm in `ui/`, github-actions; weekly, grouped minor/patch; PRs are CI-cheap
      because of §3.4).
### 3.3 Repository settings (scripted with `gh` where possible, checklist otherwise)
- [ ] Description, website (R6), topics (`thesis`, `typst`, `latex`, `academic-writing`, `tauri`, `rust`,
      `reference-manager`, `students`), social preview image (1280×640: icon + screenshot).
- [ ] **Discussions on**, categories: 📣 Announcements (maintainers only), 🙏 Q&A (answerable), 💡 Ideas,
      🎓 University templates, 🙌 Show and tell, 💬 General. Pinned welcome post + "How to report a bug".
- [ ] Labels (scripted `gh label create`): `bug`, `enhancement`, `docs`, `good first issue`, `help wanted`,
      `needs-triage`, `platform: macOS/Windows/Linux`, `engine: Typst/LaTeX`, `area: research/writing/history/export`,
      `template`, `wontfix`, `duplicate`, plus CI labels `ci: full`, `perf`. Issue forms apply `needs-triage`.
- [ ] Ruleset on `main`: PRs required, the CI summary check required (§3.4), linear history, no force push, no
      deletion; tags `v*` protected; release environment requires the owner's approval.
- [ ] Security: secret scanning + push protection, Dependabot alerts + security updates, CodeQL (Rust + JS/TS),
      private vulnerability reporting, `cargo deny` advisories in CI.
- [ ] Actions: least-privilege `permissions:` per workflow, pinned action SHAs, secrets only in the release
      environment (`TAURI_SIGNING_*`, `MINISIGN_*`). Fork PRs run CI without secrets.
- [ ] Wiki off (docs live in the repo), sponsorships off (R7).
### 3.4 CI after going public
Public repos run GitHub's standard runners (macOS, Windows, Linux) **without a minute limit**; the Free plan
still caps parallel jobs (about 5 macOS jobs at once), so CI stays lean for speed, not cost:
- [ ] Keep the Issue 6 §0.1 CI diet (PR-only, docs-only skip, draft PRs skip, release build only on `main`/tags).
      With rulesets, path-skipped workflows would leave required checks pending: use one always-running
      `ci-summary` job that passes when the expensive jobs were skipped on purpose.
- [ ] Re-enable the nightly bench (`bench.yml` schedule) now that it is free.
- [ ] External contributors' first PRs need the owner's approval to run workflows (GitHub default; keep it).

## 4. Documentation
- [ ] `docs/ARCHITECTURE.md`: generated from overview §3–§6 with the final state (crates incl. `latex-tools`,
      `latex-host`, `doc-tools`; IPC list; formats; components; security model).
- [ ] User docs in `docs/user/` (also on the Pages site, R6): Getting started, Typst basics, LaTeX basics, Importing
      from Zotero/Overleaf, GitHub backup explained, Exporting for submission, Troubleshooting (logs, Gatekeeper),
      FAQ.
- [ ] In-app Help: "Typst basics" and "LaTeX basics" quick references (short, linking to the Typst and LaTeX docs),
      Keyboard Shortcuts (exists), **Help › Report a Bug…** opens the GitHub bug form prefilled with app version,
      OS and engine (nothing is sent automatically), Help › Discussions.
- [ ] About window (native-styled): icon 96, name, version, Typst and TeX versions, links (Website, GitHub,
      Acknowledgements from §3.1).
- [ ] `owner-setup.md` updated to the final state (what the owner does per release; key backup reminder).

## 5. Launch check ("everything fits")
- [ ] Fresh macOS user accounts (macOS 14 and 26): download from the public release page → "Open Anyway" →
      onboarding (Typst, then LaTeX) → GitHub → project → write → cite → export → milestone → backup →
      auto-update from the previous test release.
- [ ] Every link in README, docs, issue forms and the app works; every screenshot is current.
- [ ] Test release `v0.9.0-rc.1` as pre-release, installed by the owner from the release page, then the first
      public release (version picked by the owner) + an announcement in Discussions › Announcements.

## Acceptance criteria
- [ ] Gate 1 decisions R1–R7 recorded with dates; repo public only after §3.1 is complete.
- [ ] One tag produces signed (updater/minisign) macOS artifacts + checksums + attestations; universal DMG ≤ 40 MB.
- [ ] Auto-update works from a previous test release.
- [ ] All community files, issue forms, labels, Discussions categories and rulesets exist (checklist with links in
      the PR); GitHub's "Community Standards" page is all green.
- [ ] README, ARCHITECTURE.md, user docs, in-app Help and About in place; current icon everywhere.
- [ ] No `LATER(issue-7)` markers left (only `LATER(issue-8)`, `LATER(issue-9)` allowed; the icon shipped in Issue 6c).

## Non-goals
Windows and Linux builds (Issues 8/9), icon redesign (§1, later), Apple notarization / paid certificates, app
stores, telemetry or crash upload, UI localisation, a docs platform beyond GitHub Pages.
