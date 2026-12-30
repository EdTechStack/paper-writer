---
title: "Settings"
description: "What changes all projects, what changes only this one, and where to find each setting."
readingTime: 3
---

# Settings

Open Settings with **⌘,** (**Ctrl+,** on Windows and Linux). It has two groups, and every page says under its title what it changes.

- **All projects** — these settings count for everything you write on this computer. They stay on this computer.
- **This project** — these settings count only for the project that is open. They are saved with the project, so they come along with its backup and to your other computers.

Not sure where something is? Type it into the search field. It looks in both groups and shows which one each result belongs to.

## All projects

| Page | What you find there |
|---|---|
| **General** | Updates, app icon, the last project on launch, onboarding |
| **New projects** | The starting answers for [New Project](new-project.md): folder, language, engine, Typst version, citation style and backup. Projects you already have don't change. |
| **Editor** | Font, line numbers, wrapping, live preview, spell check, citation autocomplete |
| **Keyboard shortcuts** | [Your own shortcuts](keyboard-shortcuts.md) |
| **Citations & library** | [Your browsers](browser.md), cite keys, open-access PDFs and where paper details come from |
| **LaTeX** | The LaTeX installation, its packages and disk space |
| **Export** | Folder, file name and default export |
| **Account** | Your profile, GitHub and the downloaded components, such as the [Typst compiler](troubleshooting.md#update-the-typst-compiler) |

## This project

Open these pages in Settings, or go there directly with **File › Project Settings…**. Without an open project, the group says **Open a project to see its settings**.

| Page | What you find there |
|---|---|
| **Project** | Kind, field of study, due date, page limit, status and the project's folder |
| **Writing** | Spell-check languages, default export and the Typst version of this project |
| **Backup** | [GitHub backup](github-backup.md) of this project |

Changing the kind of a project changes its label and the length hint, never your template or your text.

The template, the parts of your document and its citation style are not in Settings. They are in **Document Settings**, beside the live page.

## One project that is different

You write in English, but one thesis is in German? Open that project, go to **Settings › This project › Writing** and change **Spell-check languages**. The page then says **Only here**, and all other projects stay as they are. **Use general setting** goes back. **Default export** works the same way.

## Pages that moved in 0.11.0

| Before | Now |
|---|---|
| Library & PDFs | **Citations & library** |
| Sync & Backup | **This project › Backup** |
| Citation autocomplete and cite keys under paper titles | **Editor** |
| Writing language and citation style for new projects | **New projects** |
| Typst version | **New projects** for the default, **This project › Writing** for one project |

The search finds a page by its old name too.
