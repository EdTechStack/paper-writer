# Changelog

All notable changes to Paper Writer are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Paper Writer for Windows 11, on x64 and ARM64: the same app with Windows title bar, menus,
  shortcuts and wording, installed per user without administrator rights.
- A warning when a project you open lies in OneDrive, Dropbox or Google Drive.

### Changed

- Projects move between Mac and Windows: new projects get a `.gitattributes`, and new files can't
  get names that Windows can't store.

### Fixed

- File › Open… (⌘O) and "Open an existing project" in the first-run steps work.
- The TeX pack holds the packages that marked-change PDFs and PDF/A export need.
- The sidebar highlight sits in the right place at every interface size.

## [0.9.0-rc.5] - 2026-12-24

### Fixed

- After an update, macOS asks only once whether Paper Writer may use the GitHub
  sign-in in the Keychain, and Paper Writer explains the dialog first. Choosing
  Deny no longer brings the dialog back again and again: backups pause, and
  Settings › Account offers Allow Access….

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
