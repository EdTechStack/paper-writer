# Changelog

All notable changes to Paper Writer are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.11.0] - 2026-12-30

### Added

- Save papers from your browser: a browser extension for Chrome, Edge and Search (macOS) saves the
  paper you are looking at with its PDF and BibTeX, with setup in three steps. It reads the page
  only while its panel is open and hands papers only to the app on this computer.
- Reusable blocks: save a paragraph once and insert it into any project, with
  fields to fill in later. One **+** button in the document bar opens chapters, figures and the
  searchable block list; **Insert Block…** and **Save as Block…** sit in the Edit menu and ⌘K.
  Fields in the editor are highlighted, Tab jumps between them, and the status bar counts empty
  fields. Blocks are kept on this computer and can be imported on another one.
- **Blank Typst** template: start a one-page Typst document without a title page or table of contents.
- Letters that no installed font can print are reported in Typst and LaTeX, with **Use System Fonts**
  (or **Switch to LuaLaTeX** for pdfLaTeX) and a quiet note in the export sheet. If Typst is already installed on
  your Mac or Windows PC, click **Update** next to it once under Settings › Account.
- Empty block fields show as **Fill in: …** warnings in the problem list, and exporting a PDF asks
  before it writes one (**Go to First Field**, **Export Anyway**).
- New Project asks one question at a time: what you write, title and field, Typst or LaTeX, template, font and parts,
  citation style, and where it is kept. A sample page beside the questions follows every choice, and ⌘↩ creates
  the project from any step once there is a title. For template and fonts it is the whole document, to scroll and zoom.
- Choose any font: the usual ones for your template, every font on your computer or a font file, in any size the
  template can print. Fonts that are not part of Typst or LaTeX are copied into the project.
- Choose the citation style by example. The page beside the list shows how citations, page numbers and the reference
  list look in APA, IEEE, Chicago, MLA, Harvard (Typst) and numbers. In Typst you can also add your
  university's style file.
- Changing the citation style rewrites the page texts in the whole document, and one Undo brings everything back.
- Copy a sentence in the reader and paste it in your text: it arrives as a quote with its citation and page, and the
  sentence is highlighted in the paper. ⌘⇧V pastes the plain text.
- Citations use the page numbers printed in the paper. Papers without printed numbers cite the PDF page.
- Your own shortcuts: change any shortcut on a picture of your keyboard, under
  Settings › Keyboard shortcuts. Used keys, free keys and fixed keys are shown;
  keys in use ask before replacing; one shortcut or all go back to standard; the menu bar and
  every hint follow at once.
- Settings now has two groups: All projects (on this computer) and This project. Every page says
  whether it changes all projects or only this one.
- This project pages: Project (kind, field, due date, page limit, status, folder), Writing
  (spell-check languages, Typst version, default export) and Backup. A project can override the
  spell-check languages and default export of all projects.
- New projects page for the defaults of new projects: folder, writing language, engine, Typst
  version, citation style and backup.
- New command Project Settings… (File menu, ⌘K, project menu, switcher).

### Changed

- The style buttons in Document Settings are gone. "Citation style" opens the list with examples.
- Selecting text in the preview and the reader follows the pointer line by line and no longer jumps back to earlier text.
- The citation picker shows its keys: with page, as a quote, and in the sentence.
- New papers from the ACL template are set in two columns, as the template says.
- Settings pages moved: Library & PDFs is now Citations & library; Sync & Backup is now
  This project › Backup; citation autocomplete and cite-key display are on Editor only; writing
  language and default citation style are on New projects; Typst version is on New projects as the
  default and on This project › Writing for one project.
- Keyboard shortcuts is now a page of Settings instead of a separate sheet; Help › Keyboard
  shortcuts, ⌥⌘K and Alt+K open it. The list shows fixed keys, and search finds commands by name
  or keys.
- On the Mac, ⌘[ and ⌘] always go Back and Forward, also in the editor. Tab and ⇧Tab change the
  indent there.
- The ⌘K list shows the keys of your computer on Windows and Linux instead of Mac symbols.

### Fixed

- Export shows the file name it really writes: with a version number only when you save a milestone.
- One unreadable value in `settings.toml` no longer resets all other settings to default.
- Account › Email now says the email is printed on title pages; Unpaywall uses the separate email
  under Citations & library.
- Mac: shortcuts whose sign needs Shift on your keyboard work, such as ⌘/ (comment line) and ⌘; on
  a German keyboard.

### Security

- Linux: a D-Bus message with an unknown header field can no longer cut the app off from your keyring
  (RUSTSEC-2026-0724).
- Linux: a single D-Bus message can no longer use up the memory or cut the app off from your keyring
  (RUSTSEC-2026-0740, RUSTSEC-2026-0741).

## [0.10.0] - 2026-12-27

### Added

- Paper Writer for Windows 11, on x64 and ARM64: the same app with Windows title bar, menus,
  shortcuts and wording, installed per user without administrator rights.
