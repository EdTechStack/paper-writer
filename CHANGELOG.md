# Changelog

All notable changes to Paper Writer are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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

- One unreadable value in `settings.toml` no longer resets all other settings to default.
- Account › Email now says the email is printed on title pages; Unpaywall uses the separate email
  under Citations & library.
- Mac: shortcuts whose sign needs Shift on your keyboard work, such as ⌘/ (comment line) and ⌘; on
  a German keyboard.

### Security

- Linux: a D-Bus message with an unknown header field can no longer cut the app off from your keyring
  (RUSTSEC-2026-0724).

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
