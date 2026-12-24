# Launch checklist (run once, with an agent)

Everything outward-facing. The agents built and tested the repo; this list flips
it public. Run the steps in order. Stop and fix a step before moving on.

Product facts: **Paper Writer**, repo `EdTechStack/paper-writer`, site
`https://edtechstack.github.io/paper-writer/`, bundle id
`io.github.edtechstack.paperwriter`, binary `paper-writer`, latest public release
owns the updater endpoint `releases/latest/download/latest.json`. The source is
`MIT OR Apache-2.0`. Old repo `Enderjado/Thesis-App` stays private as the archive.

## Before you start (owner's Mac)

- `brew install minisign gitleaks`.
- Run every `gh` command as your keychain login. A `GH_TOKEN` in the shell
  environment wins over it and may not see the `EdTechStack` org: run
  `unset GH_TOKEN` in the terminal you use, then `gh auth status`.
- `gh auth refresh -s workflow` once: pushing `.github/workflows/*`
  over HTTPS needs it (the SSH push in step 5 does not).
- Actions on the private archive repo stay off (billing). The public repo runs
  on GitHub's free standard runners, macOS included, so CI first runs in step 5.

## 0 · Preflight on the final tree

- [ ] `git status --short` is empty; all Issue 7 slices are merged.
- [ ] `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.
- [ ] `pnpm -C ui typecheck && pnpm -C ui test && pnpm -C ui lint`.
- [ ] `gitleaks dir . --no-banner` reports no leaks. `brew install gitleaks` if missing.
- [ ] The privacy grep from the issue brief returns nothing: no personal home
      path and no personal email in tracked files. The owner's login appears only
      in `.github/CODEOWNERS` and `scripts/github-setup.sh` (owner decision
      2026-12-21: release approvals and review requests need it).
- [ ] No `LATER(issue-7)` remains.
- [ ] `scripts/github-setup.sh` prints a sensible dry run.

## 1 · Keys (on the owner's Mac)

Do this before publishing, because both public keys are compiled into the app.

```sh
brew install minisign
minisign -G -E -p paper-writer-components.pub -s paper-writer-components.key   # components (Ed25519)
pnpm -C ui tauri signer generate -w ~/.tauri/paper-writer-updater.key       # app updates
```

- [ ] The components key must be **Ed25519** (`-E`): minisign 2.0 otherwise makes
      an SLH-DSA key (`minisign2 public key`, base64 `U0z…`) that the app's
      verifier rejects. An Ed25519 public key line starts with `RW`.
- [ ] Paste the **public** components key into `COMPONENTS_PUBLIC_KEY` in
      `crates/components/src/pubkey.rs` (`Some("<base64 RW… line>")`).
- [ ] Paste the **public** updater key into `plugins.updater.pubkey` in
      `crates/app/tauri.conf.json` (replaces `REPLACE_WITH_UPDATER_PUBKEY`).
- [ ] Commit both public keys in a pull request on the private repo and merge it.
      CI does not run there (billing), so run the step 0 checks locally first.
      `cargo xtask release` refuses to cut a release while either key is still a
      placeholder.
- [ ] Back up both **private** keys and their passwords in the password manager.
      Losing them means installed apps cannot verify new downloads or updates.
- [ ] Delete the key files from disk after the secrets are set (step 3).

## 2 · Create the empty public repository

```sh
gh repo create EdTechStack/paper-writer --public \
  --description "A calm, native macOS app for writing a thesis or paper in Typst or LaTeX."
```

- [ ] The repo is **empty** (no README, no license, no branch). The fresh history
      is pushed in step 4.

## 3 · Secrets in the `release` environment

Create the environment first if it does not exist yet (step 5 does it too):
`gh api -X PUT repos/EdTechStack/paper-writer/environments/release --input -`
with the body `{"reviewers":[],"deployment_branch_policy":null}`.

```sh
gh secret set MINISIGN_SECRET_KEY --repo EdTechStack/paper-writer --env release \
  < paper-writer-components.key
gh secret set MINISIGN_PASSWORD --repo EdTechStack/paper-writer --env release

gh secret set TAURI_SIGNING_PRIVATE_KEY --repo EdTechStack/paper-writer --env release \
  < ~/.tauri/paper-writer-updater.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --repo EdTechStack/paper-writer --env release
