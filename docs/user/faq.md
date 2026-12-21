---
title: "FAQ"
description: "Short answers about pricing, platforms, privacy, updates, files and reporting bugs."
readingTime: 4
---

# FAQ

**Is Paper Writer free?**
Yes. It is open source under MIT or Apache-2.0. There is no account, no subscription and no paid
tier.

**Which Macs are supported?**
macOS 14 or later, on Apple silicon and Intel. The download is a universal `.dmg`.

**What about Windows and Linux?**
They are coming after the macOS release. The design and most of the code are already
platform-neutral; window chrome, shortcuts, updaters and installers differ.

**Does it work offline?**
Writing, reading, history and exporting work offline once the components are installed. The first
component download, GitHub backup and metadata lookups need the network. Backup retries when you are
back online.

**What leaves my computer?**
Only what you choose: the projects you back up to GitHub, the metadata lookups and paper downloads
you start, component and update downloads, and Typst packages needed by a compile. There is no
telemetry and no crash upload. Files local to a project stay in `~/Thesis`; the index and logs are
described in [Troubleshooting](troubleshooting.md).

**Where are my projects?**
In `~/Thesis` by default. Each project is a folder with plain files and a local git repository.
Settings and the index are in `~/Library/Application Support/Paper Writer`, logs in
`~/Library/Logs/Paper Writer`. The index is a cache and can be rebuilt.

**Can I open a project without Paper Writer?**
Yes. The sources are `.typ` or `.tex` files with a `thesis.toml`, `refs.bib` and figures; any text
editor and git work. The app-specific extras (history UI, reading state, thumbnails) live in
`.thesis/` and the index.

**Do I need GitHub?**
No. History, versions and milestones are local. GitHub backup is optional and uses a private
repository that you own.

**Can I export to Word?**
No. Paper Writer exports PDF, PDF/A-2b and a source bundle (`.zip`). The PDF is the submission
format; the source bundle lets you continue in LaTeX or Typst elsewhere.

**Can I use my university's template?**
The app ships Typst templates, including the unofficial University of Münster template. A template
is a community contribution, not endorsed by the university. For LaTeX, adopt an existing folder or
import an Overleaf project; it keeps its own class and packages.

**Does it sync between two Macs?**
Through the same GitHub repository: open the project from GitHub on the second Mac. Both sides push
their commits; conflicts are shown for review. There is no live collaboration in v1.

**How do I install the app if macOS blocks it?**
Open it once, then **System Settings › Privacy & Security › Open Anyway**. On macOS 14 you can
Control-click the app and choose **Open**. See [Troubleshooting](troubleshooting.md).

**How do I update?**
The app checks after launch and once a day, and **Settings › General** has **Check Now**. When a
version is ready, click **Restart to Update**. You can turn the automatic check off.

**How do I uninstall?**
Quit the app and drag it to the Trash. Projects stay in `~/Thesis`. Delete
`~/Library/Application Support/Paper Writer` and `~/Library/Logs/Paper Writer` only if you also want
to remove settings, caches and logs.

**Where do I ask a question or report a bug?**
Questions and ideas: [GitHub Discussions](https://github.com/EdTechStack/paper-writer/discussions).
Bugs: **Help › Report a Bug…** (prefilled, nothing sent automatically) or the issue form on GitHub. See [Report a bug](report-a-bug.md).
