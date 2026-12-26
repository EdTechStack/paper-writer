---
title: "Report a bug"
description: "Report a problem with Paper Writer, attach the right logs and reach the maintainers."
readingTime: 3
---

# Report a bug

Try the fixes in [Troubleshooting](troubleshooting.md) first. If the problem stays, a clear report with steps and logs makes it much faster to fix.

## Use Help › Report a Bug…

Open **Help › Report a Bug…** in the app. It opens a new GitHub issue form in your browser with three fields already filled in:

- **Paper Writer version** — from the About window,
- **System version and chip** — for example `macOS 14.6 (23G80), Apple silicon`,
- **Engine** — Typst or LaTeX, with the version from Settings, or `none` if no project is open.

Nothing is sent until you submit the issue on GitHub. Paper Writer has no crash reporting and no telemetry.

You can also open the form directly at [github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml](https://github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml). Blank issues are turned off, so use this form or the in-app menu.

## What to include

- **Steps to reproduce** — what you did, in order. A small project or a short document helps.
- **What you expected** and **what happened**. Include the exact error message or a screenshot.
- **Logs** — optional. Attach the newest file from the [logs folder](troubleshooting.md#where-paper-writer-keeps-its-own-files). Crash logs are in its `crash` subfolder. Logs roll for seven days; after a crash the next launch shows **Show log**.
- **Version and setup** — your Paper Writer version from **About**, the writing engine from **Settings**, and what you tried.

Remove personal paths, private keys, GitHub tokens and unpublished paper text before you paste logs or screenshots. The issue form starts with the same reminder.

## Questions and ideas

- Questions about using Paper Writer: [GitHub Discussions › Q&A](https://github.com/EdTechStack/paper-writer/discussions/categories/q-a).
- Feature ideas and template requests: [GitHub Discussions › Ideas](https://github.com/EdTechStack/paper-writer/discussions/categories/ideas). To ask for a university template, use the [template request form](https://github.com/EdTechStack/paper-writer/issues/new?template=template_request.yml).
- Public bug reports: [GitHub Issues](https://github.com/EdTechStack/paper-writer/issues).

## Security problems

Do not open a public issue for a security vulnerability. Report it privately through [GitHub Security Advisories](https://github.com/EdTechStack/paper-writer/security/advisories/new).
