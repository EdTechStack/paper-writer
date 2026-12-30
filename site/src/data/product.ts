/**
 * Product facts shown on the site. One place only: sections import these.
 * `tests/product.test.ts` checks them against the app sources (tauri.conf.json, product.rs).
 * Never write "notarized": Mac builds are ad-hoc signed (Issue 7).
 */
export const product = {
  name: "Paper Writer",
  repo: "EdTechStack/paper-writer",
  repoUrl: "https://github.com/EdTechStack/paper-writer",
  discussionsUrl: "https://github.com/EdTechStack/paper-writer/discussions",
  issuesNewUrl: "https://github.com/EdTechStack/paper-writer/issues/new",
  releasesUrl: "https://github.com/EdTechStack/paper-writer/releases",
  /** Stable asset name uploaded by release-app.yml (downloads slice). */
  macDownloadUrl: "https://github.com/EdTechStack/paper-writer/releases/latest/download/PaperWriter-mac.dmg",
  /** Linux asset names carry the version, so this is pinned to a published release (the app updates itself). */
  linuxDownloadBase: "https://github.com/EdTechStack/paper-writer/releases/download/v0.11.0/PaperWriter_0.11.0_",
  license: "MIT or Apache 2.0",
  macosMinimum: "14.0",
  macArch: "Apple silicon and Intel",
  /** Universal DMG size, rounded (v0.11.0: 40,030 KiB). The release gate is 40 MB. */
  downloadMb: 39,
  /** Typical incremental Typst compile shown in the app status bar (demo thesis). */
  compileMs: 38,
  /** Impressum (German law). */
  legal: {
    name: "Julius Lückefahr",
    careOf: "c/o REACH – EUREGIO Start-up Center",
    street: "Geiststraße 24–26",
    city: "48151 Münster",
    country: "Germany",
    email: "contact.openedtech@gmail.com",
  },
} as const;
