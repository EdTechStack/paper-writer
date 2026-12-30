---
title: "GitHub backup explained"
description: "What Paper Writer backs up to GitHub, when it pushes and how to work on a second Mac."
readingTime: 4
---

# GitHub backup explained

Every project is a local git repository from the moment it is created. History, versions and
restore work without any account. GitHub backup adds a copy on GitHub and a way to open the project
on another Mac.

Backup is optional. **Only on this Mac** is a valid choice forever.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## Connect GitHub

Paper Writer uses a GitHub App, not a personal access token.

1. Open **Settings › This project › Backup** (or the onboarding step) and click **Connect GitHub**.
2. A browser window opens and shows an eight-character code. The app copies it for you.
3. Paste the code on GitHub and approve the app.
4. Give the app access to the repository you want to use. Access is limited to the repositories you
   select; Paper Writer cannot see the others.

The token is stored in the macOS Keychain (on Windows: the Credential Manager; on Linux: your [keyring](linux-keyring.md)) and refreshed silently. Signing out removes it.

## Create or link a repository

- **Create a repository** — choose a name and private or public. Paper Writer creates it, pushes the
  full history, and sets the topic `paper-writer`.
- **Use an existing repository** — pick one from your account. Its history is linked to the project.

**Back up to GitHub** can be turned off per project without disconnecting the account.

## When it backs up

After a change, Paper Writer waits about two minutes, then pushes in the background. It does not
interrupt typing and does not show a modal.

- Offline: the push is queued and retried when the network returns.
- A failed push retries after 1, 5 and 15 minutes.
- **File › Back up now** pushes immediately.
- The sidebar footer and **Settings › This project › Backup** show the state: backed up, waiting, offline or
  failed, with a plain-language reason.

Only text and project files are uploaded. PDFs of papers, exports and caches are excluded:

```text
exports/      .thesis/      library/pdf/      .DS_Store
```

So the repository stays small and PDFs that you may not be allowed to share stay on your Mac.

## History and milestones

History is kept per area: **Writing**, **Notes** and **Papers**. Autosave creates small commits
(`v24.1`, `v24.2`, …). **⌘S** saves a named **milestone** (`v25`) as an annotated tag. Both are
pushed by the backup.

In History you can compare a version with the current draft, view a rendered or source diff, and
restore one area without touching the others.

## A second Mac

1. Connect the same GitHub account.
2. Choose **Open from GitHub** on the projects page (or **File › Open…** for a local folder).
3. Pick the thesis repository. It is cloned to `~/Thesis/<name>`.

Both Macs can work on the project. Each pushes its own commits. If both changed the same file, the
next sync shows a conflict banner with a **Review** sheet; pick one side per file or keep both. No
work is silently overwritten.

## What is not in v1

There is no live sharing, no collaborator list and no read-only project link. Git is the only
multi-device path.
