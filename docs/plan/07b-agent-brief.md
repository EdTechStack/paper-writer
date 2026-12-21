# Issue 7b agent brief · Landing page, Roadmap and Docs site

Read `07b-landing-page.md` first (what and why). This file says who builds what.
Lead branch: created from the merged Issue 7 branch. Design is final (no design agent, no gate 2).

## Shared rules
- **Stack.** `site/` is an Astro project (pnpm, like `ui/`). Pages are `.astro`; interactive parts
  are Solid islands (`client:visible`, never `client:load` unless above the fold). No CSS framework:
  CSS Modules or scoped `<style>`, values only from `site/src/styles/tokens.css`.
- **Tokens.** `tokens.css` = the 30 Paper tokens verbatim (`--font-*`, `--text-*`, `--tracking-*`,
  `--leading-*`, `--font-weight-*`) plus the colours used in the boards, named by role
  (`--c-ink`, `--c-canvas`, `--c-action`, …). Fonts come from `ui/public/fonts` (DM Sans, JetBrains
  Mono, Libertinus Serif), copied by the build, never from a CDN.
- **Exact values.** Never read sizes or colours from a PNG. Design export (absolute, in the lead
  worktree): `$HOME/conductor/workspaces/thesis-app/shanghai/.context/07b/design/`
  - `jsx/<name>.jsx`: Paper JSX with inline styles = the exact values.
  - `png/<name>.png`: reference at 1× (1440 wide), stitched, not downscaled.
  - `assets/`: original image fills and 2× renders of the app window crops (`*@2x.png`).
  - `nodes.tsv`: name → Paper node → file. Workers do not call Paper.
- **Motion.** Springs and timings from `ui/src/design/motion` (overview §8). Every motion has a
  `prefers-reduced-motion` path (no zoom, no autoplay, final frames). No opacity dips when content
  swaps (owner taste); slides and scales instead.
- **Content facts.** Product facts live in `site/src/data/product.ts` (version, DMG size, macOS
  minimum, licence, compile time) and platform states in `site/src/data/platforms.ts`. Sections read
  these; no fact is typed twice. Never write "notarized". Download URL:
  `https://github.com/EdTechStack/paper-writer/releases/latest/download/PaperWriter-mac.dmg`
  (stable name, added to `release-app.yml` by the `downloads` slice).
- **Images.** Only files from the design export `assets/` or app snapshots of the Issue 7 demo.
  Commit one WebP per image at 2× its largest display size (sharp, quality 85; alpha kept) into
  `site/src/assets/<section>/`, never the original PNG. Render with `astro:assets` `<Image>` /
  `<Picture>` (AVIF + WebP, `srcset`, width/height). Add a line per file to `site/ASSETS.md`
  (file, source node, how made). Colours: `tokens.css` roles for site chrome; app-UI mockups (feature
  previews) may use the literal colours from their JSX.
- **Later-input seams.** Hero screen media, feature-menu previews and the tour video are props that
  take `{ poster, sources? }`. With no `sources` the poster shows. Mark the spot
  `// LATER(07b-anim): …`.
- **Checks per slice (site only; skip the cargo/ui checks of the common rules unless you touched
  them).** `pnpm -C site install`, then `pnpm -C site check && pnpm -C site test && pnpm -C site build`,
  then `SITE_PORT=<your port> pnpm -C site snap <data-section…>` (Playwright, 1440×900, writes
  `.context/07b/screens/` in your worktree; `page:/roadmap/` for full pages, `SNAP_SCROLL=` and
  `SNAP_SCALE=2` options). Compare each snap with its reference PNG side by side and list both
  paths in the report. Every section root keeps `data-section="<id>"` and `data-nav="light|dark"`.
  Plus a keyboard-only pass of your slice. Unit tests (vitest) for logic: parsers, state, data.
- **Ownership.** Only touch the paths your slice owns. `site/src/pages/*.astro` and shared files are
  written by the contract; ask the orchestrator in your report if one must change.

## Design (approved, final)
| Board | Node | Used by |
|---|---|---|
| Landing (Desktop) | a2TXB | all landing slices |
| · Global Nav (light) | a2TXC | shell |
| · Hero (copy, laptop stage, download bar) | a2TYG | hero |
| · Templates strip | a2TZ1 | hero |
| · Highlights (header, track, pager) | a2TZG | highlights |
| · Tiles | a2VCU | tiles |
| · Tech grid — editorial v1 (tall centre) | a2VM8 | tech |
| · Downloads & Specs | a2U6F | downloads |
| · Footer (Popcorn) | a2U93 | shell |
| Nav: Features menu (open) · popup | a2UT6 · a2U0M | shell |
| Highlights (7 cards) | a2X9T | highlights |
| Tile open — Research / Notes / Writing / History | a2VDX / a2VFO / a2VHD / a2VJ2 | tiles |
| Laptops (Windows, Mac, Linux) | a2WB5 | hero |
| Roadmap A (coming soon) | a2V0X | roadmap |
| Docs (Getting started) | a2V6U | docs |
| Features menu: preview animations (v2) | a2WB7 | later input (motion spec) |
| Page "Landing Page Animation", frames 1–9 | PaI | later input (hero storyboard) |

