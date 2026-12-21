# Issue 7b · Landing page, Roadmap and Docs site

Goal: the public website at `https://edtechstack.github.io/paper-writer/`, built exactly from the
finished Paper design. It replaces the content-only placeholder from Issue 7 (`docs/site`,
`scripts/build-site.py`). Agent split, rules and acceptance: `07b-agent-brief.md`.

Design: Paper file "Thesis App", page **Landing Page**
(`https://app.paper.design/file/01M6KMWEXRH83MJCS6E719RBDK/PaH`). The design is final. Stick to it
to the pixel at 1440 px; take every value from Paper, never from screenshots.

## Decisions (owner, 2026-12-13/16)
- The site lives in the app repo, folder `site/`, built with **Astro** (static HTML, small Solid
  islands only where something moves). Deployed by the existing `pages.yml`.
- Docs pages are generated from `docs/user/*.md`; the Roadmap page from `ROADMAP.md` (repo root).
  Editing those Markdown files is the only way to change docs or roadmap content.
- No cookies, no analytics, no third-party requests (fonts self-hosted). The footer says
  "Cookies (there are none)"; that must stay true.
- Every picture on the site is ours: generated for this site, or a screenshot of the app with the
  fictional Issue 7 demo data. No stock photos, no real papers, no university logos (template names
  are set as text). Never claim the Mac app is notarized.
- Large originals stay out of git. Only web-optimised files are committed.
- 2026-12-16: smaller screens are adapted by the last agent (Apple's patterns), reviewed by the
  owner in the browser; no phone boards. The OS switcher swaps only the laptop (the Laptops board
  has the MacBook, Windows and Linux variants); the screen content stays the same. Impressum:
  Julius Lückefahr, c/o REACH – EUREGIO Start-up Center, Geiststraße 24–26, 48151 Münster (owner
  confirms the address and adds a contact e-mail). Build starts after the Issue 7 PR is merged.

## Pages
| Page | Route | Board |
|---|---|---|
| Landing | `/` | Paper Writer — Landing (Desktop) |
| Roadmap | `/roadmap/` | Paper Writer — Roadmap A (coming soon) |
| Docs | `/docs/<page>/` | Paper Writer — Docs (Getting started) |
| Fine print | `/impressum/`, `/privacy/`, `/license/` | none; Docs page layout, text only |

## Landing, top to bottom
1. **Global nav** (44 px, full width). Logo, Highlights, Features, Technical, Roadmap, Docs, GitHub,
   OS switcher (macOS · Windows · Linux). It adapts to the section behind it (light/dark), Apple
   style. **Features** opens the popup menu (board "Nav: Features menu (open)"): five items, each
   with a preview on the right, footer link "Under the hood".
2. **Hero.** "Paper Writer" eyebrow, "All in one Paper Writer", subline. The laptop stage shows the
   app on the screen, with the glass download bar ("Download for Mac").
   - **Scroll zoom:** scrolling down first zooms smoothly into the laptop until the screen fills the
     view, then the page scrolls on (owner comment on the Hero frame).
   - **Screen animation:** the app animation on the screen starts once the visitor has scrolled a
     little. *Later input from the owner* (page "Landing Page Animation", frames 1–9 are the
     storyboard). Until then the screen shows the static app frame from the design.
   - **OS switcher:** swaps only the laptop: MacBook Pro / Windows laptop / Linux laptop (board
     "Laptops"). The screen content stays the same. Default = the visitor's OS. For a platform that
     is not released, the download bar reads "Follow on GitHub" and links to the roadmap item.
3. **Templates strip.** "Ready for the templates and citation styles your university asks for" and a
   slow marquee of names (ACL, APA 7th, Chicago, Universität Münster, IEEE, MLA, Vancouver), each in
   its own typeface, as in the design. Only names the app really supports.
4. **Highlights.** "Get the highlights." Sliding cards with autoplay, pager dots (active dot grows to
   a pill) and play/pause. The seven cards are on the board "Highlights (7 cards)". "Take the
   60-second tour" is *later input* (video); hide the link until it exists.
5. **Tiles.** Research, Notes, Writing, History: photo tiles, each with one "Learn more" button that
   opens a liquid-glass sheet (boards "Tile open — …"): title, line, app screenshot, three callouts.
6. **Under the hood** (tech grid, editorial v1, tall centre). Big words, photos, little text:
   Typst built in, 38 ms compile, LaTeX when you need it, 18 MB, plain files, Zotero, Overleaf both
   ways, works offline, no account needed, every version backed up to GitHub, "Mac today. Windows and
   Linux next." with platform states, Open source. Every number is checked against the real app.
7. **Downloads, Specs and Guides.** Icon row (Mac · Windows · Linux · Source code · Templates · User
   guide), search field for the user guide, four spec columns (Requires, Runs on, Download, License).
8. **Footer** (dark, giant "Paper Writer" wordmark). The App / The Fine Print / The Community columns.

Feature-menu preview animations (board "Features menu: preview animations (v2)") are *later input*
from the owner. Until then each preview shows its resting frame.

## Roadmap page
Built from `ROADMAP.md`, in the design's styles. "In the works" = the card row (the card with
`[in progress]` is outlined in blue). Every other stage = the eyebrow + big title + item list
section. The dark "Shape what comes next." call to action sits after "In the works". Adding,
moving or removing a line in `ROADMAP.md` is all it takes to change the page.

## Docs
Left navigation by group, "On this page" table of contents, breadcrumbs, callouts, choice cards,
code blocks, screenshots with captions, previous/next links and "Edit this page on GitHub". Search
(⌘K) runs fully in the browser (no server). Pages: everything in the board's navigation, written
from the real app; existing `docs/user` pages are kept and extended.

## Later inputs (owner hands over, then a small follow-up)
- Hero screen animation (and its exact start point).
- Feature-menu preview animations.
- "Take the 60-second tour" video.
- Impressum contact e-mail (name and address are decided).

## Done when
- Every section matches its Paper frame at 1440 px, checked side by side.
- Smooth on a MacBook Air: scroll zoom at 60 fps, no layout shift, reduced motion respected.
- Lighthouse on the landing page: performance ≥ 90, accessibility 100, best practices 100, SEO 100.
- Keyboard only works everywhere (menu, sheets, carousel, search).
- `ROADMAP.md` and `docs/user` changes show up after `pages.yml` runs, with no code change.
