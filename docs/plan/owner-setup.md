# Owner setup

> Final state for the public repo **`EdTechStack/paper-writer`** (Paper Writer).
> For the one-time launch, follow [`07-launch-checklist.md`](07-launch-checklist.md);
> this page is the reference you keep afterwards.

Paper Writer ships ad-hoc signed and notarization-free, so there is **no Apple
Developer account** and no paid certificate. Testers and users click **Open
Anyway** once per installed version. The app updates itself with a signed Tauri
updater; components (Typst, fonts, styles, templates) are signed with minisign.

## What belongs to the owner

| Thing | Value |
| --- | --- |
| Public repo + releases | `EdTechStack/paper-writer` |
| Website / docs | `https://edtechstack.github.io/paper-writer/` |
| Bundle id | `io.github.edtechstack.paperwriter` |
| Binary | `paper-writer` |
| GitHub App | `Paper Writer`, owned by `EdTechStack`, slug `paper-writer` |
| GitHub App Client ID | public, compiled in (`crates/github/src/config.rs`) |
| License | `MIT OR Apache-2.0` |
| Old repo | `Enderjado/Thesis-App`, private archive |

Never put a personal email address in the repo, the app or a GitHub setting.
Reports go through GitHub: private vulnerability reporting, **Report content**,
issue forms and Discussions.

## Keys and secrets

Two key pairs exist. The **public** halves are compiled into the app; the
**private** halves live only in GitHub's `release` environment and in the owner's
password manager.

| Key | Public half | Secrets (environment `release`) |
| --- | --- | --- |
| Components (minisign) | `COMPONENTS_PUBLIC_KEY` in `crates/components/src/pubkey.rs` | `MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD` |
| App updates (Tauri) | `plugins.updater.pubkey` in `crates/app/tauri.conf.json` | `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` |

Rules:

- Secrets exist only in the `release` environment. Fork pull requests run CI
  without secrets.
- The environment requires the owner's approval. Every release job pauses there.
- Back up both private keys and their passwords in the password manager. Losing
  them means already-installed apps can no longer verify new downloads or
  updates; recovery means shipping a new app version that users install by hand.
- Never paste a private key or password into a chat, an issue or a commit.
  `gh secret set` prompts for the value.
- Rotating a key: generate a new pair, ship an app release with the new public
  key, then replace the secrets. Components can rotate independently.

## GitHub App

The app connects GitHub through a GitHub App, not an OAuth App, so it asks only
for the repositories the user selects. It uses Device Flow: no client secret and
no private key ship inside the app.

- Owner: organization `EdTechStack`.
- Permissions: **Administration: read & write**, **Contents: read & write**,
  **Metadata: read**; Device Flow on; webhook off; any account may install.
- Homepage: `https://edtechstack.github.io/paper-writer/`.
- The Client ID is public by design. The slug is `paper-writer`; if GitHub forces
  a different slug, update `BUILT_IN_APP_SLUG` and rebuild.

## Repository settings

`scripts/github-setup.sh --apply` sets the repeatable parts: description,
homepage, topics, merge settings, labels, rulesets, security features, Pages and
the `release` environment. Re-run it after changing a setting. Discussions
categories, pinned posts and the social preview are manual (see the launch
checklist).

Rules on `main`: pull request required, linear history, the **CI summary** check
required, no force push, no deletion. A PR does not have to be up to date with
`main` before it merges, so one merge never re-tests the other open PRs; CI on
`main` catches two PRs that break each other. `gh pr merge --auto --squash` merges
a PR as soon as it is green. Tags `v*` cannot be moved or deleted. The
owner (repository admin) has a bypass so `cargo xtask release --push` can land
the release commit and tag.

## Every release

1. Update `CHANGELOG.md` under `## [Unreleased]` in user words.
2. Make sure `main` is green on CI, including last night's release build. Tags
   run only `release-app.yml`, not the tests again.
3. `cargo xtask release <version> --dry-run` and read the edits.
4. `cargo xtask release <version> --push`.
5. Approve the `release` environment when GitHub asks.
6. Review the **draft** release: universal DMG ≤ 40 MB, updater artifacts, `latest.json`,
   `SHA256SUMS`, attestation, notes. Then publish it as the latest release, test
   builds too (GitHub never makes a pre-release `releases/latest`, the updater endpoint):
   `gh release edit v<version> --draft=false --latest`
7. Install the previous release and confirm **Check for Updates…** finds the new
   one. A public release becomes `releases/latest`, which is the updater endpoint.

Components release separately, with a `components-YYYY.MM.N` tag. They are never
marked "latest"; the fixed `components-current` release only holds
`components.json` and its signature.

## If something goes wrong

- A macOS job was cancelled after about 15 minutes without a runner: nothing to do,
  `rerun-lost-jobs.yml` starts it again (up to 6 attempts). A retried release job
  asks for your approval again.
- Bad app release: publish a fixed patch. Never delete or move a release that
  installed apps may already have updated from.
- Bad components: publish a new `components-YYYY.MM.N`; `components-current`
  moves to it, old signed archives stay.
- A leaked secret: rotate that key (new pair, new app release, new secrets) and
  report it in a private security advisory. Do not open a public issue.