## Contract (orchestrator, before wave 1)
1. **Design export** to `.context/07b/design/`: 2× PNG + JSX per section and board above; image
   fills at full size into `assets/` (tile and tech photos, laptops, app window crops), with
   `nodes.tsv` (code, node id, file).
2. **Scaffold** `site/`: Astro + Solid, `tokens.css`, fonts, `BaseLayout` (meta, Open Graph, skip
   link), routes `/`, `/roadmap/`, `/docs/[...slug]`, `/impressum/`, `/privacy/`, `/license/`, each
   importing its section components as stubs that render the reference PNG at low opacity (so every
   slice sees its slot in place). Base path `/paper-writer/`.
3. **Seams:** `data/product.ts`, `data/platforms.ts`, `lib/os.ts` (detect OS, shared switcher store),
   `lib/roadmap.ts` (types + parser stub), `components/Search` interface (Pagefind), `lib/media.ts`
   (poster/sources type).
4. **Tooling:** `pnpm -C site snap`, vitest, Playwright, `astro check`; `pages.yml` builds
   `site/` (Pagefind index after build); a `site` job in `ci.yml` (path-filtered). Delete
   `docs/site`, `scripts/build-site.py`; port `check-docs-links.py` into the site build.

## Slices
| Slice | Wave | Outcome | Owns |
|---|---|---|---|
| shell | 1 | Nav, Features menu, footer, layout chrome | `site/src/components/{nav,footer}/**`, `site/src/layouts/**` (after contract) |
| hero | 1 | Hero, scroll zoom, OS switcher laptops, templates strip | `site/src/components/{hero,templates}/**`, `site/src/assets/hero/**` |
| highlights | 1 | Carousel of 7 cards | `site/src/components/highlights/**`, `site/src/assets/highlights/**` |
| tiles | 1 | Four tiles and their glass sheets | `site/src/components/tiles/**`, `site/src/assets/tiles/**` |
| tech | 1 | "Under the hood" grid | `site/src/components/tech/**`, `site/src/assets/tech/**` |
| downloads | 2 | Downloads, specs, guide search, stable DMG name | `site/src/components/downloads/**`, the asset-name lines in `.github/workflows/release-app.yml` |
| roadmap | 2 | Roadmap page from `ROADMAP.md` | `site/src/components/roadmap/**`, `site/src/lib/roadmap.ts`, `site/src/pages/roadmap/**` |
| docs | 2 | Docs pages, search, fine print pages | `site/src/components/docs/**`, `site/src/components/Search/**`, `docs/user/**`, `site/src/pages/{docs,impressum,privacy,license}/**` |
| fidelity | 3 | Cross-page pixel pass, responsive, performance, a11y | review fixes anywhere, one commit per fix |

### shell
- Nav exactly as a2TXC: 44 px, 1024 px content row, items, OS switcher (segmented, 3 glyphs, on =
  white segment). Light/dark adapts to the section under it (sections declare `data-nav="dark"`);
  the switch is a colour transition, no jump. Sticky, with Apple's blur material.
- Features menu (a2U0M): opens on hover/click/Enter, 780 px panel, five items (Research, Notes,
  Writing, Exports, History) with a resting preview each, footer "Under the hood →" to `#technical`.
  Escape closes, focus returns, arrow keys move. Preview = `media` seam (later input).
