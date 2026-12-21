# Issue 7b status

Lead branch: `shanghai/orchestrate-issue-07b` (workspace `shanghai`, from main 70264c6 = Issue 7 merged).
Brief: `docs/plan/07b-agent-brief.md`. Issue: `docs/plan/07b-landing-page.md`.
Run dir: `shanghai/.context/07b/run`. Design export: `shanghai/.context/07b/design` (png, jsx, assets, nodes.tsv).

## Phase
Gate 1 passed (2026-12-16). Gate 2 skipped: design final in Paper (page "Landing Page"). Contract committed.
All 9 slices merged (2026-12-17). Review done: /code-review high (8 findings: 6 fixed in 2fca9c0, CI
timeout fixed by fidelity, Impressum e-mail open). Site checks: 148 tests, check 0 errors, build ok,
links ok. Lighthouse 100/100/100/100 (landing, roadmap, docs; mobile + desktop); landing JS 48.6 KB gzip.
Phase: owner rounds 2–3 done (feature videos, menus, hero video, OS popover, Impressum e-mail).
Owner asked to open the PR and merge (2026-12-17).

## Owner decisions
- 2026-12-17 request 2: Features menu previews = owner's 5 videos, stage colour = video background;
  menu items open the tile sheets (Exports → Writing); new Highlights hover menu listing the 7 cards
  only; Technical/Roadmap/Docs unchanged.
- 2026-12-17 review 1: hero = whole laptop + bar first, then zoom until the screen width fills the
  viewport (no further), bar slides down out; OS switch instant, no Mac notch on Windows/Linux;
  highlights centred with peeking neighbours, autoplay once in view; sheets fit a laptop without
  scrolling, backdrop clears with the panel, whole tile clickable; tech cells subtle edge hover;
  footer wordmark centred; guide search inline (no popup, no key hints); docs pages without flicker.
- 2026-12-13: site in the app repo (`site/`, Astro), deployed by `pages.yml`.
- 2026-12-16: stick very close to the Paper design. Later inputs: hero screen animation (+ start point),
  feature-menu previews, 60-second tour video. Roadmap from `ROADMAP.md` (in the works: Windows, Linux,
  finishing touches). Responsive by the last agent, no phone boards. OS switcher swaps only the laptop.
  Impressum: Julius Lückefahr, c/o REACH – EUREGIO Start-up Center, Geiststraße 24–26, 48151 Münster;
  e-mail later. Merge Issue 7 first (PR #25 merged 2026-12-16; only CI summary was blocked by billing).

## Slices
| Slice | Wave | Branch | Worktree | Port | Session | State | Last sha |
|---|---|---|---|---|---|---|---|
| shell | 1 | 07b/shell | thesis-app/07b-shell | 4331 | ses_d80b4904bffer0ch4JrWCwH54o | merged (7117083) | 1933e48 |
| hero | 1 | 07b/hero | thesis-app/07b-hero | 4332 | ses_d80b48995ffehRke2VCMmKJfOg | merged | 7655ece |
| highlights | 1 | 07b/highlights | thesis-app/07b-highlights | 4333 | ses_d80b48191ffeQQAc0bvHr9P5BU | merged (5bbbfe4) | c0fee7c |
| tiles | 1 | 07b/tiles | thesis-app/07b-tiles | 4334 | ses_d80b479e5ffeiUJOeO2QH1AbES | merged | 3aa2dad |
| tech | 1 | 07b/tech | thesis-app/07b-tech | 4335 | ses_d80b471f8ffe4fagmyE210mClE | merged (matches a2VM8) | da7acdc |
| downloads | 2 | 07b/downloads | thesis-app/07b-downloads | 4336 | ses_d80a39f2fffeNKHez88kLGtlKN | merged | 72c8ab7 |
| roadmap | 2 | 07b/roadmap | thesis-app/07b-roadmap | 4337 | ses_d80a95d8cffexnHY5CVxz7I02B | merged | 7132e0e |
| docs | 2 | 07b/docs | thesis-app/07b-docs | 4338 | ses_d80a27b33ffepwoLOrwQoQPoSA | merged | bbfc27a |
| fidelity | 3 | 07b/fidelity | thesis-app/07b-fidelity | 4339 | ses_d7f14a4b0ffeOab4ZgDyPrnYwb | merged | 2079351 |
| hero2 | 4 | 07b/hero2 | thesis-app/07b-hero2 | 4341 | ses_d7e5b0bacffe7S7zbZEI6kRGoa | merged | 5943644 |
| highlights2 | 4 | 07b/highlights2 | thesis-app/07b-highlights2 | 4342 | ses_d7e5b07bbffebUVhEPNTANc6ck | merged | cc67342 |
| polish | 4 | 07b/polish | thesis-app/07b-polish | 4343 | ses_d7e5b03b9ffe7fmsBagARX5Zb1 | merged | ddb05c0 |
| search2 | 4 | 07b/search2 | thesis-app/07b-search2 | 4344 | ses_d7e5affd8ffeUWuPKL8PEgZ3Vo | merged | 5e8ca3a |
| menus | 5 | 07b/menus | thesis-app/07b-menus | 4345 | ses_d7c804db7ffelBdzyP10IdJe90 | merged | 097cfc8 |

## Notes
- Contract: Astro 7 + Solid 1.9 (same Solid as the app), tokens.css (Paper tokens + colour roles), fonts
  copied from ui/public/fonts, section stubs at design heights, data seams (product, platforms,
  templates), lib seams (os, roadmap, media), Search stub, snap script (Playwright chromium), site CI
  job, pages.yml on Astro; old docs/site + build-site.py removed. Link check fails until the docs slice
  rewrites `*.md` links between docs pages.
- Windows/Linux laptop images are 1120 px wide (MacBook 2304); owner may regenerate at ~2400 px.
- Review nits for fidelity: hero full-zoom screen is soft (1654 px render scaled ~2×, `will-change`
  kept); docs ToC shows "1." prefixes; nav has no current-page state on Docs/Roadmap; build takes
  ~10 min (AVIF encoding) — cache or trim formats.
- Hero, tiles, docs, highlights reports: snap script lacks query args (`?card`, `?os`, `?sheet`, `?menu`).
- Impressum e-mail set 2026-12-17 (contact.openedtech@gmail.com). Open for the owner: contrast fixes darkened
  #86868b→#6e6e73, #b0702a→#9a5f20, nav #00000080→#00000099 (Lighthouse a11y 100); hero full zoom
  is soft until the screen animation (1654 px render); Windows/Linux laptop photos 1120 px source.
- 2026-12-17 owner round 3: Mac hero screen plays the owner's screen recording (1.5× baked in, starts
  at hero progress 0.08, Mac only, pauses off screen; reduced motion and <735 px keep the first
  frame). Mac: macOS menu bar strip with notch above it; Windows/Linux: video fills the screen, no bar (owner); fill stretches ≤3 %. All nav popovers share `nav/menu.module.css`
  (nav-bar scale: 10 px eyebrow, 12 px text; owner found 17 px too big); OS card centred under the switcher,
  clamped 12 px from the viewport edge.