- Paper Writer for Linux, on x64 and ARM64: AppImage, `.deb` and `.rpm` with in-app updates, window
  buttons where your desktop has them, and the sign-in in your keyring. Without a keyring you stay
  signed in until you quit; the sign-in is never written to a plain file.
- A warning when a project you open lies in OneDrive, Dropbox or Google Drive.

### Changed

- Projects move between Mac, Windows and Linux: new projects get a `.gitattributes`, and new files can't
  get names that Windows can't store.

### Fixed

- Citations and quotes now fit the document: LaTeX gets the correct command (`\autocite`, `\citep` or `\cite`), quote form and page wording for its bibliography setup and language, passages of 40 words or more become block quotes, and the default citation style in Settings applies to new projects.
- File › Open… (⌘O) and "Open an existing project" in the first-run steps work.
- The sidebar highlight sits in the right place at every interface size.
- Links to web pages open in the browser again.
- Creating a project with GitHub backup on no longer leaves the app unclickable
  until a restart.

### Security

- Overleaf and template import refuse zip files whose entries carry two
  different names.
- Updated the libraries behind zip files, the local database, version history
  and the app window to releases without known vulnerabilities.

## [0.9.0] - 2026-12-25

First public release. Everything below was tested in the release candidates
0.9.0-rc.3 to rc.6.

### Added

- Paper Writer: write a thesis or paper in Typst or LaTeX in one calm, native
  macOS app.
- Live preview with fast Typst rendering and a LaTeX quick-preview loop.
- Research library: import PDFs, search their text, read them beside the draft,
  and keep notes and highlights linked to the text.
- Citation support: BibTeX and CSL styles, the citation studio, and one-click
  export of the bibliography.
- Templates for common thesis formats, including a German university template,
  with a guided start for a new project.
- Version history with named milestones and restore, stored locally.
- GitHub backup: every project gets its own private repository, using the
  GitHub App with access only to the repositories you choose. The sign-in stays
  in the macOS Keychain and updates never ask for your password.
- Export for submission: PDF (including PDF/A), DOCX and LaTeX source.
- On-demand components: Typst engine, TeX Live 2026, thesis fonts, citation
  styles, spelling dictionaries and templates are verified downloads, not part
  of the app bundle.
- Automatic updates through the built-in updater.
- Paper Writer is free and open source under MIT or Apache-2.0.

## [0.9.0-rc.6] - 2026-12-25

### Fixed

- No more Keychain password dialogs after updates or during backups: the GitHub
  and Overleaf sign-ins are now stored through Apple's `security` tool, which
  keeps access across every Paper Writer update. Sign in to GitHub once more
  after updating (Settings › Account › Reconnect).

## [0.9.0-rc.5] - 2026-12-24

### Fixed

- After an update, macOS asks only once whether Paper Writer may use the GitHub
  sign-in in the Keychain, and Paper Writer explains the dialog first. Choosing
  Deny no longer brings the dialog back again and again: backups pause, and
  Settings › Account offers Allow Access….
- The editor shows syntax colours and spelling marks again (release builds
  blocked WebAssembly).
- With Reduce Motion on, a new highlight in a PDF is visible right away.
- Text recovered after a crash is compiled without waiting for the next key.
- Restore, compare and autosave no longer fail while a file is being replaced.
- LaTeX builds a PDF even when a folder name contains `~`, `%` or `#`.
- TeX Live includes the packages for marked changes and PDF/A export; an
  installed TeX Live is offered the update in Settings.

## [0.9.0-rc.4] - 2026-12-23

### Fixed

- A new project no longer reuses the GitHub repository picked during
  onboarding once the first project is bound to it.
- LaTeX can be installed again: TeX Live 2026 is published as an on-demand
  component for Apple silicon and Intel Macs.

## [0.9.0-rc.3] - 2026-12-23

### Added

- Paper Writer: write a thesis or paper in Typst or LaTeX in one calm, native
  macOS app.
- Live preview with fast Typst rendering and a LaTeX quick-preview loop.
- Research library: import PDFs, search their text, read them beside the draft,
  and keep notes and highlights linked to the text.
- Citation support: BibTeX and CSL styles, the citation studio, and one-click
  export of the bibliography.
- Templates for common thesis formats, including a German university template,
  with a guided start for a new project.
- Version history with named milestones and restore, stored locally.
- GitHub backup: push the project to a private repository and pull it on another
  Mac, using the GitHub App.
- Export for submission: PDF, DOCX and LaTeX source.
- On-demand components: Typst engine, thesis fonts, CSL styles and templates are
  verified downloads, not part of the app bundle.
- Paper Writer is free and open source under MIT or Apache-2.0.

### Changed

- Renamed from Thesis Writer. Existing projects, settings and GitHub backups are
  migrated automatically on first launch.

### Fixed

- Nothing yet.

## [0.1.0] - 2026-12-10

Internal pre-release: the first complete build before the public release.
