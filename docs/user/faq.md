---
title: "FAQ"
description: "Short answers about pricing, platforms, privacy, updates, files and reporting bugs."
readingTime: 4
---

# FAQ

**Is Paper Writer free?**
Yes. It is open source under MIT or Apache-2.0. There is no account, no subscription and no paid
tier.

**Which computers are supported?**
Macs with macOS 14 or later, on Apple silicon and Intel (one universal `.dmg`), PCs with
Windows 11, on x64 and ARM64 (one installer each), and Linux on x64 and ARM64: Ubuntu 24.04 and
later, Debian 12 and Fedora. On Linux use the `.deb` on Ubuntu and Debian (recommended on Ubuntu),
the `.rpm` on Fedora, or the AppImage anywhere.

**Are the shortcuts the same on Windows?**
This guide shows Mac keys. On Windows press **Ctrl** for **⌘**, **Alt** for **⌥** and **Shift** for
**⇧**. A few differ, for example **Alt+←** and **Alt+→** for Back and Forward. **Help › Keyboard
shortcuts** lists the keys of your computer. These are the standard keys; you can
change them in [Your own shortcuts](keyboard-shortcuts.md).

**Does it work offline?**
Writing, reading, history and exporting work offline once the components are installed. The first
component download, GitHub backup and metadata lookups need the network. Backup retries when you are
back online.

**What leaves my computer?**
Only what you choose: the projects you back up to GitHub, the metadata lookups and paper downloads
you start, component and update downloads, and Typst packages needed by a compile. There is no
telemetry and no crash upload. The browser extension reads a page only while its panel is open and
hands papers only to the Paper Writer app on this computer. Files local to a project stay in
`~/Thesis`; the index and logs are described in [Troubleshooting](troubleshooting.md).

**Where are my projects?**
In `~/Thesis` by default. Each project is a folder with plain files and a local git repository.
On Windows that is `C:\Users\<you>\Thesis`. Where settings, index and logs are is listed in
[Troubleshooting](troubleshooting.md#where-paper-writer-keeps-its-own-files). The index is a cache and can be rebuilt.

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

**Does it sync between two computers?**
Through the same GitHub repository: open the project from GitHub on the second one, Mac or Windows. Both sides push
their commits; conflicts are shown for review. There is no live collaboration in v1.

**How do I install the app if my computer blocks it?**
On Windows, click **More info**, then **Run anyway**. On the Mac, open it once, then **System Settings › Privacy & Security › Open Anyway**. On macOS 14 you can
Control-click the app and choose **Open**. See [Troubleshooting](troubleshooting.md).

**How do I update?**
The app checks after launch and once a day, and **Settings › General** has **Check Now**. When a
version is ready, click **Restart to Update**. On Linux, the `.deb`, `.rpm` and AppImage update in
place; for the `.deb` and `.rpm` the system asks for your password. If the package type is unknown or the password prompt is
not available, the row shows **Download** instead. You can turn the automatic check off. The Typst compiler has its own
[update](troubleshooting.md#update-the-typst-compiler) on the Mac and on Windows.

**How do I uninstall?**
Projects always stay in `~/Thesis`. On the Mac, quit the app and drag it to the Trash; delete
`~/Library/Application Support/Paper Writer` and `~/Library/Logs/Paper Writer` only if you also want
to remove settings, caches and logs. On Windows, open **Settings › Apps › Installed apps** and
uninstall Paper Writer; the uninstaller asks whether to delete the application data too. On Linux,
remove the `.deb` with `sudo apt remove paper-writer`, the `.rpm` with `sudo dnf remove paper-writer`,
or delete the AppImage file. Projects and settings stay; to remove settings and caches too, delete
`~/.local/share/paper-writer`, `~/.config/paper-writer` and `~/.cache/paper-writer`.

**Where do I ask a question or report a bug?**
Questions and ideas: [GitHub Discussions](https://github.com/EdTechStack/paper-writer/discussions).
Bugs: **Help › Report a Bug…** (prefilled, nothing sent automatically) or the issue form on GitHub. See [Report a bug](report-a-bug.md).
