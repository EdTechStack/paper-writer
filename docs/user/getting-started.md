---
title: "Getting started with Paper Writer"
description: "Install the app, start your first project and export a PDF. It takes about five minutes."
readingTime: 5
---

# Getting started with Paper Writer

## 1. Download and open

Download Paper Writer for Mac and drag it into your Applications folder. The first time you open it, macOS asks you to confirm: go to **System Settings › Privacy & Security** and click **Open Anyway**. You only do this once.

On Windows, download the `-setup.exe` and open it. When **Windows protected your PC** appears, click **More info**, then **Run anyway**. The installer needs no administrator rights.

On Linux, choose the file for your system:

- **Ubuntu and Debian:** download the `.deb`. It is the recommended choice on Ubuntu. Install it from your software app, or in a terminal with `sudo apt install ./PaperWriter_*.deb`.
- **Fedora:** download the `.rpm` and install it from your software app, or in a terminal with `sudo dnf install ./PaperWriter_*.rpm`.
- **Any Linux system:** download the `.AppImage`, make it executable, and double-click it. On Ubuntu 24.04 and later the AppImage needs `libfuse2t64` (`sudo apt install libfuse2t64`); on Ubuntu 22.04 and Debian 12 it needs `libfuse2` (`sudo apt install libfuse2`).

After that Paper Writer opens from your app menu (or by double-clicking the AppImage). Later
versions install in place from **Settings › General**; on Linux the system asks for your password (not for the AppImage).

<aside class="note">
<span class="note-icon" aria-hidden="true">i</span>
<div class="note-body">
<p class="note-title">Why the extra step?</p>
<p class="note-text">Paper Writer is free and open source, so it is not signed with a paid Apple developer certificate. Every download is built in public on GitHub and published with a checksum you can verify.</p>
</div>
</aside>

## 2. Start a project

Click **New Project**, give it a title and pick a template. Choose **Typst** for the fastest preview, or **LaTeX** if your university requires it. The [seven steps](new-project.md) explain each choice beside a page that changes as you pick. You can bring an existing project in from Overleaf or a folder at any time.

<div class="options">
<div class="option option-selected">
<p class="option-title">Typst</p>
<p class="option-desc">Built in. The page updates as you type.</p>
</div>
<div class="option">
<p class="option-title">LaTeX</p>
<p class="option-desc">TeX Live installs the first time you need it.</p>
</div>
</div>

## 3. Write and cite

Write on the left, see the page on the right. To cite a paper from your library, type <code class="accent">@</code> and the first letters of an author. Paper Writer fills in the key and adds the entry to your bibliography.

<div class="codeblock"><pre>Models that read retrieved passages first are easier
to check <span class="cite">@abernathy2020selecting</span>.</pre></div>

![The editor with the live page. Citations in blue resolve as you type.](images/editor.webp)

## 4. Back up and export

Paper Writer keeps every version on your Mac. Connect GitHub in **Settings › Account** to back up to a private repository. When you are ready, open **Export** and save a print-ready PDF.