- Footer (a2U93): three columns, links wired (`Download` → `#downloads`, Discussions, "Add your
  university" → the template request issue form), giant wordmark cropped as in the design.
- Acceptance: snaps of nav (light + dark), open menu, footer next to the references.

### hero
- Copy, laptop stage and glass download bar as a2TYG. Laptop images from a2WB5; the app frame on
  the screen as a positioned layer so the later animation drops in.
- Scroll zoom: the hero is a sticky stage ~200 vh tall; scroll progress scales the laptop until the
  screen fills the viewport, then releases. Transform/opacity only (GPU), driven by one scroll
  listener with `requestAnimationFrame`, no layout reads per frame. Animation start fires once at a
  progress threshold (prop). Reduced motion: no zoom, poster only.
- OS switcher state from `lib/os.ts`: swaps only the laptop image (a2WB5: Mac, Windows, Linux) and
  the download bar text (`platforms.ts`). The screen content stays the same on every laptop; fit it
  to each laptop's screen rectangle.
- Templates strip (a2TZ1): marquee, pauses on hover and for reduced motion; names from
  `data/templates.ts`, checked against the app's bundled templates/styles.
- Acceptance: snaps at scroll 0, mid-zoom, full zoom; a 60 fps trace of the zoom; OS switch snaps.

### highlights
- Header (a2TZH) and track: 1200 px cards with copy + window crop, content of all 7 cards from
  a2X9T (card 5 has the front Notes window). Window crops are 2× images.
- Slides with the app's spring; autoplay with play/pause (a2U07), pager dots with growing pill,
  swipe and arrow keys, pauses when off screen and for reduced motion.
- Hide "Take the 60-second tour" until the video exists (`LATER(07b-anim)`).
- Acceptance: snap per card, keyboard pass, autoplay stops on focus.

### tiles
- Two rows of photo tiles (a2VCU) with title, line, "Learn more".
- Glass sheet per tile (a2VDX, a2VFO, a2VHD, a2VJ2): dim layer, 1160 px liquid-glass panel,
  header + close, app screenshot, three callouts. Dialog semantics (focus trap, Escape, scroll lock),
  opens with a scale-from-tile spring.
- Acceptance: snaps of the grid and each open sheet.

### tech
- Editorial bento (a2VM8, "A — platform glyphs"): every tile, photo and number as designed. Numbers
  from `product.ts`; the platform tile from `platforms.ts`. Anchor `#technical` (nav "Technical").
- Acceptance: snap of the section; a list of each claim and where it was checked.

### downloads
- Section a2U6F: icon row items link to the DMG, the roadmap items for Windows/Linux, the repo,
  the template list (docs page), the user guide. Search field opens the docs search (Search seam).
  Specs from `product.ts`.
- `release-app.yml`: also upload the DMG as `PaperWriter-mac.dmg` so `releases/latest/download/`
  has a stable name. Anchor `#downloads`.
- Acceptance: snap; link check passes; the workflow change dry-runs in `act` or a YAML test.

### roadmap
- `lib/roadmap.ts`: parse `ROADMAP.md` (format in its header comment): stages in file order,
  `title:`, intro paragraph, items with optional tag, optional `###` groups. Unknown structure fails
  the build with the file line number. Unit tests cover every rule and the real file.
- Page a2V0X: hero with "Download for Mac" / "Follow on GitHub", "In the works" card row (tagged
  `[in progress]` = blue outline), dark CTA, then one list section per remaining stage (groups as
  sub-lists), footer.
- Acceptance: snap vs reference; a test that moving one line in a fixture moves it on the page.

### docs
- Layout a2V6U: header bar with search (⌘K), left nav groups, content column, "On this page",
  breadcrumbs, callout, choice cards, code block, figure with caption, prev/next cards, "Edit this
  page on GitHub". "Was this page helpful?" links to a prefilled GitHub discussion (no tracking).
- Content: pages from the board's nav. Keep and extend `docs/user`; write the missing ones
  (Templates, Citations, Library and reader, Notes and highlights, Importing from Zotero, Overleaf
  import and export, Exporting for submission, Report a bug) from the real app, screenshots from
  Issue 7 deep links.
- Search: Pagefind over docs pages, Search component used by docs header and downloads.
- Fine print: Impressum (Julius Lückefahr, c/o REACH – EUREGIO Start-up Center, Geiststraße 24–26,
  48151 Münster; contact e-mail from `data/product.ts`, filled by the owner), Privacy (no cookies, no tracking, GitHub hosting), License (MIT or Apache 2.0 text).
- Acceptance: snap of Getting started vs reference; every page builds; search finds a word from each.

### fidelity (wave 3)
- Every section side by side with its reference at 1440 px; fix drift.
- Responsive below 1440: Apple's breakpoints (1068 / 734 px) and Apple's patterns (nav collapses to
  a menu, grids stack, carousel cards shrink). No phone boards; the owner reviews in the browser.
- Performance and accessibility budgets from the issue file; landing JS ≤ 60 KB gzip excluding
  media.

## Waves
- Contract → wave 1: shell, hero, highlights, tiles, tech (parallel; all only fill their own
  components) → wave 2: downloads, roadmap, docs → wave 3: fidelity → owner review in the browser
  (`pnpm -C site dev`).
- Later inputs (hero animation, feature previews, tour video, Impressum) are small follow-ups
  after the owner hands them over.