```

- [ ] All four secrets show under **Settings › Environments › release › Secrets**.
- [ ] Only the `release` environment holds them. Fork PRs run CI without secrets.
- [ ] Rename the four local key variables in the password manager to match.

Then delete `paper-writer-components.key` and
`~/.tauri/paper-writer-updater.key` from disk (the password manager is the copy).

## 4 · GitHub App rename

github.com → organization **EdTechStack** → **Settings › Developer settings ›
GitHub Apps › Thesis Writer**:

- [ ] **Name:** `Paper Writer`; the slug becomes `paper-writer` if free. If the
      slug stays different, update `BUILT_IN_APP_SLUG` in
      `crates/github/src/config.rs` and rebuild.
- [ ] **Homepage URL:** `https://edtechstack.github.io/paper-writer/`.
- [ ] Device Flow stays enabled; permissions stay **Administration: RW**,
      **Contents: RW**, **Metadata: R**; no webhook, no client secret.
- [ ] The public link is `https://github.com/apps/paper-writer`.

## 5 · Publish the fresh history

```sh
git checkout main && git pull             # the tree to publish = private main
scripts/publish-public.sh                 # dry run: one root commit, no parent
scripts/publish-public.sh --apply --remote git@github.com:EdTechStack/paper-writer.git
scripts/github-setup.sh --apply           # labels, rulesets, security, Pages, environment
```

From here on, work only in a clone of the public repo. Its history is new, so
the private checkout cannot push to it, and `cargo xtask release --push` and
tag pushes go to `origin`:

```sh
git clone git@github.com:EdTechStack/paper-writer.git ~/Projects/paper-writer
cd ~/Projects/paper-writer && scripts/fetch-pdfium.sh && pnpm -C ui install
```

Add that folder to Conductor as a new repository for future agent work.

- [ ] `main` has exactly **one** commit and no old history.
- [ ] `scripts/github-setup.sh --apply` printed no warnings (CodeQL is best effort).
- [ ] **Settings › Rulesets** shows `main` (PR + `CI summary` + linear history +
      no force push/delete) and `release tags` (`v*`, no delete/move).
- [ ] **Settings › Actions › General**: workflow permissions are read-only by
      default; "Allow GitHub Actions to create and approve pull requests" is off.
- [ ] **Settings › Code security**: secret scanning, push protection, Dependabot
      alerts + security updates, private vulnerability reporting are on.
      Code scanning (default setup) covers JavaScript/TypeScript and Rust; if the
      API call was skipped, enable it in the UI.
- [ ] **Settings › Pages**: Source is **GitHub Actions**.
- [ ] **Settings › General**: wiki off, Discussions on, description + website +
      topics set, squash/rebase merges only, delete branch on merge.

## 6 · Discussions (manual, no API)

**Discussions › Categories** (pencil icon) → new category for each row:

| Emoji | Name | Format | Who can post |
| --- | --- | --- | --- |
| 📣 | Announcements | Announcement | Maintainers only |
| 🙏 | Q&A | Question and answer (mark an answer) | Everyone |
| 💡 | Ideas | Open-ended discussion | Everyone |
| 🎓 | University templates | Open-ended discussion | Everyone |
| 🙌 | Show and tell | Open-ended discussion | Everyone |
| 💬 | General | Open-ended discussion | Everyone |

Descriptions:

- **Announcements:** "Release notes and project news. Maintainers post; everyone can reply."
- **Q&A:** "Ask for help. Mark the answer that solved it."
- **Ideas:** "Propose features before opening a pull request."
- **University templates:** "Request or share a template for your university."
- **Show and tell:** "What are you writing with Paper Writer?"
- **General:** "Anything about Paper Writer that fits nowhere else."

### Pin this welcome post (Announcements)

```markdown
# Welcome to Paper Writer

Paper Writer is a free, open-source macOS app for writing a thesis or paper in
Typst or LaTeX. It keeps your research library, citations, version history and
GitHub backup beside the draft.

**Download for Mac** (macOS 14 or later, Apple silicon and Intel):
https://github.com/EdTechStack/paper-writer/releases/latest

First start: open the DMG, drag **Paper Writer** to **Applications**, then allow
it once under **System Settings › Privacy & Security › Open Anyway**.

- Questions → 🙏 Q&A
- Feature ideas → 💡 Ideas
- University templates → 🎓 University templates
- Bugs → the bug report form: https://github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml
- Security → private reporting, never a public issue: https://github.com/EdTechStack/paper-writer/security/advisories/new

Paper Writer is not affiliated with Typst or the LaTeX Project. No telemetry:
nothing leaves your computer except what you choose to back up.
```

### Pin this bug-report post (General)

```markdown
# How to report a bug

Open the bug report form:
https://github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml

It asks for the Paper Writer version (About window), your macOS version and the
engine (Typst or LaTeX). The Help menu item **Help › Report a Bug…** pre-fills
version, OS and engine for you.

Please include steps, what you expected and what happened. Logs live in
`~/Library/Logs/Paper Writer/`; remove personal paths and tokens before attaching
them. Do not attach unpublished paper text, private keys or GitHub tokens.
```

