---
title: "Troubleshooting"
description: "Fix first launch warnings, component downloads, preview and LaTeX problems."
readingTime: 4
---

# Troubleshooting

Start with the plain-language message in the app. Error rows explain what failed and usually offer a
retry. This page covers the problems that need more than a click.

The keys in this guide are the standard keys. You can change them in [Your own shortcuts](keyboard-shortcuts.md).

## macOS will not open the app

Paper Writer is ad-hoc signed, so macOS blocks the first launch.

1. Try to open the app once, then dismiss the warning.
2. Open **System Settings › Privacy & Security** and scroll to **Security**.
3. Click **Open Anyway** next to the message about Paper Writer, confirm with Touch ID or your
   password, then click **Open**.

On macOS 14, Control-click Paper Writer in Applications, choose **Open**, then **Open** again.
Make sure the app is in **Applications**, not still on the disk image. If the button does not appear,
open the app once more and return to the panel.

## Windows protected your PC

Paper Writer has no code signing certificate yet, so Windows shows a blue warning for the installer.

1. Click **More info**, then **Run anyway**.
2. If the browser holds the download back, open its menu there and choose **Keep**.

A managed PC (university or company) can forbid this. Ask your IT department to allow the app.

## Where Paper Writer keeps its own files

| | Mac | Windows | Linux |
|---|---|---|---|
| Index, components | `~/Library/Application Support/Paper Writer` | `%LOCALAPPDATA%\io.github.edtechstack.paperwriter` | `~/.local/share/paper-writer` |
| Settings | same folder | same folder | `~/.config/paper-writer` |
| Cache | same folder | same folder | `~/.cache/paper-writer` |
| Logs | `~/Library/Logs/Paper Writer` | `%LOCALAPPDATA%\io.github.edtechstack.paperwriter\logs` | `~/.local/state/paper-writer/logs` |

On Windows, paste the path into the address bar of the File Explorer.

## Find the logs

Paper Writer writes rolling logs for seven days to the logs folder above. Crash logs are in its
`crash` subfolder.

After a crash, the next launch shows a short notice with **Show log**; nothing is uploaded. When you
report a bug, attach the newest log file from that folder.

## Linux: the AppImage does not start

The AppImage needs FUSE 2. On Ubuntu 24.04 and later install `libfuse2t64`; on Ubuntu 22.04 and
Debian 12 install `libfuse2`:

```sh
sudo apt install libfuse2t64   # Ubuntu 24.04 and later
sudo apt install libfuse2      # Ubuntu 22.04 and Debian 12
```

Make sure the file is executable (`chmod +x PaperWriter_*.AppImage`). On Ubuntu, the `.deb` is the
recommended choice and needs none of this.

## Linux on ARM: citations stay empty in LaTeX papers

On ARM computers the LaTeX citation tool (biber) needs Ubuntu 24.04, Debian 12 or later. On Ubuntu
22.04 for ARM, LaTeX papers with `biblatex` compile without their references. Typst papers, and
computers with an Intel or AMD processor, are not affected.

## Linux: sign-in is not remembered

Paper Writer stores sign-ins in GNOME Keyring or KWallet. If this computer has no keyring, or it is
locked, the app keeps the sign-in for this session only and shows a quiet notice. See
[Keyring on Linux](linux-keyring.md) for how to install or unlock one and save the sign-in you
already have.

## Linux: the window is blank or flickers

Turn on **Settings › General › Use safe graphics mode** and restart Paper Writer. The app also turns
it on by itself when it detects a graphics driver that cannot draw the window. On Wayland or X11,
the logs folder above shows what was chosen.

## Components will not download

The Typst engine, fonts, citation styles and templates download on first use.

- Check the connection and click **Retry** in the component row.
- An interrupted download resumes; it does not start over.
- Every component is checked with SHA-256 and a minisign signature before it is installed. A failed
  check is reported and the old version stays.
- In **Settings › Account** you can see what is installed and use **Free up space** to remove unused
  engine versions.

If you are offline, writing in an already installed project still works. New components need the
network once.

## The preview is empty or stale

- Wait for the small compile indicator to finish; very large documents take longer on the first
  build.
- **Manuscript › ⌘P** switches files. The preview follows the active file.
- If a compile failed, the preview keeps the last successful pages and shows the diagnostic. Fix the
  first error and compile again.
- If the engine stops, the preview shows **Restart**; the project reopens without restarting the
  app.

## LaTeX problems

- **LaTeX not installed** — open **Settings › LaTeX**, install the managed TeX Live component, or
  choose your own installation.
- **Missing package** — with managed TeX Live, leave **Install missing packages automatically** on.
  The first build after a new package needs the network.
- **Wrong compiler** — check the compiler in **Document Settings** (pdfLaTeX, XeLaTeX, LuaLaTeX).
  `fontspec` usually means XeLaTeX or LuaLaTeX.
- **A build fails** — the diagnostic card shows the first error from the TeX log. **Show build log**
  opens `<project>/.thesis/build/last.log`.
- **PDF/A unavailable** — PDF/A needs pdfLaTeX or LuaLaTeX. Switch the compiler for the export or
  export a normal PDF.

## Update the Typst compiler

The Typst compiler is downloaded separately, so on the Mac and on Windows it has its own update. Open **Settings ›
Account**. If the row **Typst compiler** shows **Update**, click it. Your projects keep their Typst version.

On Linux the compiler is part of the package and is updated together with the app.

## Letters missing from the fonts

Some letters, for example a Chinese name, are not in the fonts that come with Paper Writer. The
editor marks them and the problem list says **"3 letters can't be printed with the installed fonts"**. In Typst projects this needs the compiler
that came with 0.11.0; [update it](#update-the-typst-compiler) if you installed Typst earlier.

- **Use System Fonts** turns on system fonts for every project and compiles again. The document may
  look different on another computer because other computers have other fonts.
- If system fonts are already on, install a font that has the letters. The warning then names the
  letters and says to install one.
- In a LaTeX project with pdfLaTeX, choose **Switch to LuaLaTeX** (or change the compiler in
  **Document Settings**). LuaLaTeX can use more fonts. With LuaLaTeX or XeLaTeX, choose or install a
  font that has the letters.
- The export sheet repeats the note before you export. It does not block the export.

## History or backup looks wrong

- **Only on this Mac** means no repository is linked. History still works locally.
- A failed push retries automatically; **File › Back up now** retries immediately.
- Conflicts show a banner. Open **Review** and choose a side per file; keeping both is also
  possible.
- If the app was closed during a write, the next launch offers recovery for the unsaved buffer.

## Reset the index or caches

The SQLite index and the caches are rebuildable; projects are the truth. Safe to delete while the app is closed:

- `app.db` and the `cache` folder in the settings folder above,
- `.thesis` in a project folder.

The app rebuilds them on the next launch or first open. Do **not** delete project folders in
`~/Thesis`, and do not delete `thesis.toml`, chapters, `refs.bib`, `library/` or `notes/`.

## Updates

**Settings › General** shows the update state and a **Check Now** button. If a download is ready,
**Restart to Update** installs it. Updates never interrupt writing. When the updater is not
configured in a development build, the row stays quiet instead of showing an error.

## Report a bug

Use **Help › Report a Bug…**. It opens the GitHub form with your app version, system version and
writing engine filled in; nothing is sent automatically. Add the steps to reproduce and the newest
log file. Questions and ideas go to
[GitHub Discussions](https://github.com/EdTechStack/paper-writer/discussions). See [Report a bug](report-a-bug.md)
for what to include and where the logs are.
