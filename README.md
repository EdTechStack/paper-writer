# Paper Writer

[![CI](https://github.com/EdTechStack/paper-writer/actions/workflows/ci.yml/badge.svg)](https://github.com/EdTechStack/paper-writer/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/EdTechStack/paper-writer)](https://github.com/EdTechStack/paper-writer/releases/latest)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/EdTechStack/paper-writer#license)

**Write your thesis without the tooling getting in the way.**

Paper Writer is a free, open-source app for Mac, Windows and Linux, made for students. Write in **Typst** or **LaTeX**
with a live preview, keep your papers, notes and citations in one place, and export a PDF for
submission.

![Paper Writer writing view](docs/assets/readme-hero.png)

## Download

[**Download the latest release**](https://github.com/EdTechStack/paper-writer/releases/latest)

- **Mac:** macOS 14 or later, Apple silicon and Intel (`.dmg`).
- **Windows:** Windows 11, `x64` for most PCs, `arm64` for PCs with a Snapdragon chip (`-setup.exe`).
- **Linux:** Ubuntu 24.04 and later, Debian 12 and Fedora, on x64 and ARM64. Use the `.deb` on Ubuntu
  and Debian (recommended on Ubuntu), the `.rpm` on Fedora, or the AppImage anywhere. The AppImage
  needs `libfuse2t64` on Ubuntu 24.04 and later (`libfuse2` on Ubuntu 22.04 and Debian 12).

### First start on the Mac (macOS says the app cannot be checked)

Paper Writer is signed ad-hoc, not notarized by Apple. macOS asks once before the app opens the
first time.

1. Download the `.dmg`, open it, and drag **Paper Writer** to **Applications**.
2. Open Paper Writer from Applications. macOS blocks it and shows a warning.
3. Open **System Settings › Privacy & Security**. Scroll to **Security**. Next to the message about
   Paper Writer, click **Open Anyway**. Confirm with Touch ID or your password, then click **Open**.

On macOS 14 you can also Control-click Paper Writer in Applications, choose **Open**, then **Open**
again in the dialog. After that the app opens normally. Later versions install through the built-in
updater; check **Settings › General** or the app menu.

### First start on Linux

- **Ubuntu and Debian:** install the `.deb` from your software app or with
  `sudo apt install ./PaperWriter_*.deb`.
- **Fedora:** install the `.rpm` from your software app or with
  `sudo dnf install ./PaperWriter_*.rpm`.
- **AppImage:** make it executable and double-click it. On Ubuntu 24.04 and later install
  `libfuse2t64` first (`sudo apt install libfuse2t64`); on Ubuntu 22.04 and Debian 12 install
  `libfuse2` (`sudo apt install libfuse2`).

Later versions update in place from **Settings › General**; the `.deb` and `.rpm` ask for your
password. Uninstall with
`sudo apt remove paper-writer`, `sudo dnf remove paper-writer`, or by deleting the AppImage.
Projects stay in `~/Thesis`; settings are in `~/.config/paper-writer`, components in
`~/.local/share/paper-writer` and logs in `~/.local/state/paper-writer`. If sign-in is not remembered, see
[Keyring on Linux](docs/user/linux-keyring.md).

### First start on Windows ("Windows protected your PC")

Paper Writer has no code signing certificate yet, so Windows asks once before it runs the installer.

1. Download the `-setup.exe`. If your browser holds the file back, choose **Keep**.
2. Open it. In **Windows protected your PC**, click **More info**, then **Run anyway**.
3. Follow the installer. It installs for your account only and needs no administrator rights.

### Check the download

The download is covered by `SHA256SUMS` and a GitHub build-provenance attestation:

```sh
gh attestation verify <file> --repo EdTechStack/paper-writer
```

## What it does

- **Typst and LaTeX.** One editor with live preview, diagnostics and click-to-source. LaTeX uses the
  app's managed TeX Live or your own installation, with pdfLaTeX, XeLaTeX and LuaLaTeX.
- **A research library.** Import PDFs, a Zotero library or BibTeX. Read papers beside the draft,
  highlight them and keep notes linked to the text.
- **Citations.** Cite-key autocomplete, a Citations view for missing fields and broken keys, and a
  `refs.bib` kept in sync with the library.
- **Version history per area.** Writing, notes and papers each have their own timeline, plus named
  milestones that you can compare and restore.
- **GitHub backup.** Push the project to your own private repository a couple of minutes after
  changes, and open it on another computer, Mac or Windows.
- **Export for submission.** PDF, PDF/A-2b for archiving, or a source bundle as `.zip`, with presets,
  page budgets and a record of past exports.
- **Small by default.** The Typst engine, thesis fonts, citation styles and templates download on
  first use. Every component is checked against SHA-256 and a minisign signature.

## Privacy

**No telemetry.** There is no analytics, no crash upload and no account with us. Nothing leaves your
computer except what you choose to back up.

Paper Writer uses the network only for:

- downloading components and Typst packages,
- checking for updates (the daily check can be turned off in Settings › General),
- GitHub sign-in, backup, and opening a project from GitHub,
- metadata and open-access PDF lookups that you start (Crossref, arXiv, Unpaywall, Semantic Scholar).

The GitHub token is stored in the macOS Keychain, the Windows Credential Manager or the Linux
keyring (GNOME Keyring or KWallet). Projects are plain files in `~/Thesis`, each a git repository,
so your work is readable without the app.

## FAQ

**Is it really free?** Yes. MIT or Apache-2.0, no account, no paid tier.

**Does it work on Windows or Linux?** Yes. Windows 11 and Linux (Ubuntu, Debian, Fedora; `.deb`,
`.rpm` and AppImage) are supported. A project moves between Mac, Windows and Linux unchanged.

**Does it work offline?** Writing, reading and exporting work offline once the components are
installed. GitHub backup and metadata lookups need the network and retry later.

**Can I use Zotero or Overleaf?** Yes. Import a Zotero library, a `.bib` file, a folder of PDFs, an
Overleaf project as zip or git, or an existing LaTeX folder. See [Importing from Zotero](docs/user/zotero.md) and [Overleaf import and export](docs/user/overleaf.md).

**Where are my files?** Projects live in `~/Thesis` by default. Settings and the index live in
`~/Library/Application Support/Paper Writer`; logs in `~/Library/Logs/Paper Writer`. The index can be
rebuilt and deleting it loses nothing.

**How do I update?** Paper Writer checks after launch and once a day. Open **Settings › General** to
check now or turn the automatic check off. **Restart to Update** appears when a version is ready.

**How do I uninstall?** Quit the app and drag it from Applications to the Trash. Your projects stay
in `~/Thesis`. Remove `~/Library/Application Support/Paper Writer` and
`~/Library/Logs/Paper Writer` only if you also want to delete settings, caches and logs.

## Documentation

The user guide is in [docs/user](docs/user/index.md), also published at
**https://edtechstack.github.io/paper-writer/docs/**:

- [Getting started](docs/user/getting-started.md) · [Your own shortcuts](docs/user/keyboard-shortcuts.md) · [Settings](docs/user/settings.md)
- [Typst basics](docs/user/typst-basics.md) · [LaTeX basics](docs/user/latex-basics.md)
- [Importing from Zotero](docs/user/zotero.md) · [Overleaf import and export](docs/user/overleaf.md)
- [Citations](docs/user/citations.md) · [Library and reader](docs/user/library-and-reader.md)
- [Notes and highlights](docs/user/notes-and-highlights.md) · [Templates](docs/user/templates.md) · [Reusable blocks](docs/user/blocks.md)
- [Report a bug](docs/user/report-a-bug.md)
- [GitHub backup explained](docs/user/github-backup.md)
- [Exporting for submission](docs/user/exporting.md)
- [Troubleshooting](docs/user/troubleshooting.md) · [Keyring on Linux](docs/user/linux-keyring.md) · [FAQ](docs/user/faq.md)

How the app is built: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). How to work on it:
[CONTRIBUTING.md](CONTRIBUTING.md).

## Community

- Questions: [GitHub Discussions › Q&A](https://github.com/EdTechStack/paper-writer/discussions)
- Ideas: [Discussions › Ideas](https://github.com/EdTechStack/paper-writer/discussions)
- Bugs: [open the bug report form](https://github.com/EdTechStack/paper-writer/issues/new?template=bug_report.yml).
  The app's **Help › Report a Bug…** prefills your version, macOS version and engine; nothing is sent
  automatically.
- University templates are welcome: open a pull request or start a Discussion.

Pull requests are welcome. There is no CLA and no DCO sign-off. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first. Please follow the
[Code of Conduct](CODE_OF_CONDUCT.md); report security issues privately as described in
[SECURITY.md](SECURITY.md).

## License

Paper Writer is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Fonts keep their OFL licenses, templates their own licenses.

## Credits

- [Typst](https://typst.app/) — the typesetting engine (Apache-2.0).
- [TeX Live](https://tug.org/texlive/) — the LaTeX distribution (TeX Live license).
- [PDFium](https://pdfium.googlesource.com/pdfium/) — PDF rendering (BSD-3-Clause).
- [Tauri](https://tauri.app/), [SolidJS](https://www.solidjs.com/), [CodeMirror](https://codemirror.net/)
  and the Rust crates in `Cargo.lock`.
- The unofficial University of Münster thesis template by **Florian Bohlken**
  ([uni-ms-tt](https://github.com/Flibbo/uni-ms-tt), MIT). It is a community template, not endorsed by
  the University of Münster.
- Fonts: Libertinus, DM Sans, Geist Mono and JetBrains Mono (SIL OFL); New Computer Modern
  (GUST Font License).

The full list, including UI dependencies, is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and in
the app under **Paper Writer › About › Acknowledgements**.