- [ ] Both posts are pinned.
- [ ] Social preview image uploaded (Settings › General › Social preview,
      1280×640 PNG; the website design is not part of this issue yet).

## 7 · Components release

```sh
git tag components-2026.12.1
git push origin components-2026.12.1
```

- [ ] The `Release components` workflow builds, signs and publishes
      `components-2026.12.1` with `--latest=false`, then refreshes the fixed
      `components-current` release (only `components.json` + `.minisig`).
- [ ] Approve the `release` environment when GitHub asks.
- [ ] `curl -sL https://github.com/EdTechStack/paper-writer/releases/download/components-current/components.json`
      returns a signed manifest whose archive URLs point at the versioned release.
- [ ] `releases/latest` still points at an app release, never at components.

## 8 · Test release `v0.9.0-rc.3`

> `v0.9.0-rc.1` and `v0.9.0-rc.2` (2026-12-22/23) were tagged but never released. rc.1: the
> runner's Xcode 26 `actool` crashed on `AppIcon.icon` (fixed: `xcode-27` runner + `actool`
> stdin wrapper). rc.2: the universal DMG (34,458 KiB) failed the 18 MB gate, which was set
> for one architecture (owner: universal budget 40 MB). The tags stay (protected); the test
> releases are rc.3 and rc.4.

```sh
cargo xtask release 0.9.0-rc.3 --dry-run    # inspect every edit and the tag
cargo xtask release 0.9.0-rc.3 --push
```

- [ ] `Release app` runs; approve the `release` environment.
- [ ] The draft release has the universal DMG (≤ 40 MB), `.app.tar.gz`, `.sig`,
      `latest.json`, `SHA256SUMS` and a provenance attestation.
- [ ] Review the notes (CHANGELOG section + macOS "Open Anyway" steps), then
      publish it as the latest release (not a pre-release: GitHub never makes a
      pre-release `releases/latest`, and that is the updater endpoint):
      `gh release edit v0.9.0-rc.3 --repo EdTechStack/paper-writer --draft=false --latest`.
- [ ] `gh attestation verify PaperWriter_0.9.0-rc.3_universal.dmg --repo EdTechStack/paper-writer` passes.

## 9 · Install rc.3 like a user

- [ ] Download the DMG from the release page on a Mac, drag to Applications,
      start it, and click **Open Anyway** once.
- [ ] Menu, window title and About say **Paper Writer**; an existing Thesis
      Writer data folder is migrated (or onboarding runs fresh).
- [ ] Onboarding installs Typst, then LaTeX; create a project, write, cite,
      export a PDF, make a milestone, back up to GitHub.

## 10 · Auto-update test with `v0.9.0-rc.4`

```sh
cargo xtask release 0.9.0-rc.4 --push
```

- [ ] Publish the draft as the latest release (same command as rc.3).
- [ ] On the installed rc.3: **Paper Writer › Check for Updates…** finds rc.4,
      downloads quietly, and **Restart to Update** relaunches into rc.4.
- [ ] About shows `0.9.0 (rc.4)`; no error row, no modal while typing.
- [ ] Note whether macOS asks for Keychain access (GitHub/Overleaf tokens) after
      the update. Ad-hoc builds get a new code identity per release, so one
      "Always Allow" prompt per update is a known limit until a Developer ID
      (owner, 2026-12-24: Developer ID later).
- [ ] rc.4 asked again and again after Deny (fixed in rc.5). Update rc.4 → rc.5:
      the "One more step after the update" sheet appears before the macOS
      dialog; Deny shows "Backups are paused" (no repeated dialog); Settings ›
      Account › Allow Access… brings the dialog back once; Always Allow → no
      more prompts until the next update.
- [ ] This proves an ad-hoc signed app replaces itself; if it fails, stop the
      launch and fix the updater before the public release.

## 11 · First public release and announcement

```sh
cargo xtask release 0.9.0 --push    # or the version the owner picks
```

- [ ] Publish the draft with `--latest`; it becomes `releases/latest` and
      therefore the updater endpoint.
- [ ] Download the public DMG once more and install it on a clean macOS user
      account (macOS 14 and, if available, macOS 26).
- [ ] Create the announcement in **Discussions › Announcements** (same text as
      the welcome post, plus the release link and three screenshots).
- [ ] Check every link in README, docs, issue forms, the app's Help and About.
- [ ] GitHub's **Community Standards** page is green.
- [ ] Tag the private archive repo `archived-after-v0.9.0` if the owner wants a
      marker, then leave it private.

## Rollback

- A bad app release: keep the previous release published, edit the bad draft or
  release notes, and publish a fixed patch version. Never move or delete a
  release that installed apps may already have updated from.
- A bad components manifest: publish a new `components-YYYY.MM.N` and let
  `components-current` point at it; the old signed archives stay available.
