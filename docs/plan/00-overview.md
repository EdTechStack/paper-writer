# Paper Writer: Technical Overview & Master Plan

> **Renamed from Thesis Writer on 2026-12-09.**

> This is the single source of truth that connects the five implementation issues.
> Every agent working on any issue **must read this file first**, then its own issue file.
> If an issue file contradicts this file, this file wins. If the change is intentional, update this file in the same PR.

| | |
|---|---|
| Product | **Paper Writer**: a desktop app for macOS (public release: Issue 7), Windows (Issue 8) and Linux (Issue 9) that takes a student from *collecting papers*, then *reading & annotating* them, then *writing the thesis in Typst or LaTeX with live preview* and *versioning it safely to GitHub*, all the way to *exporting the final PDF*. |
| Design | Paper file **"Thesis App"**, page **"Full Design"**: https://app.paper.design/file/01M6KMWEXRH83MJCS6E719RBDK/p-7-0 (39 artboards, light mode, macOS 26 style; the pre-2b versions of changed artboards are on page "Before 2b") |
| Language | Rust (all logic) + a thin TypeScript/SolidJS view layer rendered by the OS webview (Tauri 2). See §3 for the rationale. |
| Platform | macOS 14+ first (designed for macOS 26 "Tahoe"). **Windows 11** (Issue 8) and **Linux** (Ubuntu/Fedora, GNOME/KDE; Issue 9) follow with the same design and platform-native window chrome, shortcuts and services. |
| Writing engines | **Typst** (Issues 1–5b) and **LaTeX** (Issue 6: managed TeX Live component, pdfLaTeX/XeLaTeX/LuaLaTeX, parity for app-made projects; Issue 6b: import from folders/GitHub/Overleaf, latexdiff review, PDF/A, fast preview). Until Issue 6 lands LaTeX is visible but disabled ("Coming soon", §7.6). |
| Who codes | 100% AI agents ("vibe coded"). The owner does not read or touch code. Docs must therefore be explicit, testable and self-verifying. |

---

## 0. How to use these documents (agent working agreement)

1. **Read order:** `00-overview.md`, then your issue file, then the referenced Paper artboards.
2. **Design fidelity is non-negotiable.** The Paper file is the spec for every pixel. Before building any screen:
   - Load the Paper MCP guide (`get_guide("paper-mcp-instructions")`), open the file, call `get_basic_info` to map artboard names to IDs.
   - Use `get_jsx` (with `includeNodeIds: false`) and `get_computed_styles` for **exact** values. Never eyeball sizes or colors from screenshots.
   - Use `get_screenshot` only to *verify* your result against the artboard.
   - The artboards show a window (1520×930) floating on a blue gradient. **The gradient and outer drop shadow are presentation only.** The app window *is* the white rounded "Window" frame. Its 8 px inner padding and the inset sidebar card are real.
   - The traffic lights in the design are drawn. In the app they are the **native** macOS traffic lights repositioned to the same place (see Issue 1).
3. **Apple-style motion & feel**: follow `/apple-design` principles (springs, interruptibility, response on pointer-down, reduced-motion fallbacks). The concrete motion system is in §8. Do not invent other easing curves.
4. **Definition of Done (every issue):**
   - All acceptance criteria in the issue are checked off **with evidence** (test output, screenshot path in `.context/`, benchmark numbers).
   - `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, `pnpm -C ui typecheck`, `pnpm -C ui test` all pass.
   - Every screen in the issue's scope was screenshotted from the **running app in `--demo` mode** and compared side-by-side with the Paper artboard. Remaining differences are listed in the PR description.
   - Performance budgets (§9) relevant to the issue are measured and reported.
   - No TODOs left in code that belong to this issue. Work that belongs to a later issue gets `// LATER(issue-N): …`.
5. **Do not re-architect.** Crate boundaries, IPC conventions, on-disk formats and tokens below are contracts between issues. Extend them; don't replace them.
6. **Keep this file current.** When you add an IPC command, a table, a file format field or a token, update the relevant section here.

---

## 1. Product summary (what the design tells us)

The design encodes a lot of product behavior. This is the distilled feature list. Each item maps to an issue.

### 1.1 Information architecture

```
App
├── Launch screen (quote + loader)                                    [00A]
├── Onboarding (8 steps, first run only)                              [11A–11G]
├── Projects home  (All Projects / Theses / Papers & Reports /        [00B, 00D, 00E, 18F–18M]
│                   Archive / All Papers / All Notes / Templates)
└── Project workspace (sidebar is per project)
    ├── RESEARCH
    │   ├── Library          (table + inspector, import, search)      [01A–01C, 01E]
    │   ├── Reading          (queue: in progress / up next)           [01D]
    │   │     └── Reader     (PDF + paper note + margin notes,        [02A, 02B]
    │   │                     highlights view)
    │   └── Notes            (list + editor, search)                  [07A, 07B]
    ├── WRITING
    │   ├── Manuscript       (Typst editor + preview / notes / folder [03A–03G]
    │   │                     pane, document bar, ⌘P, cite autocomplete,
    │   │                     diagnostics; one file at a time, no tabs)
    │   ├── Document Settings (form ⇄ Typst, live preview)            [04A]
    │   └── Citations        (bibliography health, BibTeX)            [08A]
    ├── PROJECT
    │   ├── History          (versions, milestones, diff, restore)    [05A, 05B]
    │   └── Export           (presets, page budget, last exports)     [06A, 09A, 09B]
    ├── OUTLINE              (chapters with progress, while writing)  [03A]
    └── COLLECTIONS          (while in research views)                [01A]
Global overlays: ⌘K search palette [00F], Settings [10A], Project switcher [00E], toasts [09B]
```

The sidebar's lower section is **contextual**: Research views (Library/Reading/Notes) show **COLLECTIONS**. Writing views (Manuscript) show **OUTLINE**. History/Export/Citations/Front Matter show neither (see 04A, 05A, 08A, 09A). Respect this exactly.

### 1.2 Screen → Issue map (all 36 artboards)

| Artboard | Issue | | Artboard | Issue |
|---|---|---|---|---|
| App Icon: Liquid Glass | 1 (dropped 2026-12-05; replaced by the `@_` icons on page "Icon", Issue 6c) | | 03A Write | 2 |
| 00A Launch | 1 | | 03B Write: Notes beside the text | 3 |
| 00B Projects | 1 | | 03C Preview window | 2, 2b |
| 00C New Thesis: Sheet | 1 (replaced by the New Project steps 18F–18M, Issue 11) | | 03D Notes window | 3 |
| 00D Templates | 1 | | 03E Write: Compile error | 2 |
| 00E Project switcher | 1 | | 04A Document Settings | 2, 2b |
| 00F Search: ⌘K palette | 3 (shell in 1) | | 05A History | 4 |
| 01A Library | 3 | | 05B History: Restore confirmation | 4 |
| 01B Library: Dropping PDFs | 3 | | 06A Export Sheet | 2 |
| 01C Library: Add Paper sheet | 3 | | 07A Notes | 3 |
| 01D Reading: Reading queue | 3 | | 07B Notes: Search results | 3 |
| 01E Library: Search results | 3 | | 08A Citations | 3 |
| 02A Read: Paper + Margin Notes | 3 | | 09A Export | 2 |
| 02B Read: Highlights | 3 | | 09B Export: Done | 2 |
| 10A Settings | 1 (shell) + each issue its pane | | 11A–11G Onboarding | 1 (GitHub steps functional in 1; step 7 import in 3) |
| 03F Write: Folder | 2b | | 03G Write: Selecting in the preview | 2b |

### 1.3 Design gaps (not in Paper; specified by us, follow existing patterns)

| Gap | Resolution | Owner |
|---|---|---|
| Onboarding shows **8** progress dots but only 7 screens exist. "You're all set" lists "214 papers imported from Zotero". | Step 7 = **"Bring your papers"** (Zotero / BibTeX / folder of PDFs / Skip), same layout as 11C (option cards). | Issue 3 (Issue 1 builds the step registry so step 7 can be inserted) |
| GitHub device-flow code display | Small sheet on 11E after "Connect GitHub": shows the 8-char code (Geist Mono 28px), "Copied to clipboard", browser opens automatically, spinner "Waiting for GitHub…" | Issue 1 |
| GitHub repository access (GitHub App, 2026-11-09) | Artboard **11F′ Onboarding — GitHub access steps** (below 11F in Paper): two steps on github.com (create the repo, give the app access to only that repo). The user's next step is highlighted and is also the primary button; opened steps get a check + "Open again"; the app continues automatically. Deep link `--screen 11F-browser`. | Issue 1 |
| Settings panes other than **Editor** | Same layout as the Editor pane (section eyebrows, rows with title + subtitle + trailing control). | Each issue |
| Empty states (no projects, no papers, no notes, no highlights) | Centered, 13px muted text + one primary action. Use the "drop zone" dashed style from 01A where dropping applies. | Each issue |
| Offline / download failure | Inline row state "Couldn't download · Retry" (red text `#FF3B30`, Retry as link button). Never a modal. | Issue 1 |
| Dark mode | **Not in v1.** Tokens are structured so a dark theme is a token swap later. Force light appearance (`NSAppearance.aqua`). | Issue 1 |
| Toolbar right-pane switcher in 03A (icons) | Order: **Preview**, **Notes**, **Paper** (reader for the paper under the cursor's citation), **Folder** (project tree, Issue 2b, 03F), **Focus** (hide right pane). | Issues 2/3 |
| LaTeX everywhere | Until Issue 6: visible, disabled, "Coming soon" pill (§7.6). Issue 6 makes it real everywhere (parity matrix in `06-latex.md` §1). | All → 6 |
| University template | The design shows **TU Munich** everywhere. **Replace it with the University of Münster template** (§1.4). Keep the layouts; change the copy. | Issues 1, 2 |

### 1.4 University template: University of Münster (replaces "TU Munich" from the design)

The first-party university template is the **unofficial** University of Münster Typst template by Florian Bohlken: https://github.com/Flibbo/uni-ms-tt (MIT license, Typst package `uni-ms-thesis` 0.1.0, written for Typst 0.13.1, variants `expose`, `bachelor`, `master`). Details of how we package and adapt it are in Issue 1 §6.2.

**Copy replacement rule.** Paper is the layout spec, but every TU Munich reference is replaced as follows. Agents must not "fix" this back to the design copy.

| Where (artboard) | Design copy | Use instead |
|---|---|---|
| 11B About you | University "Technical University of Munich", chip "✓ TU Munich template available", field "Informatics" | "University of Münster", chip "✓ Münster template available", field "Computer Science" |
| 11D Setting up Typst | "TU Munich template · Title page, margins and fonts set up for you" | "Münster thesis template · Title page, margins and fonts set up for you" |
| 11G All set | "Template · TU Munich thesis" | "Template · Münster thesis (unofficial)" |
| 00C New project sheet (now 18I, Issue 11) | Template "TU Munich" | "Uni Münster" |
| 00D Templates | "TU Munich — Master's Thesis" (Default), "TU Munich — Bachelor's Thesis" (University) | "Uni Münster: Master's Thesis" (Default), "Uni Münster: Bachelor's Thesis" (University), plus "Uni Münster: Exposé" (University). Each has a small "Unofficial" pill and a "by Florian Bohlken · MIT" credit line in the template detail. |
| 04A Document Settings | "Template: TU Munich", University "Technical University of Munich", Degree "M.Sc. Informatics", title page in Libertinus Serif | "Template: Uni Münster", University "University of Münster" (fixed by the template), Degree "Master of Science", title page as rendered by the Münster template (New Computer Modern / NCM Sans, centered logo) |
| Demo profile / seed | Lena Hoffmann · TU Munich · Informatics | Lena Hoffmann · University of Münster · Computer Science |

The **"Unofficial"** label must be visible wherever the template is chosen (00C select, 00D card, 04A template select, 11B chip tooltip): "Community template, not endorsed by the University of Münster. Check your examination office's requirements."

---

## 2. Guiding principles

1. **Instant.** Nothing the user does waits on the network or on disk. Show the result optimistically, persist in the background, reconcile later.
2. **Files are the truth; SQLite is a cache.** Everything the user creates lives in the project folder as human-readable, git-diffable files (`.typ`, `.bib`, `.toml`, `.md`). The SQLite DB is a rebuildable index. Deleting `app.db` must lose nothing.
3. **Small by default; download on demand.** The app bundle contains no compiler, no thesis fonts, no dictionaries. These are signed, versioned **components** installed during onboarding or on first use.
4. **Isolation.** The Typst compiler runs in a separate, versioned sidecar process (`tw-typst-engine`). A compiler crash never takes down the UI, and each project can pin its compiler version.
5. **Typed contracts.** Rust is the only place where domain logic lives. The UI is a rendering of Rust state. IPC types are generated (no hand-written TS types for IPC).
6. **One way to do things.** One editor technology (CodeMirror 6) for both `.typ` and notes. One animation system. One list virtualizer. One HTTP client. One error type per crate.

---

## 3. Technology decisions (with rationale)

| Concern | Decision | Why (and what we rejected) |
|---|---|---|
| App framework | **Tauri 2** (Rust core, system WebKit view on macOS, WebView2 on Windows) | (a) The design lives in Paper, which exports **CSS**. A webview reproduces it pixel-exact, including `backdrop-filter` glass, inset hairlines, oklab gradients and SF Pro optical sizes. (b) Smallest possible bundle (~8–12 MB) because WebKit is part of the OS. (c) Agents write TS/CSS extremely reliably. **Rejected: GPUI** (pure Rust, very fast, but no per-element backdrop blur, fast-moving API, much higher agent error rate, larger binary), **egui/iced/Slint** (cannot match the design's typography/material fidelity), **Electron** (100+ MB). All heavy work (compile, render, search, git, PDF, metadata) is Rust, so UI-layer cost is negligible. |
| UI library | **SolidJS + TypeScript + Vite**, plain CSS (CSS Modules) with design tokens as CSS variables | Solid has no virtual DOM and fine-grained reactivity (≈7 KB). Updates touch only the changed text node, ideal for 120 Hz. No Tailwind (keeps CSS 1:1 with Paper's exported styles). |
| Typed IPC | `specta` + `tauri-specta` v2 | Generates `ui/src/ipc/bindings.ts` from Rust. Single source of truth. |
| Text editor | **CodeMirror 6** | Best-in-class performance on large docs, incremental, extensible decorations (cite chips, diagnostics, live-preview markdown for notes). |
| Typst highlighting in editor | `typst-syntax` compiled to **WASM** (`crates/typst-syntax-wasm`, ~300 KB) feeding a CM6 highlighter, incremental per edit | Exact parity with the compiler's parser. (An existing npm package such as `codemirror-lang-typst` may be used *if* it wraps `typst-syntax` and matches the pinned version.) |
| Typst compiler | Sidecar binary `tw-typst-engine` that links `typst`, `typst-pdf`, `typst-svg`, `typst-render`, `typst-ide`, `typst-kit`; one binary **per Typst version**, downloaded on demand | On-demand install (lightweight app), version pinning per project (design: "Pinned compiler · Typst 0.13.1 · sha 8f2c·91ab"), crash isolation, a warm in-memory incremental cache (`comemo`) across edits. Ship the **latest stable Typst at implementation time** (the design shows 0.13.1 as example copy). |
| Preview rendering | Engine renders **changed pages only** to SVG (default) or PNG (fallback for very heavy pages). The UI loads them through a custom URI scheme `twpreview://` | Browser decodes off the main thread, caches by content hash, crisp at any zoom. Only pages in/near the viewport are rendered. |
| PDF reading (papers) | `pdfium-render` + bundled PDFium dylib (~5 MB). Rust renders page **tiles** to PNG (fast compression) at device scale. Text layer (chars + boxes) is extracted once and sent as compact JSON for selection/highlighting | Chrome's PDF engine: fast, robust, permissive license. Rejected: pdf.js (slower, JS heavy), MuPDF (AGPL). |
| Storage | `rusqlite` (bundled SQLite with **FTS5**), WAL mode, one writer actor + read pool | Tiny, fast, built-in full-text search. Rejected: tantivy (+ several MB, overkill). |
| Fuzzy matching (⌘K, autocomplete) | `nucleo-matcher` | Same matcher as Helix: fast, high quality. |
| Git | `git2` (libgit2, `vendored-libgit2`, `https`) | Commit, diff, tag, checkout-paths **and push over HTTPS** (gitoxide still lacks complete push). |
| GitHub auth | **GitHub App** (owned by `EdTechStack`) with **Device Flow**; permissions Contents RW + Administration RW on **only the repositories the user selects**; expiring user tokens (8 h) refreshed silently with the refresh token (no client secret needed for device-flow tokens); tokens in **Keychain** via `keyring` | No embedded secret, no localhost server. Rejected: OAuth App with the `repo` scope (decided 2026-11-09): it grants read/write to *all* of the user's repositories, which the owner found unacceptable. Cost: first-time setup may need one browser step to give the app access to the new repository. |
| HTTP | `reqwest` (rustls, http2, gzip/brotli) | One client, shared, with timeouts and retry policy. |
| Bibliography | `biblatex` crate (parse/write BibTeX); reference *formatting* is delegated to the engine (hayagriva inside Typst) | Avoids shipping hayagriva + CSL styles twice. |
| Spell check | `spellbook` (pure-Rust Hunspell) + dictionaries as components; Typst-aware (skips math, code, labels, cite keys via `typst-syntax`) | Design requirement "Skips math, code and cite keys". |
| Diffing | `similar` (word-level) + a Typst-aware diff markup generator | Powers History "Rendered" diff **and** the "Supervisor review" export with marked changes. |
| Motion | `motion` (Motion One `animate()` with spring) | ~4 KB, real springs, interruptible, from current value. |
| Virtualized lists | `@tanstack/solid-virtual` | Library/Citations/Notes lists stay 120 fps at 10k rows. |
| Logging | `tracing` + rolling file appender in `~/Library/Logs/Paper Writer/` | Debuggable by agents. No telemetry, nothing leaves the machine. |
| Async runtime | `tokio` (multi-thread, used by Tauri) | Standard. |
| Packaging | Tauri bundler + `tauri-plugin-updater` (signed): ad-hoc signed DMG (macOS), NSIS per-user installer (Windows), AppImage/deb/rpm (Linux) | Issues 7 (macOS), 8 (Windows), 9 (Linux); no Apple Developer ID (owner 2026-11-23). |
| Linux (Issue 9) | WebKitGTK 4.1 (Tauri 2 on Linux); pure-Rust Secret Service keyring (`crates/github`, `keyring`) with a session-only fallback and the quiet notice; XDG folders in `tw_core::paths`; helpers in `tw_core::process` (minimal env, process group, `PR_SET_PDEATHSIG`); safe graphics in `crates/app/src/graphics.rs` before the webview starts (DMA-BUF off, then compositing off; never overrides user env; blank-window marker and 8 s show fallback in `window.rs`) | Ubuntu 22.04 build baseline (glibc, WebKitGTK), tested on Ubuntu 24.04/26.04 and Fedora; AppImage, `.deb` and `.rpm` all update in place (AppImage replaces itself; deb/rpm use `pkexec`), `latest.json` entries `linux-<arch>-{appimage,deb,rpm}` and `linux-<arch>`; packages ≤ 100 MB (AppImage) / 20 MB (deb/rpm). |
| LaTeX | Managed **TeX Live** component (TinyTeX-based, signed, missing packages via `tlmgr` on demand) or the user's own TeX installation; passes orchestrated in Rust (`crates/latex-host`, no extra sidecar: TeX already runs out of process); PDF pages rendered by PDFium; SyncTeX for click ↔ source; own LaTeX tokenizer `crates/latex-tools`; engine-neutral facade `crates/doc-tools` | Issue 6. Rejected: Tectonic (XeTeX only, no pdfLaTeX/LuaLaTeX), mandatory MacTeX (GBs). |

### 3.1 Bundle size budget

| Part | Budget |
|---|---|
| Tauri shell + Rust core (stripped, LTO) | ≤ 9 MB |
| PDFium dylib | ≤ 6 MB |
| UI bundle (JS+CSS, gz) + UI fonts (Geist Mono, JetBrains Mono, Libertinus Serif, woff2, Latin subset) | ≤ 1.2 MB |
| **DMG total** (one architecture) | **≤ 18 MB** |
| **Universal DMG** (Apple silicon + Intel; the release download) | **≤ 40 MB** (owner, 2026-12-23: first universal build 33.7 MB) |
| Typst component (engine + thesis fonts + styles), downloaded | ≈ 40 MB installed (matches design copy) |

---

## 4. System architecture

```
┌──────────────────────────────────────────────── Paper Writer.app ─────────────────────────────────────────────────┐
│                                                                                                                      │
│  WKWebView  (ui/, SolidJS)                                                                                           │
│  ┌───────────────────────────────────────────────────────────────────────────────────────────────────────────────┐   │
│  │ Router · Stores (mirrors of Rust state) · Components · CodeMirror 6 · Motion · Virtual lists                  │   │
│  │ ipc/bindings.ts  (generated by tauri-specta)                                                                  │   │
│  └───────────▲───────────────────────────────────────▲──────────────────────────────────────▲────────────────────┘   │
│     commands │ (invoke, typed)          events/channels (push)                    custom URI schemes                  │
│              │                                        │                  twpreview://  twpdf://  twthumb://          │
│  ┌───────────┴────────────────────────────────────────┴──────────────────────────────────────┴───────────────────┐   │
│  │ crates/app  (Tauri host: commands, events, window chrome, menus, URI scheme handlers)                          │   │
│  ├─────────────┬─────────────┬─────────────┬─────────────┬─────────────┬─────────────┬─────────────┬───────────┤   │
│  │ core        │ store       │ components  │ engine-host │ library     │ pdf         │ vcs         │ search    │   │
│  │ domain types│ SQLite+FTS5 │ download/   │ spawns &    │ metadata,   │ pdfium:     │ git2:       │ ⌘K, FTS,  │   │
│  │ project fs  │ index, watch│ verify/     │ talks to    │ import,     │ tiles, text,│ autosave,   │ nucleo    │   │
│  │ thesis.toml │ migrations  │ install     │ engine      │ bibtex,     │ DOI detect  │ versions,   │           │   │
│  │ settings    │             │             │ (protocol)  │ citekeys    │             │ diff, push  │           │   │
│  ├─────────────┴──────┬──────┴─────────────┴──────┬──────┴─────────────┴─────────────┴──────┬──────┴───────────┤   │
│  │ templates (schema, │ typst-tools (typst-syntax:│ github (device flow,   │ spell (spellbook,         │           │   │
│  │ AST-precise edits) │ cites, outline, words,    │ repo API, keychain)    │ typst-aware)              │           │   │
│  │                    │ diff markup)              │                        │                           │           │   │
│  └────────────────────┴───────────────────────────┴────────────────────────┴───────────────────────────┘           │
│                     ▲ stdin/stdout, length-prefixed postcard frames (crates/engine-protocol)                         │
└─────────────────────┼────────────────────────────────────────────────────────────────────────────────────────────────┘
                      │
     ┌────────────────┴─────────────────┐     ~/Library/Application Support/Paper Writer/components/
     │ tw-typst-engine  (per version)   │◄─── typst-engine/0.14.x/  fonts/thesis-1/  dicts/en_US/ …
     │ typst + ide + pdf + svg + render │
     └──────────────────────────────────┘
```

### 4.1 Process & threading model

- **Main thread**: Tauri event loop only. Never block it.
- **Tokio runtime**: all commands are `async`. CPU-heavy work (PDF tiles, FTS indexing, diffs, citekey scans) goes to `tokio::task::spawn_blocking` or a dedicated `rayon` pool (size = cores − 2).
- **DB actor**: one writer thread owning a `rusqlite::Connection` (WAL); a pool of 4 read connections.
- **Engine host**: one engine process per **open project** (max 2 alive; LRU-kill others). Requests are pipelined; compile requests are **coalesced** (if a compile is running, keep only the latest pending one).
- **File watcher**: `notify` + debouncer (150 ms) on the open project folder. Emits `fs://changed` for external edits (e.g. user edits in VS Code), reconciled with open editor buffers.

### 4.2 Repository layout (monorepo)

```
/
├── Cargo.toml                 # workspace; [profile.release] lto="fat", codegen-units=1, strip=true, opt-level=3
├── rust-toolchain.toml        # pinned stable
├── crates/
│   ├── app/                   # Tauri host (bin "paper-writer"); src/commands/*.rs, src/events.rs, src/schemes.rs
│   ├── core/                  # package `tw-core` (`core` collides with Rust's core): domain types, ids, errors, project fs layout, thesis.toml, settings
│   ├── store/                 # SQLite, migrations (embedded SQL files), FTS, file watcher, reindexer
│   ├── components/            # manifest, download (resume), sha256+minisign verify, unpack, registry
│   ├── engine-protocol/       # request/response enums, framing, PROTOCOL_VERSION (shared with engine)
│   ├── engine-host/           # spawn/supervise engine, typed client, coalescing, crash restart
│   ├── typst-engine/          # bin "tw-typst-engine" (separately built & released per Typst version)
│   ├── typst-tools/           # typst-syntax helpers: outline, cite scan, word count, AST edits, diff markup
│   ├── typst-syntax-wasm/     # wasm-bindgen wrapper for editor highlighting/folding
│   ├── templates/             # template package format, registry, config schema, form⇄AST bridge
│   ├── library/               # papers, metadata resolvers, import (PDF/DOI/arXiv/BibTeX/Zotero), citekeys, bib sync
│   ├── pdf/                   # pdfium wrapper: tiles, text layer, metadata, DOI/arXiv detection, thumbnails
│   ├── notes/                 # markdown notes with frontmatter, anchors, backlinks
│   ├── vcs/                   # git2: init, autosave, versions, milestones, diff, restore, push/pull
│   ├── github/                # device flow, REST (repos), keychain
│   ├── search/                # ⌘K aggregation, nucleo, FTS queries
│   └── spell/                 # spellbook + typst-aware tokenization
├── ui/                        # SolidJS app (pnpm)
│   ├── src/
│   │   ├── ipc/               # bindings.ts (GENERATED, do not edit), client wrappers, event hooks
│   │   ├── design/            # tokens.css, typography.css, motion.ts, icons/*.tsx (from Paper SVGs)
│   │   ├── components/        # Button, SegmentedControl, Toggle, Radio, Field, Sheet, Popover, Toast, Pill, …
│   │   ├── shell/             # Window, Sidebar, Toolbar, Router, CommandPalette host, Settings host
│   │   ├── features/          # onboarding/ projects/ library/ reading/ reader/ notes/ write/ frontmatter/
│   │   │                      # citations/ history/ export/ settings/ search/
│   │   └── main.tsx
│   ├── public/fonts/          # woff2 subsets
│   └── vite.config.ts
├── templates/                 # source of first-party Typst templates (published as components)
├── components/                # component build scripts + manifest generator
├── fixtures/                  # demo data (Lena Hoffmann), test theses, sample PDFs (open-access arXiv); `fixtures/demo/seed.rs` = crate `tw-demo`
├── docs/plan/                 # these documents
└── .github/workflows/         # ci.yml, release-app.yml, release-components.yml
```

---

## 5. On-disk formats (contracts)

### 5.1 Global app data

```
~/Library/Application Support/Paper Writer/
├── app.db                     # SQLite: registry + index + FTS (rebuildable)
├── settings.toml              # user settings (human-readable); `general.app_icon` = automatic|white|dark|ink|hyperlink|graphite|vellum (6c)
├── profile.toml               # name, university, field, degree, writing language (from onboarding)
├── components/
│   ├── installed.toml         # what is installed, versions, hashes
│   ├── typst-engine/<ver>/tw-typst-engine
│   ├── fonts/thesis-<n>/…     # Libertinus, New Computer Modern (+ Math, + Sans), FreeMono
│   ├── styles/csl-<n>/…       # CSL styles/locales beyond hayagriva built-ins
│   ├── templates/<id>/<ver>/… # template packages
│   ├── dicts/<lang>/<lang>.{aff,dic}  # spellbook dictionaries (`dict:<lang>`, packed by components/lib/pack-dicts.sh)
│   ├── packages/              # Typst Universe package cache (@preview/*), managed by engine
│   └── cache/font-index.json  # engine's font face index (path+size+mtime keyed), safe to delete
├── blocks/                    # reusable blocks (Issue 12): readable, copyable user data
│   └── <slug>.toml            # one file per block; format below
└── cache/                     # thumbnails, pdf tiles (LRU, max 1 GB), safe to delete
~/Library/Logs/Paper Writer/  # rolling logs (7 days)
Keychain (through /usr/bin/security, so ad-hoc updates never prompt): service "Paper Writer GitHub", account "github:<login>",
  the GitHub App user token (+ refresh token, expiry); service "Paper Writer Overleaf", account "overleaf"
```

On Windows the same tree is `%LOCALAPPDATA%\io.github.edtechstack.paperwriter\` (`%LOCALAPPDATA%\Paper Writer` is where
the installer puts the app), with the logs in `logs\` inside it and the token in the Credential Manager.

On Linux the same files live under the XDG folders (each overridable, relative values ignored):
`$XDG_DATA_HOME/paper-writer` (default `~/.local/share/paper-writer`; `app.db`, `settings.toml`, `profile.toml`,
`components/`, `cache/`), `$XDG_CONFIG_HOME/paper-writer` (default `~/.config/paper-writer`), `$XDG_CACHE_HOME/paper-writer`
(default `~/.cache/paper-writer`), and logs in `$XDG_STATE_HOME/paper-writer/logs` (default `~/.local/state/paper-writer/logs`).
Default projects folder is `~/Thesis`. Secrets go to the Secret Service (GNOME Keyring or KWallet ≥ 6); without one
the sign-in is session-only (never a plain file) and the quiet notice says so. `crates/core/src/paths.rs` owns these
places; no other crate builds platform paths.

**Reusable blocks (`<data>/blocks/<slug>.toml`, Issue 12; `crates/templates/src/blocks/`).** One small TOML file per
block, owned by no project and independent of every inserted copy. The file name is a portable slug of the block name
(`tw_core::names`); files are written atomically (`tw_core::fsutil`), never through a path stored inside a block.

```toml
schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D6"  # ULID
name = "Experience certificate"
syntax = "plain"                    # plain | typst | latex
language = "en"                     # free BCP 47 tag (de-AT is fine)
created = 2026-11-04T16:20:00Z
updated = 2026-11-05T13:36:00Z
text = '''
This is to certify that ⟦Name⟧ served as ⟦Designation⟧ at our school from ⟦Service period⟧.'''

[[fields]]                          # optional; one per ⟦…⟧ field used in the text
name = "Name"                       # no default: inserts the visible ⟦Name⟧ marker
[[fields]]
name = "Designation"
default = "Assistant Teacher"       # "Start with this text"
[[fields]]
name = "Service period"
```

- `plain` text is stored unescaped (what the reader sees) and escaped on render for Typst or LaTeX; `typst` and `latex`
  text is source for its own engine only. `⟦Name⟧` is a field only outside math, code, raw and verbatim text. Straight
  quotes and shorthands (`--`, `---`, `...`, `~`; TeX's `` ` ``, `''`, `\ldots`, `\dots`) are normalized to the
  reader-visible typographic glyphs in the block's language when checking and saving, so normal prose becomes plain.
- `schema` above 1 means "made with a newer version": the file is listed and left alone. Unreadable, too large (over
  1 MB), linked or duplicate-id files are listed as damaged; they are never overwritten or deleted. The folder holds
  200 files without trouble; listing is a single read of the folder.
- Deleting a block moves its file to the Trash; Undo writes the same bytes back under the same file name. Import copies
  good files, copies newer-schema files untouched and refuses damaged ones. Blocks are not in a project's git backup;
  "Show in Finder" and Import are the way to move them. Rejected field markers: `${…}`, `<<…>>`, `{{…}}`, `[[…]]`.

### 5.2 Project folder (a git repository; default parent `~/Thesis/`)

```
masters-thesis/
├── thesis.toml               # project manifest (below)
├── main.typ                  # entry; includes template + chapters
├── template.typ              # project-level template config (form-managed, AST-edited, see Issue 2)
├── chapters/
│   ├── 01-introduction.typ
│   └── 03-retrieval.typ …
├── refs.bib                  # kept in sync with library + citations (Issue 3)
├── figures/
├── notes/
│   └── 01JC…-sequence-vs-token-retrieval.md     # markdown + TOML frontmatter (+++ … +++)
├── library/
│   ├── papers/abernathy2020selecting.toml                 # metadata, reading state, highlights, paper note
│   ├── collections.toml                         # [[collections]] (moved from thesis.toml in Issue 4)
│   └── pdf/3f9a1c…e2.pdf                         # gitignored (stays on this Mac); content-addressed (sha256, first 16 hex)
├── exports/                  # gitignored; exported PDFs/zips + .index.json ("Last exports", `services::export::ExportIndex`)
├── .thesis/                  # gitignored; caches, thumbnails, autosave state, engine scratch;
│                             #   ui.json = { thesis_ui: 2, ui_state: <UI blob>, hints: [..], preview_window: {x,y,width,height,zoom} }
└── .gitignore                # generated: exports/, .thesis/, library/pdf/, .DS_Store
```

History areas (Issue 4 §1.2): **Writing** = everything not listed below, **Notes** = `notes/**`, **Papers** = `library/**` (without `pdf/`) + `refs.bib`. Every commit touches one area; `crates/vcs/src/area.rs` owns the map.

Sharing: not in v1 (Issue 4 revised §10). There is no `.thesis/share.toml`, no collaborator list and no read-only project state; `git` is the only multi-device path.

`thesis.toml` (authoritative schema lives in `crates/core/src/project/manifest.rs`; extend, never rename):

```toml
schema = 1
id = "01JC8ZK6Q3…"                # ULID
title = "When to Retrieve: Adaptive Retrieval for Grounded Language Generation"
short_title = "Retrieval-Augmented LMs"   # sidebar subtitle
kind = "masters-thesis"           # masters-thesis | bachelors-thesis | phd-dissertation | paper | seminar-report | expose
status = "writing"                # writing | submitted | archived
language = "en"                   # en | de | en+de
field = "Computer Science"
due = 2027-02-14
page_limit = 80                   # optional, user-set (the Münster template defines no limit); drives Export "42 of 80 pages"
created = 2026-10-01T09:12:00Z

[engine]
kind = "typst"                    # "latex" reserved (Coming soon)
version = "0.14.1"                # pinned; changed only via Settings › Editor › Compiler "Change…"
main = "main.typ"

[template]
id = "uni-ms-thesis"
version = "0.1.0+tw.1"            # upstream version + our adapter revision
variant = "master"                # expose | bachelor | master

[outline]                         # chapter order + targets; drives sidebar OUTLINE + progress
chapters = [
  { file = "chapters/01-introduction.typ", title = "Introduction", target_words = 2500, done = true },
  { file = "chapters/03-retrieval.typ",    title = "Retrieval Strategies", target_words = 6000 },
]

[vcs]
remote = "https://github.com/lenahoffmann/masters-thesis.git"   # optional
backup = true                     # push to GitHub a few minutes after changes (Issue 4)

[[export.presets]]                # optional; absent = defaults submission (default, PDF/A-2b) / review / source,
id = "submission"                 # written here the first time the user changes the default preset
name = "University submission"
default = true
format = "pdf"                    # pdf | zip
standard = "pdf/a-2b"             # optional
inputs = { tw-mode = "final", tw-link-color = "black" }   # sys.inputs for the export
description = "Archival PDF/A with black links and the signed declaration."
# diff_against = "last-milestone" # review preset (Issue 4); `{base}` in description = the diff base
```

`template.typ` `config` conventions (Document Settings, Issue 2 §6 + Issue 2b §B9): `front-matter.<part>` = document
part on/off; `parts-before` / `parts-after` = arrays of part keys in reading order before / after the main text
(e.g. `("abstract", "toc", "list-of-figures", "list-of-tables", "acknowledgements")` and
`("bibliography", "appendix", "declaration")`), written by `templates::parts` with AST-precise edits (an existing
array keeps its layout and item comments). `template.toml [[front_matter]]` lists the parts in default reading order
with `placement = "before" | "after" | "either"` (+ `side` = default side of an `either` part) and `movable`;
templates render fixed parts in their slot (Münster: abstract + table of contents first; the bibliography, i.e.
`#bibliography(…)` in `main.typ`, always first after the main text, hidden while `front-matter.bibliography` is
off) and drop keys a side forbids. Issue 2 configs (no arrays: movable pages in the key order of `front-matter`,
the declaration at the end while it is last) are migrated on the first `frontmatter_get` with one undoable edit;
templates without `placement` (Issue 2 adapters) keep the key-order rule. `front-matter.toc-depth`,
`front-matter.abstract-languages` (`("en", "de")`); `abstract` = content or
`(en: include "abstract.typ", de: include "abstract-de.typ")`; `appendix` = `include "appendix.typ"` (created from
the template scaffold when the part is switched on; numbered A, B, …); `body-font`, `body-size`, `citation-style`.
Template hooks via `sys.inputs`: `tw-mode` (`final` | `review`), `tw-link-color` (`black` | `accent` | `#rrggbb`),
`tw-front-numbering` (`roman` | `arabic`), and labels: `<tw-front-matter-end>` right before the main text (first
page of the main part), `<tw-back-matter-start>` on the first page after it (with the first part after the main
text, if any).

Engine markers (Issue 2b, protocol v3, details in `engine-protocol` `MarkerBox`): every rendered form value is
`#box[…] <tw-field:KEY>` (from code `[#box(v)#label("tw-field:" + key)]`) or sits between
`metadata("tw-field-start:KEY")` / `metadata("tw-field-end:KEY")`; `<tw-part:KEY>` on the first page of each
part; `<tw-back-matter-start>` on the first page after the main text (`DocumentInfo::back_matter_page`; body words
count only between the two matter labels). The shipped templates label the value itself without a box
(`[#value#label("tw-field:" + key)]`, `templates/uni-ms-thesis/adapter/markers.typ`) so line breaking stays exactly
as without markers, wrap at the place of rendering (title page, declaration; PDF metadata and string code use the
plain value), and put `<tw-part:KEY>` on a `metadata` right after the same odd-page break a chapter heading makes,
so it lands on the part's first page (never on an inserted blank page).

Paper file `library/papers/<citekey>.toml` (authoritative schema in `crates/library/src/model.rs`):

```toml
schema = 1
citekey = "abernathy2020selecting"
title = "Selecting Evidence before Writing Grounded Answers"
authors = [{ family = "Abernathy", given = "Dario" }, { family = "Ferraro", given = "Sven" }]
year = 2020
venue = "NeurIPS"
entry_type = "inproceedings"
doi = "10.5555/2020.5557"
arxiv = "9912.10000"
url = "…"
pages = "4452--4467"
abstract = "…"
collections = ["retrieval"]
added = 2026-10-03T10:00:00Z
bibtex_extra = { publisher = "…" }        # any extra fields preserved round-trip

[[attachments]]
sha = "3f9a1c…e2"; label = "arXiv v4"; pages = 19; primary = false
[[attachments]]
sha = "8b77d0…01"; label = "camera-ready"; pages = 19; primary = true

[reading]
state = "in_progress"                     # unread | in_progress | done
page = 4; max_page = 4; percent = 21
last_opened = 2026-11-07T12:01:00Z; seconds_read = 840
queue_position = 1                        # "Up next" order (optional)

[note]                                    # the 02A left panel ("Paper note")
headline = "RAG — what I take from it"
relevance = "core"                        # core | supporting | background | none
summary = "Combines a pre-trained seq2seq generator…"
questions = [ { text = "Does Lattice-Token help on multi-hop QA…", done = false } ]

[[highlights]]
id = "01JD…"; color = "yellow"; page = 4; created = …
text = "(i) a retriever q(z|x) that returns a short list of passages for the input"
rects = [[72.1, 340.2, 510.0, 352.9], …]   # PDF user-space coordinates
anchor = { prefix = "…It has two parts: ", suffix = " and (ii) a generator" }
section = "§2 Methods"
note = "Retriever = Dune, frozen index — cf. Ballard 2020 @ballard2020twotower"
```

Note file `notes/<ulid>-<slug>.md`:

```markdown
+++
id = "01JC…"
title = "Sequence vs. token retrieval"
kind = "paper"                # paper | idea | supervisor | general
paper = "abernathy2020selecting"        # optional
page = 4                      # optional
pinned = true
tags = []
created = 2026-11-05T10:00:00Z
updated = 2026-11-07T12:00:00Z
[[links]]                     # manuscript anchors ("Used in Ch 3 · §3.1, line 42")
file = "chapters/03-retrieval.typ"
quote = { exact = "the whole output", prefix = "commits to one passage for\n", suffix = ", Tessera" }
line_hint = 24
+++
Lattice-Sequence commits to one retrieved passage… @abernathy2020selecting … [[Tessera reflection tokens]]
- [x] Add Table 3.1 comparing granularity
```

Anchors use **text-quote selectors** (exact + prefix/suffix) plus a line hint, re-resolved on load (fuzzy match on edits). Never store bare line numbers as truth.

### 5.3 `app.db` (index; rebuildable)

Tables (migrations in `crates/store/migrations/NNNN_name.sql`): `projects` (id, path, title, kind, status, engine, due, last_opened, thumbnail_rev, word_count, page_count, chapter_progress_json), `papers` (project_id, citekey, title, authors_text, year, venue, doi, arxiv, reading_state, percent, added, cited_in_json, needs_fix_json), `highlights`, `notes`, `collections`, `components`, `recent_files`, and FTS5 virtual tables `fts_papers(title, authors, abstract, fulltext)`, `fts_highlights(text, note)`, `fts_notes(title, body)`, `fts_manuscript(file, line, text)` (tokenizer `unicode61 remove_diacritics 2` + a trigram table for substring search). Full rebuild for a 300-paper project: target < 3 s.

---

## 6. IPC conventions

- **Commands** live in `crates/app/src/commands/<domain>.rs`, are `#[tauri::command] #[specta::specta] async fn`, named `domain_verb` (e.g. `library_add_paper`, `engine_compile`). They return `Result<T, AppError>`. `AppError` is a serializable enum `{ kind: "NotFound"|"Network"|"Invalid"|"Conflict"|"Engine"|"Io"|"Auth"|"Cancelled"|"Internal", message, detail? }`. The UI maps it to inline error UI (never `alert()`).
- **Events** (Rust → UI) are typed with `tauri-specta` events, named `domain://what` (e.g. `engine://compiled`, `components://progress`, `library://changed`, `vcs://status`). Payloads are small. Large data is fetched via commands or URI schemes.
- **Channels** (`tauri::ipc::Channel<T>`) for streams tied to a request (download progress, import progress).
- **URI schemes** (registered with `register_asynchronous_uri_scheme_protocol`):
  - `twpreview://<project-id>/<page>.svg?h=<hash>`: compiled Typst page (immutable by hash; `Cache-Control: immutable`; `Content-Type` is SVG, or PNG for very heavy pages; a hash the project no longer has is a 404, never a different page). Windows: `http://twpreview.localhost/<project-id>/<page>.svg?h=<hash>`
  - `twpdf://<project-id>/<sha>/<page>/<scale>/<tileX>_<tileY>.png` (512 px tiles, `scale` = zoom × devicePixelRatio with 2 decimals) and `twpdf://<project-id>/<sha>/<page>/low.png` (scale 0.25): paper PDF pages (Issue 3; immutable; the project id locates `library/pdf/<sha>.pdf`). Windows: `http://twpdf.localhost/…`
  - `twthumb://project/<id>?h=…` and `twthumb://paper/<project-id>/<sha>`: thumbnails
  - `twfile://<project-id>/<path>` (Issue 2b): images and PDFs of an **open** project (one with a write session) for the Folder pane's read-only viewer. Read-only, `Cache-Control: no-cache`, `Content-Type` by extension (png/jpg/gif/webp/svg/bmp/tiff/heic/pdf; anything else is a 404). The path is percent-decoded and must stay inside the project root: no `..`, no hidden segments (`.git`, `.thesis`, dotfiles), not under `exports/`, symlinks resolved. Allowed by the CSP in `img-src`, `frame-src` and `object-src`. Windows: `http://twfile.localhost/<project-id>/<path>`
- **Bindings**: `cargo bindings` (alias for `cargo run -p app --features bindings --bin export-bindings`; feature-gated so the bundle never ships it) writes `ui/src/ipc/bindings.ts`. CI fails if the file is stale.
- **UI state**: UI keeps *mirrors* of Rust state in Solid stores, updated by events. Mutations are optimistic: update store → invoke → on error roll back and show inline error.

### 6.1 Writing IPC (as implemented in Issues 2 and 2b)

Conventions for every writing command/event: paths are project-relative with `/`; text positions are **UTF-16 code units** (CodeMirror's unit; the engine protocol uses bytes, converted only in the app's `DocumentStore`); pages are 0-based; page hashes are 32-char hex; file revisions are per file, owned by Rust (+1 per change batch).

| Domain (file in `crates/app/src/commands/`) | Commands |
|---|---|
| Session & documents (`write.rs`) | `write_open` (idempotent; the preview window never calls it a second time), `write_close` (also closes the preview window; a no-op when called from a preview window), `write_ui_state_set` (only the `ui_state` part of `.thesis/ui.json`), `doc_list_files`, `doc_open`, `doc_edit` (change batch with `base_rev`; stale → `Conflict`), `doc_save`, `doc_close`, `doc_resolve_conflict`, `doc_create_file`, `doc_add_figure` |
| Engine & IDE (`engine.rs`) | `engine_compile`, `engine_viewport`, `engine_jump_from_click`, `engine_jump_from_cursor`, `engine_complete`, `engine_tooltip`, `engine_definition`, `engine_document_info`, `engine_restart`, `engine_fonts`, `engine_versions`, `engine_pin_version`, `engine_page_text` (2b: text runs of a page for the selectable preview) |
| Outline & spelling (`outline.rs`) | `outline_get` (chapters + switched-on document parts the user writes, i.e. parts that include a project file, as `parts_before`/`parts_after`, shown in the sidebar OUTLINE in reading order; generated parts like contents/lists/bibliography are not listed), `outline_create_chapter`, `outline_rename_chapter`, `outline_set_target`, `outline_set_done`, `outline_move`, `outline_delete_chapter`, `spell_check`, `spell_suggest`, `spell_add_word`, `spell_ignore_word`, `spell_status` |
| Document Settings (`frontmatter.rs`; ids keep the old name) | `frontmatter_get`, `frontmatter_set_field`, `frontmatter_set_front_matter`, `frontmatter_set_typography`, `frontmatter_set_logo`, `frontmatter_template_options`, `frontmatter_switch_template` |
| Export (`export.rs`) | `export_overview`, `export_run` (background job), `export_set_default_preset`, `export_reveal`, `export_open` |
| Folder pane, bibliography, preview window, hints (`files.rs`, Issue 2b) | `files_tree` (folders first, then files, case-insensitive; hidden `.git`, `.thesis`, `exports/`, `.DS_Store`; `detail` = chapter title / "Document Settings" / "N references" / "Spelling" / item count), `files_create`, `files_rename` (files and folders; chapters keep `thesis.toml [outline]` + the `#include`s in `main.typ` in sync, a moved `main.typ` updates `[engine] main`), `files_trash` (macOS Trash; chapters leave the outline and `main.typ`), `files_reveal`, `files_quick_look` (`qlmanage -p`), `files_open_default`, `files_import` (copies, Finder-style ` 2` suffix), `bib_entries` (project `.bib` files except `library/`, parsed with `biblatex`, cached by content hash), `preview_window_open` / `_close` / `_is_open`, `preview_window_state_get` / `_set` (zoom; the frame is saved by Rust on move/resize), `ui_hints_seen`, `ui_hint_mark_seen` |

Events: `engine://compiled` (pages, humanized diagnostics with quick fixes, `stale` + `built_at` when showing the last successful build), `engine://status`, `engine://package-progress`, `outline://changed`, `doc://external` (reloaded / conflict / deleted), `doc://patched` (Rust-originated edits, applied by open editors as one undoable transaction), `doc://saved`, `export://progress`, `export://finished`. Background services emit them through `Notifier::write_event`.
Issue 2b adds `window://preview { project_id, open }` (Rust, when the preview window opens/closes), `write://cursor` (main window → preview window) and `write://reveal` (preview window → main window), the last two emitted from TS. `fs://changed` also fires right away for every `files_*` change (the watcher reports it again ~150 ms later). **A moved/renamed open file** is announced as `doc://external { path: <old>, kind: "deleted", snapshot }` whose `snapshot.path` is the new path (editors switch to it); `deleted` without a snapshot means the file is gone.

**Preview window (03C).** A `WebviewWindow` labelled `preview-<projectId>` (non-alphanumerics → `_`, capability `preview-*`) loading the app with `#preview-window=<projectId>` (dev and prod). Overlay title bar with its own traffic lights (inset 18/30 → drawn at 20/28 like 03C), light theme, min 420×480, default 720×900 to the right of the main window; frame restored from `.thesis/ui.json` (if still on a connected screen). Closing the main window or the project closes it; ⌘W (predefined *Close Window*) closes the focused window, so with the main window focused the app quits as before Issue 2.

UI seams (`ui/src/features/write/seams.ts`): `registerEditorExtension`, `registerCompletionProvider` (Issue 3 adds the library `@` provider with priority 10), `editorNav`, `cursorSync`, `previewNav`, `registerRightPane` (Issue 3 registers "notes" and "paper"), `diagnosticsUi`, `perfProbe`. Per-project session/compile store: `writeSession(projectId)` in `ui/src/features/write/session.ts`; the preview window uses `followWriteSession(projectId)` instead (subscribes to the engine events and asks for one `engine_compile`, never `write_open`/`write_close`). Preview component contract: `ui/src/features/preview/api.ts` (`variant: "pane" | "window" | "spread"`, `onPageClick` for Document Settings, `initialZoom`/`onZoomChange`/`onPageChange` for the window). Selectable text (2b §B1): visible pages ± 1 get a transparent text layer from `engine_page_text` (cached by page hash; word spans in pt, one `scale()` per page); a click (< 4 px, held back 300 ms so double/triple clicks never jump) goes to the source, a drag selects. Engine wire protocol v3 since Issue 2b (`PageText`, part/field markers): `crates/engine-protocol` (`PROTOCOL_VERSION = 3`).

### 6.2 Research IPC (Issue 3 contracts; see `docs/plan/03-agent-brief.md`)

DTOs live in the domain crates (`library::view`, `library::import`, `library::health`, `notes::view`, `pdf::model`) and are returned unchanged by the commands. Pages are 0-based; PDF geometry is in page points with a top-left origin; `project_id: None` = across all projects (home views All Papers / All Notes).

| Domain (file in `crates/app/src/commands/`) | Commands |
|---|---|
| Library, Reading, highlights (`library.rs`) | `library_list`, `library_paper`, `library_update_paper`, `library_check_citekey`, `library_rename_citekey`, `library_remove`, `library_undo_remove`, `library_set_collections`, `library_collections`, `library_collection_create` / `_update` / `_delete`, `library_export_bibtex`, `library_add_to_project`, `library_merge`, `reading_queue`, `reading_reorder`, `reading_set_state`, `reading_progress`, `highlights_list`, `highlight_create` / `_update` / `_delete`, `paper_note_update`, `cite_candidates` |
| Citations (`citations.rs`) | `citations_list`, `citations_detail`, `citations_fix`, `citations_entry_get`, `citations_entry_save` |
| Reader (`reader.rs`) | `reader_open`, `reader_text_layer`, `reader_find`, `reader_section_at` |
| Import (`import.rs`) | `import_paths`, `import_paste`, `import_lookup`, `import_add`, `import_scan`, `import_detect_zotero`, `import_run` (`project_id: None` = onboarding step 7, staged in `settings.onboarding.library_import` for the first project), `import_retry`, `import_cancel` |
| Notes (`notes.rs`) | `notes_list`, `note_get`, `note_create`, `note_save`, `note_update`, `note_delete`, `note_restore`, `note_move`, `note_export`, `note_titles`, `note_relink`, `notes_window_open` / `_close` / `_is_open` |
| Research settings (`research_settings.rs`) | `pdf_cache_info`, `pdf_cache_clear`, `library_rebuild_index(project_id?)` (10A Library & PDFs; `settings_update` applies `pdf_cache_limit_mb`) |
| Shared (`write.rs`, `palette.rs`) | `doc_replace_text` (cite/quote insertion as a Rust-side edit → `doc://patched`), `palette_search(query, project_id, scope)` (sections Papers/Highlights/Notes/Manuscript + `PaletteItem.extra`) |

Events: `library://changed { project_id, kind, citekeys }`, `import://progress { progress }`, `notes://changed`, `window://notes` (Notes window `notes-<projectId>`, `#notes-window=<projectId>`, capability `notes-*`). Background services emit them through `Notifier::research_event`. `library/collections.toml [[collections]]` (in `thesis.toml` before Issue 4) = `tw_core::project::CollectionDef`; settings `[citations]` / `[library]` = `CitationSettings` / `LibrarySettings`. `app.db` migrations: `0002_library`, `0003_notes`, `0004_search`. UI: shared `~/features/research` (`cite`, `quote`, `insertAtLastCursor`, `citeTarget`, `citeText`, `quoteText`).

As shipped (Issue 3, additive to the contracts above): `ScannedCollection.items` (scan-local item indices; 01F counts the union of selected collections), `PaletteExtra::Paper { citekey, text, matches }` + `PaletteExtra::Quote.page`, `CiteCandidate.reading`; `~/features/research` also has `takeAddPaperPrefill()` / `openAddPaper(prefill)` (the `library.add-paper` action reads the prefill, so a quick fix keeps the unknown key as the new paper's key). Semantics: `refs.bib` holds every library paper (managed part sorted by key) plus foreign entries verbatim below `library::bib::MARKER`, written 300 ms after library changes; Citations numbering = first use in document order; `CitationCounts.cited` = numbered references (in the compiled bibliography), `needs_fix` = issues on cited entries or broken keys (an uncited foreign entry still shows its status but is not counted); renaming a cite key rewrites `@old` in chapters (optional) and always in note bodies + paper notes. PDFium is the prebuilt `bblanchon/pdfium-binaries` (`scripts/fetch-pdfium.sh`, `vendor/pdfium/`, bundled into `Contents/Frameworks`; `TW_PDFIUM_LIB` overrides). Action ids added: `cite.insert` ⇧⌘C (removed again in 3b: citing happens in the editor), `library.add-paper` ⇧⌘A, `library.import-zotero`, `note.new` ⌥⌘N.

---

## 7. Design system (extracted from Paper; use these exact values)

All tokens live in `ui/src/design/tokens.css` as CSS custom properties. Names below are normative.

### 7.1 Color

| Token | Value | Use |
|---|---|---|
| `--c-accent` | `#2F6BEB` | primary buttons, links, cite keys, active nav icon, current line number, carets, progress |
| `--c-accent-soft` | `#EAF0FD` | selected row/card fill, "Add note" pill, selected option card, active tab pill |
| `--c-accent-line` | `#F3F6FD` | editor current-line background |
| `--c-accent-tint-1` | `#7FA3F2` | secondary collection dot, blue highlight |
| `--c-accent-tint-2` | `#B9CBF7` | tertiary collection dot |
| `--c-text` | `#1D1D1F` | primary text |
| `--c-text-strong` | `#000000` | sidebar labels, toolbar titles |
| `--c-text-2` | `#3A3A3C` | secondary text, icons in toolbars, collection labels |
| `--c-text-3` | `#6E6E73` | muted text, subtitles, counts, nav icons |
| `--c-text-4` | `#8A8A8E` | non-essential meta ≥ 11 px only (counts, timestamps); 3.4:1, never body copy |
| `--c-text-meta` | `#6E6E73` | meta that must meet 4.5:1 at any size (eyebrows, small structural labels) |
| `--c-text-5` | `#C7C7CC` | gutter numbers, disabled chevrons, radio rings |
| `--c-dot-off` | `#D1D1D6` | inactive progress dots |
| `--c-bg` | `#FFFFFF` | window/content background |
| `--c-sidebar` | `#F3F4F8` | sidebar card (radius 12, inset hairline `inset 0 0 0 .5px #0000000F`) |
| `--c-canvas` | `#F1F2F6` | preview/history canvas behind pages |
| `--c-fill-search` | `#0000000B` | sidebar search field fill |
| `--c-hairline` | `#00000014` | 0.5 px separators, borders |
| `--c-separator` | `#E5E5EA` | list row separators in sheets/forms |
| `--c-handle` | `#D1D5DE` | split handle grip |
| `--c-track` | `#E8EBF2` | progress tracks |
| `--c-scrim` | `#1D1D1F33` | modal scrim |
| `--c-success` | `#34C759` (dots, toggles) / text `#1F7F37` | "Compiled", "Done", toggles on (5.1:1) |
| `--c-warning-text` | `#A15C00` | "Missing pages", "Missing DOI" (dot `#FF9F0A`) |
| `--c-danger` | `#FF3B30` | error dots, fills, diff deletions (3.6:1, graphics only) |
| `--c-danger-text` | `#D70015` | red **text** ("Couldn't reach Crossref"), 5.4:1 |
| `--c-hl-yellow` | `#FFD43B` (text bg `#FFD43B73`) | highlights |
| `--c-hl-green` | `#5CC882` | highlights |
| `--c-hl-blue` | `#7FA3F2` | highlights |
| `--c-hl-pink` | `#F59AB8` | highlights |
| Syntax | keyword/func `#B04A9B`, string/number `#A35F00`, label `#2E8A7A`, ref/cite `#2F6BEB`, comment `#8A8A8E`, heading = text `#1D1D1F` **700** | editor (03A) |
| Avatar | `linear-gradient(in oklab 160deg, #A9BEF4, #5F86E8)` | user avatar circle |

### 7.2 Typography

| Role | Font | Size / line | Weight / tracking |
|---|---|---|---|
| UI (everything default) | **DM Sans** (bundled variable woff2, OFL; owner 2026-12-03: SF Pro may not be used) | 13/16 | 400; medium = **510**, semibold = **590**, bold 700 (variable weights) |
| Toolbar title | system | 15/18 | 700, −0.01em |
| Toolbar subtitle / meta | system | 11/14 | 400, `--c-text-3` |
| Sidebar item | system | 13/16 | 400 (selected 500) |
| Eyebrow (section labels: RESEARCH, CONTINUE WHERE YOU LEFT OFF, CITE KEY) | **Geist Mono** | 10.5/14 | 400, uppercase, +0.08em, `--c-text-4` |
| Keyboard hints (⌘K, ↩ cite) | Geist Mono | 10.5–11/14 | 400 |
| Code editor | **JetBrains Mono** | 13/22; gutter 12/22 | 400 (headings 700) |
| Cite keys inline (`@abernathy2020selecting`) | JetBrains Mono | 11.5/15 | 400, `--c-accent` |
| Document/quote serif (highlights, PDF quotes, launch quote) | **Libertinus Serif** | quotes 15–16/25; launch 34/44 italic −0.005em | 400 |
| Onboarding title | system | 34/40 | 700, −0.025em |
| Onboarding subtitle | system | 15/22 | 400, `--c-text-3` |
| Sheet big input (working title / DOI) | system | 32/38 (Paper 00C) | 700, −0.022em |
| Card body | system | 13.5/19 | 400, `--c-text-2` |

Fonts shipped in the UI bundle (woff2, Latin + Latin-Ext + punctuation/arrows/⌘⌥⇧↩ subset): Geist Mono 400/500, JetBrains Mono 400/700/400i, Libertinus Serif 400/400i/600/700 (built by `ui/scripts/subset-fonts.sh`, ≈ 334 KB total). Use `font-synthesis: none`, `-webkit-font-smoothing: antialiased`.

### 7.3 Radius, elevation, materials

| Token | Value |
|---|---|
| `--r-page` 2 · `--r-item` 7 · `--r-field` 8 · `--r-row` 9 · `--r-card` 12 · `--r-pop` 14 · `--r-sheet` 16 · `--r-pill` 999 (pills are height/2: 30 → 15, 36 → 18, 40 → 20) |
| `--sh-control`: `0 0 0 .5px #0000001A, 0 1px 3px #0000000F` (toolbar pills: nav arrows, search, tool groups) |
| `--sh-item`: `0 0 0 .5px #00000014, 0 1px 2px #0000000D` (selected sidebar item, white chips) |
| `--sh-primary`: `inset 0 .5px 0 #FFFFFF59, 0 1px 3px #2F6BEB59` (30 px primary buttons) |
| `--sh-primary-lg`: `inset 0 .5px 0 #FFFFFF33, 0 1px 2px #1D3FA033, 0 4px 14px #2F6BEB2E` (40 px onboarding buttons) |
| `--sh-sheet`: `0 0 0 .5px #0000001A, 0 24px 70px #1D1D1F2E, 0 6px 18px #1D1D1F14` (+ scrim `--c-scrim`) |
| `--sh-page`: `0 0 0 .5px #00000014, 0 10px 30px #283C821A, 0 2px 6px #0000000A` |
| **Glass popover** (autocomplete, ⌘K, menus): bg `#FCFCFDEB`, `backdrop-filter: blur(24px) saturate(180%)`, shadow `0 0 0 .5px #0000001F, 0 16px 40px #1E285A2E, 0 2px 6px #0000000F`, radius 14, padding 6 |
| **Glass floating pill** (page pager, selection bar, batch bar): bg `#FCFCFDD1` (selection: `#FFFFFFC7`), same blur, shadow `inset 0 .5px 0 #FFFFFFE6, 0 0 0 .5px #0000001F, 0 10px 28px #1E285A29`, height 36, radius 18 |
| **Glass menu** (project switcher 00E): bg `#FFFFFFF2`, `blur(30px) saturate(180%)`, shadow `0 0 0 .5px #0000001F, 0 12px 40px #1D1D1F24, 0 3px 10px #1D1D1F12`, radius 12 (`--glass-menu-*`, `--sh-glass-menu`, `--r-menu`) |
| **Glass palette** (00F): bg `#FFFFFFEB`, `blur(40px) saturate(180%)`, `--sh-sheet`, scrim `#1D1D1F2E` (`--c-scrim-light`, also 10A) |
| **Toast** (09B): bg `#FFFFFFF2`, `0 0 0 .5px #0000001A, 0 8px 30px #1D1D1F1F, 0 2px 6px #1D1D1F0A`, radius 14, 344 wide |
| More Paper values as tokens: `--c-field` `#F3F4F8` (filled fields/form segmented), `--c-fill-segmented` `#0000000D` (toolbar segmented), `--sh-thumb`/`--sh-thumb-form`/`--sh-thumb-sm` (segmented thumbs), `--sh-toggle-knob(-sm)`, `--sh-select` (10A popup), `--sh-kbd(-sm)`, `--sh-doc-tile`, `--sh-window` (10A panel), `--c-progress-track` `#EEF0F4` / `--c-spinner-track` `#D6E2FB` (11D), `--c-success-soft` `#E8F7EC`, `--c-success-wash` `#F0FAF3` (fresh "Last exports" row, 09B), `--r-control` 10, `--r-tag` 5, `--r-chip` 6, `--r-window` 18, editor `--c-editor-selection` `#2F6BEB29` / `--c-editor-flash` `#2F6BEB1F` (03A, jump-target line flash), `--c-editor-error-line` `#FFF5F4` + `--sh-diag-card` (03E error line and inline diagnostic card). Not drawn in Paper, chosen by us: `--c-fill-hover` `#0000000A`, `--c-accent-hover`, `--c-secondary-hover` |
| `prefers-reduced-transparency`: glass → solid `#FCFCFD`, no blur · `prefers-contrast: more`: hairlines `#00000033`, solid glass, darker meta · `prefers-reduced-motion`: CSS fades off (springs collapse in `motion.ts`) |

### 7.4 Layout metrics (window = 1520×930 in design)

- Window inner padding **8**. Sidebar **244** wide (card radius 12, padding 14/10/12, gap 18 between groups). Nav item height **28**, padding-x 8, gap 8, icon slot 18, count slot 24–40 right-aligned. Collection rows 26 high, 8 px dot.
- Toolbar height **52**, padding L20 R14, gap 14. Controls are 30 high pills.
- Inspector **340** wide, padding-x 24, left hairline. List padding-x 20.
- Editor: document bar 34 (‹ › file history, breadcrumb, "＋ New chapter" / "＋ Add figure" 24 high pills), status bar 30, gutter 44 (pad-right 14), split handle 12 with 4×36 grip.
- Preview pane: canvas radius 12, header 42, page with `--sh-page`, floating page pill bottom 12.
- Sheets: width 680 (New project/Add paper) / 560 (Export) / 460 (Restore), padding-x 40, radius 16, centered at ~15% from top.
- Min window 1100×720. Below 1280 width the inspector collapses into a toggle (toolbar "sidebar right" icon). Below 1180 the sidebar collapses (toolbar icon top-left).
- UI zoom (Issue 5): ⌘+ / ⌘− / ⌘0 scale the window 90–130 % with CSS `zoom` on `#root` (`--ui-zoom`, `design/zoom.ts`, persisted `tw.ui-zoom`). Indicators positioned by `offsetTop/offsetLeft` must convert with `zoomed()`; `--scroll-fade-size` (24 px) drives the `.scroll-fade-y` utility.

### 7.5 Core components (build once in Issue 1; reuse everywhere)

`Button` (primary/secondary/plain/link; sizes 30 and 40; press scale 0.97 on pointer-down), `IconButton`, `ToolbarGroup` (pill containing icon buttons), `NavArrows`, `SegmentedControl` (pill track `#0000000B`, white thumb with `--sh-item`, thumb **slides** with spring), `Toggle` (green `#34C759`, 38×22), `Radio`, `RadioCard` (option card from 11C), `Checkbox`, `TextField` (filled `#F3F4F8`-style and outlined-focused variant from 11B/11F: focus ring `0 0 0 1px #2F6BEB` + soft outer `0 0 0 4px #2F6BEB24` (Paper 11B/11F; token `--sh-field-focus`)), `BigTitleField` (sheet input with 1.5 px accent underline), `Select`/`Menu` (glass popover), `Popover` (anchored, origin-aware), `Sheet` (modal with scrim), `Toast`, `Badge/Pill` (e.g. "Recommended", "Typst", "Ch 2", "Milestone", "NEW"), `Kbd`, `ProgressBar` (3 px), `ProgressDots`, `Spinner` (arc), `SidebarItem`, `SidebarSection`, `Eyebrow`, `EmptyState`, `DropZone` (dashed `#2F6BEB` 1.5 px, radius 12, tinted `#2F6BEB0A`), `VirtualTable`, `Inspector`, `Avatar`, `PaperThumb` (mini page icon from autocomplete: 22×28 with lines; yellow line if highlighted), `DocThumb` (rendered page thumbnail on `--c-canvas` card).

Icons: copy the exact SVG paths from Paper into `ui/src/design/icons/*.tsx` (16×16 viewBox, stroke 1.2, round caps). Do not use an icon font or library.

### 7.6 "Coming soon" pattern (LaTeX until Issue 6)

> Issue 6 removes every LaTeX use of this pattern. The component prop (`comingSoon`) stays for future features.

Disabled element at **45% opacity**, `cursor: default`, no hover, plus a pill: Geist Mono 10px uppercase +0.06em, text `--c-text-3`, bg `#0000000B`, radius 999, padding 2×7, label **COMING SOON**. Tooltip: "LaTeX support is on the way. Typst works today." Applies to: onboarding 11C (LaTeX + Both cards), New Project engine card (18H), LaTeX templates in 00D (ACL, IEEE), "Import from Overleaf", any LaTeX badge on a project card (opening a LaTeX project shows an inline banner instead of the editor). Use `--c-text-3` text and skip the accent color on disabled items.

---

## 8. Motion system (Apple-style; `ui/src/design/motion.ts`)

Springs only for anything spatial. Durations only for pure opacity/color. The full catalogue of what moves (rows A1–D6) is in `05b-motion-pass.md`; it wins where it disagrees with this section. `~/design/motion` is a folder (`core`, `swap`, `zoom`, `flip`, `rows`, `draw`); never import `motion` directly.

| Name | Spec (Motion `animate` spring) | Used for |
|---|---|---|
| `spring.default` | `{ type: "spring", bounce: 0, duration: 0.35 }` (damping 1.0, response ≈ .35) | most UI moves: selection pill in sidebar, segmented thumb, inspector swaps, list reorder |
| `spring.snappy` | `{ bounce: 0, duration: 0.25 }` | popovers, autocomplete, menus, toggles |
| `spring.sheet` | `{ bounce: 0, duration: 0.42 }` | sheets & palette (scale .96→1 + y 8→0 + opacity; scrim opacity 0→1 over 200 ms) |
| `spring.momentum` | `{ bounce: 0.18, duration: 0.4 }` | ONLY after a user drag/flick with velocity (reorder drop, split-handle fling, reading-queue drag) |
| `spring.bouncy` | `{ bounce: 0.2, duration: 0.35 }` | zoom from a control (pager −/+, typed %, ⌘±) in Reader, Paper pane and Preview (FLIP of the content layer from the old size); Select-mode lane (`toggleLane`: lane slides in from −8, vanishes at once on leave; only cells that really move glide, fixed right columns stay) (owner, 2026-12-04) |
| `spring.sidebar` | `{ bounce: 0.28, duration: 0.38 }` | sidebar open and close: one value (`--sb-w`) drives slot width, card slide and an overshoot swing of the content; quick with a visible bounce both ways (owner, 2026-12-04) |
| `fade.fast` | 120 ms ease-out | hover fills, text color |
| `fade.base` | 200 ms ease-out | content cross-fades, preview page swap |

Rules (from `/apple-design`):
1. Feedback on **pointer-down** (buttons scale to 0.97 in 100 ms). Never only on click.
2. Every animation is **interruptible** and starts from the current presentation value (Motion does this; never `@keyframes` for interactive things).
3. Popovers/menus/autocomplete **originate from their trigger** (`transform-origin` at the anchor), enter scale .97→1 + opacity, exit the same path reversed.
4. Sheets enter from slightly below center and exit the same way. Background content does not move (macOS sheets). Scrim fades.
5. Onboarding steps slide horizontally: forward = new page from +40 px right, old to −40 px with opacity; **Back reverses**. Progress dot morphs width 6→18 with `spring.default`.
6. Drag interactions (split handle, reading queue, front-matter reorder) track 1:1 with pointer capture, respect grab offset, rubber-band at limits (`rubberband(overshoot, dim, 0.55)`), release with velocity hand-off into `spring.momentum`, snap target chosen by projected end point (`project(v, 0.998)`).
7. Lists: inserted rows (new paper "NEW") expand height from 0 with `spring.default` and flash `--c-accent-soft` that fades over 1.2 s. Removed rows collapse.
8. Preview updates **never flash**: decode the new page image off-screen (`img.decode()`), then swap in one frame. If layout shifts, keep the scroll anchored to the cursor's paragraph.
9. Only animate `transform`, `opacity`, `filter`/`backdrop-filter` (materialize). Never animate layout properties on large surfaces.
10. `prefers-reduced-motion: reduce` → all springs become 150 ms opacity cross-fades; no slides, no scale, no bounce.
11. Toasts: enter from bottom-right (y 12→0, opacity), auto-dismiss 5 s, pause on hover, swipe-right to dismiss with velocity. Long jobs update one toast in place (`toast.update(id, patch)`: progress → result, e.g. export 09B) instead of stacking new ones.
12. **Never block input; one fading layer.** New content is in the DOM and interactive from the first frame. Where old and new content are similar (inspector content, panes) the leaving view is an inert copy fading on top (`<Swap>`) and the new view stays opaque underneath. Route views and toolbar titles use `ghost={false} fadeIn={false}`: the old content leaves at once and the new one shows at full opacity immediately, moving only by a small `snappy` rise/slide (fastest feel; no old text over a loading view, no jump when a view hides the toolbar).
13. **Allowed layout animations** (one element at a time): palette result list height (A11), row height on insert/remove (`insertRow`/`removeRow`), pane width via a CSS var (`--inspector-slot`, `--editor-w`), the sidebar slot width (A7).
16. **Header subtitles type out** (`<TypeOut>`): once their data is known, on each tab switch (toolbar `replay` = view), 10–22 ms a character, a whole line ≤ 0.4 s; the untyped rest is laid out invisibly (no width change); later in-place changes are instant; reduced motion / instant mode show it at once. Views give no subtitle until their data has loaded.
15. **Toggle glyphs switch in place** (outline ⇄ filled), never as cross-fading twins; segmented/toggle groups do not scale on press (the white thumb slides instead).
14. **Lists:** `flip(container, mutate)` glides rows that stay (`data-flip-key` on the inner row, never on a virtual slot); above 40 moved visible rows the list cross-fades instead. Stagger only on the first open of a card grid (24 ms, max 6).

Primitives (Issue 5b):

| Helper | Use |
|---|---|
| `<Swap key from? transition? fade?>` | keyed cross-dissolve of views, panes, inspector content, toolbar text (A1–A4, C1, C3, C9); `from` = slide hint in px |
| `zoomFrom` / `zoomTo` + `markZoomSource` | drill in from a row/card and back into it (A3, C5); call `markZoomSource(el)` right before navigating |
| `flip` | reorder/filter lists and toast stacks (B1, B3, A12) |
| `insertRow` / `removeRow` | row expands from 0 + accent flash 1.2 s / collapses (B2, B3) |
| `drawCheck` / `paintIn` | completion check stroke 260 ms (D3) / highlight paint-in 180 ms (C6) |
| `createPresence` (`components/lib/presence.ts`) | mount/unmount with enter/exit on the same path; re-open mid-exit continues from the current value; `appear:false` = no enter if open at boot |
| `setMotionTimeScale(n)` / `tapMotion(fn)` | dev slow motion (Motion Lab, Perf HUD) / test hook seeing every `animate()` |

Review motion in the **Motion Lab** (`scripts/dev.sh --demo --screen gallery-motion`): one trigger per catalogue row, slow-motion ×5 and reduced-motion switches.

---

## 9. Performance budgets (measured in CI/bench where possible; reported in every PR)

Reference machine: MacBook Air M2, 16 GB. Reference project: `fixtures/demo` (6 chapters, ~12.5k words, 64 refs, 42 pages, 128 papers, 1,412 highlights, 46 notes).

| Metric | Budget |
|---|---|
| Cold launch to first paint | ≤ 350 ms (launch screen 00A appears only if project load > 400 ms; it fades out as soon as ready) |
| Cold launch to interactive project | ≤ 900 ms |
| Keystroke → editor paint | ≤ 8 ms (never blocked by IPC) |
| Keystroke → updated preview visible | p50 ≤ 60 ms, p95 ≤ 150 ms (design shows "Compiled in 38 ms") |
| Engine warm incremental compile (42 pp) | p50 ≤ 40 ms |
| Engine cold first compile (42 pp) | ≤ 1.5 s (UI shows last cached pages from disk meanwhile) |
| ⌘K: keystroke → results | ≤ 16 ms (1 frame) for 10k items |
| Library: scroll 10k rows | 120 fps, no dropped frames |
| PDF reader: page visible after navigation | ≤ 50 ms (cached tile), ≤ 120 ms cold |
| Import 1 PDF (metadata resolved, online) | ≤ 1.5 s; offline extraction ≤ 200 ms |
| Version save (⌘S) | ≤ 150 ms local; push runs in background |
| Idle memory (app + webview, project open) | ≤ 250 MB; engine process ≤ 300 MB for the reference project |
| Idle CPU | 0% (no polling; timers only for autosave/backup) |
| LaTeX: pause → updated preview, 42 pp, fast preview on | p50 ≤ 1.2 s, p95 ≤ 2.5 s (M1 Pro; `fixtures/latex/bench-thesis`) |
| LaTeX: cold full build, 42 pp, packages installed | ≤ 8 s (UI shows the cached last PDF meanwhile) |
| LaTeX: changed page swap after build | ≤ 1 frame after decode; unchanged pages not re-rendered |
| LaTeX: idle CPU with a project open | 0% (no TeX process alive when idle) |

Mandatory techniques: release profile with LTO; lazy-load route chunks (CodeMirror and reader are separate chunks); virtualize every list > 50 rows; no synchronous IPC on input paths; batch events (≤ 1 per frame per topic); images via URI schemes (not base64 over IPC); cache everything by content hash.

---

## 10. Components (on-demand downloads)

- **Manifest**: `components.json` hosted at a stable URL (GitHub Releases `latest` asset of the app repo, mirrored on GitHub Pages), signed with **minisign** (public key compiled into the app).
  ```json
  { "schema": 1, "components": [
    { "id": "typst-engine", "version": "0.14.1", "protocol": 1, "target": "aarch64-apple-darwin",
      "url": "…/tw-typst-engine-0.14.1-aarch64-apple-darwin.tar.zst", "size": 11534336,
      "installed_size": 31457280, "sha256": "8f2c…91ab", "minisig": "…" },
    { "id": "fonts-thesis", "version": "1", … }, { "id": "styles-csl", "version": "1", … },
    { "id": "template:uni-ms-thesis", "version": "0.1.0+tw.1", "unofficial": true,
      "universities": ["University of Münster", "Universität Münster", "Uni Münster", "WWU Münster", "Westfälische Wilhelms-Universität"],
      "upstream": { "repo": "https://github.com/Flibbo/uni-ms-tt", "commit": "<pinned sha>" },
      "extras": [ { "id": "logo", "url": "https://raw.githubusercontent.com/Flibbo/uni-ms-tt/<pinned sha>/0.1.0/src/Logo_Universit%C3%A4t_M%C3%BCnster.svg", "sha256": "…" } ], … },
    { "id": "dict:en_US", … }, { "id": "dict:de_DE", … } ] }
  ```
- **Install**: resumable download (HTTP Range) to temp, verify sha256 **and** minisign, unpack atomically (`rename` into place), record in `installed.toml`. Progress via channel (bytes, total, phase). Parallel downloads (max 3).
- **Dev mode**: `TW_COMPONENTS_MANIFEST=file:///…/components/dev-manifest.json` lets agents test with locally built engines, no hosting needed.
- *As implemented (Issue 1):* `components/build-dev.sh` writes `components/dist/dev-manifest.json` (`"dev": true`, `file://` URLs); unsigned manifests are accepted only when loaded via `TW_COMPONENTS_MANIFEST` in debug builds (or with `TW_ALLOW_UNSIGNED_DEV=1`). Production verifies `components.json.minisig` and each entry's `minisig` with the key in `crates/components/src/pubkey.rs`. `installed.toml` keys are `<id>@<version>` (engines/templates side by side; fonts/styles keep the newest). Entries may carry `requires`, `packages` (pre-fetched into `components/packages`) and `extras` (`path`, `fallback`). `TW_ENGINE_BIN` overrides the engine binary (dev). End-to-end check: `TW_COMPONENTS_MANIFEST=… cargo test -p components --test e2e_dev_manifest`.
- **GC**: unused engine versions (not pinned by any known project) are removable in Settings.
- **LaTeX**: until Issue 6 the manifest schema reserves `texlive-basic` (not offered). Issue 6 replaces it with `tex:<year>` (TeX Live per target, signed like every component; packages installed on demand into it).

---

## 11. Security & privacy

- No telemetry, no analytics. Network calls only to: GitHub (auth/API/git), Crossref, arXiv, Unpaywall (with the user's email only if they provide one, default none), Semantic Scholar, the components host, Typst Universe (packages).
- GitHub token only in Keychain (Credential Manager on Windows); never written to disk/logs. Git push uses the token via credential callback in memory.
  Items are created and read through Apple's `security` tool (owner decision 2026-12-25, no Developer ID): the
  tool owns them, so ad-hoc signed updates never ask for the Mac password (same as `gh`). Trade-off: any program
  running as the user can read them through the tool. Secrets go to the tool as hex on stdin, never on a command line.
- All downloaded components verified (sha256 + minisign). Engine runs with minimal environment and no network except package downloads (allow-list `packages.typst.org`).
- Tauri capabilities: restrict FS scope to project folders + app data; CSP locked to `self` + custom schemes; no remote content in the webview.
- PDFs are untrusted input: PDFium is fuzz-hardened; render in `spawn_blocking` with timeouts. Metadata from APIs is sanitized (no HTML injection; render as text).

---

## 12. Testing strategy

| Layer | Tooling | What |
|---|---|---|
| Rust unit/integration | `cargo test`, `insta` snapshots, `tempfile` | formats round-trip, citekey generation, bib sync, AST edits, diff markup, git flows (against temp repos), component verify, protocol framing |
| Engine | `cargo test -p typst-engine` with fixture projects | compile, incremental updates, jump/click, autocomplete, export PDF/A |
| Benchmarks | `criterion` (`cargo bench`) | compile latency, search latency, index rebuild, tile render |
| UI unit | `vitest` + `@solidjs/testing-library` with mocked IPC (`ui/src/ipc/mock.ts`) | components, stores, keyboard handling |
| UI visual | running app in `--demo` mode, `scripts/snap.sh <code>…` (`--screen <code> --snapshot <png>`: WKWebView self-snapshot at 1520×930 CSS px, no Screen Recording permission needed) saved to `.context/screens/<issue>/<artboard>.png`, compared with Paper `get_screenshot` of the artboard's "Window" node | design fidelity (agent-driven) |
| End-to-end smoke | `cargo run -p app -- --demo --smoke` scripted flow (opens project, types, compiles, exports, saves version) exiting non-zero on failure; `--scenario=compile-error` adds the 03E check | regression |

`--demo` seeds an isolated data dir (`$TMPDIR/tw-demo/`) with **exactly the content shown in the designs** (Lena Hoffmann, University of Münster (see §1.4), the 4 projects, 128 papers incl. the 10 shown, notes, history v20–v24). The paper PDFs are generated placeholders. This is how every agent verifies screens. Debug builds use the locally built component manifest (`components/build-dev.sh` → `components/dist/dev-manifest.json`) when `TW_COMPONENTS_MANIFEST` is unset, and `--demo` pre-installs the design's components so thumbnails are real.

Every issue also adds **deterministic deep links** for its artboards: `paper-writer --demo --screen <code>` (e.g. `--screen 03E` opens the compile-error state with the diagnostic card visible, `--screen 05B` opens the restore sheet). Time is frozen to the seed date in `--screen` mode, so screenshots are reproducible. Demo variants: `--scenario=compile-error` puts the 03E typo (`@corrigan2024sirg`, chapter 3 line 24) into the Master's thesis as an *unsaved* edit (crash journal), so the first build succeeds and the error shows over "Showing last successful build". Issue 5 turns these into an automated side-by-side comparison against Paper.

---

## 13. Issue plan (big blocks, executed in order)

| # | File | Title | Delivers | Depends on |
|---|---|---|---|---|
| 1 | `01-foundation-shell-onboarding.md` | Foundation, Design System, Projects & Onboarding | workspace, Tauri shell, tokens/components, motion, store, components manager, engine v0 (compile + PDF), templates format + 3 templates, launch, onboarding (all steps incl. GitHub connect & repo creation), projects home, new-project sheet, templates gallery, project switcher, settings shell, demo mode | (none) |
| 2 | `02-writing-typst-engine-preview-export.md` | Writing: Editor, Live Preview, Front Matter & Export | full engine protocol, CodeMirror editor, Typst highlighting, live preview, sync scroll/jump, diagnostics + quick fixes, outline, word counts, spell check, Title & Front Matter (now Document Settings) form⇄code, export sheet & page, presets, PDF/A | 1 |
| 2b | `02b-writing-refinements.md` | Writing refinements (owner review of Issue 2) | **design in Paper first, owner approval, then code**: selectable preview text (click → source, drag → select), compile on every keystroke by default, `@` grouped (references first), no file tabs + document bar (New chapter / Add figure) + Folder right pane, preview in its own window, "Document Settings" rename, exact field ⇄ page mapping, Document Parts before/after the main text | 2 |
| 3 | `03-research-library-reader-notes-citations.md` | Research: Library, Reader, Notes, Citations & Search | library + import (PDF/DOI/arXiv/BibTeX/Zotero), metadata, reading queue, PDF reader with highlights & margin notes, notes, notes beside text, cite autocomplete, citations health + refs.bib sync, ⌘K global search, onboarding step 7 | 1, 2, 2b |
| 4 | `04-history-versioning-github.md` | Saving, History & GitHub Backup (revised 2026-11-22) | autosave per area (Writing / Notes / Papers), ⌘S milestones, history timeline per area, rendered & source diff, restore per area, PDFs kept off GitHub, near-continuous backup, two-Mac sync + conflicts, supervisor-review diff export | 1, 2 (3 for Notes/Papers filters) |
| 3b, 4b, 4c | `03b-…`, `04b-…`, `04c-…` | Owner review fixes | research refinements; history/write/reader fixes | 3, 4 |
| 5 | `05-polish-performance-release.md` | Polish & Performance | full design QA pass, motion polish, perf hardening to budgets, accessibility, error/empty states (icon/release/docs moved to Issue 7, Windows to Issue 8) | 1–4 |
| 5a | `05a-consistency-pass.md` | Consistency pass | rounded mono icons, icon toolbars, filter & sort, bottom bars, DM Sans | 5 |
| 5b | `05b-motion-pass.md` | Motion pass | springs, typed subtitles, select lane, bouncy zoom, Motion Lab | 5a |
| 6 | `06-latex.md` | LaTeX | LaTeX as a first-class second engine for app-made projects: TeX Live component, compile/preview/SyncTeX, editor, Document Settings, templates, onboarding, demo; fixes the red CI first | 5b |
| 6b | `06b-latex-import-review.md` | LaTeX import & review | adopt folder/GitHub/Overleaf, Import LaTeX template, latexdiff rendered diff + Supervisor review, PDF/A, fast preview + budgets (split from 6 on 2026-12-05) | 6 |
| 6c | `06c-app-icon.md` | App icon | the `@_` icon in six artworks (White, Dark, Ink, Hyperlink, Graphite, Vellum); Automatic (White in Light Mode, Dark in Dark Mode) + a picker in Settings › General; `.icon`/`Assets.car`, Dock tile plugin (added 2026-12-09) | 6b |
| 7 | `07-release-open-source.md` | Open Source & First Release (macOS) | public repo (secret scan, license, community files, Discussions, rulesets, security), release pipeline as a matrix (macOS row), updater, docs, launch check; icon from Issue 6c. Public repo = free CI runners for Issues 8/9 | 6c |
| 8 | `08-windows.md` | Windows | Windows 11 x64/ARM64: chrome + Snap Layouts, app menu, Ctrl/AltGr-safe shortcuts, WebView2 differences, platform services, NSIS + updater, CI matrix + snapshot runner (shared groundwork for Linux), public Windows release | 7 |
| 9 | `09-linux.md` | Linux | AppImage/deb/rpm, GNOME/KDE, Wayland/X11, WebKitGTK differences, XDG paths, Secret Service, public Linux release | 8 |
| 10 | `10-security-and-create-freeze.md` | Security alerts & freeze after creating a project | dependency updates, code scanning fixes, stuck sheet layer (PR #37) | 9 |
| 11 | `11-citation-helper.md` | Citation helper and guided New Project | one citation style per document (APA, IEEE, Chicago, Harvard, MLA), chosen by example; New Project in onboarding-like steps with a live page; printed page numbers, copy in the reader → paste as a quote with its citation, correct citations in LaTeX (planned 2026-12-26, main decisions made) | 3, 6 |
| 12 | `12-reusable-blocks.md` | Reusable blocks | save a named block, insert it in any project, fields with Tab, blank Typst document, warning for letters no font can print (planned 2026-12-26, main decisions made) | 2, 6 |
| 13 | `13-own-shortcuts.md` | Your own shortcuts, clearer Settings | Settings split into All projects and This project; change any shortcut by pressing the new keys, on-screen keyboard in the user's layout, one live keyboard map for menus, ⌘K, editor and reader (planned 2026-12-26, main decisions made) | 8, 9 |
| 14 | `14-browser-import.md` | Import from the browser | extension for Chrome-based browsers: one click saves the open paper with PDF and BibTeX into the current project, drop and paste as fallback, set up from the app without a store account (planned 2026-12-26, main decisions made) | 3, 8, 9 |

Each issue is sized for **one orchestrated run** (plan dialogue → Paper → parallel workers → review; see `.claude/skills/orchestrate-issue`). Issues 6–9 run strictly in order (owner 2026-12-05): LaTeX (6, then 6b), then open source + public macOS release, then Windows, then Linux (reuses the Windows groundwork). Going public before Windows/Linux also makes GitHub's runners free for their CI. Issues 2 and 3 can run **in parallel** after Issue 1 if two agents are available. Issue 3's editor integrations (cite autocomplete, notes pane, "Quote in Ch 3") are then done last, after Issue 2 merges. **Issue 2b** (added 2026-11-13 after the owner reviewed Issue 2) runs between 2 and 3 and changes parts of Issue 2 and Issue 3 (no file tabs, Notes/Preview as windows, grouped `@` completion); where they disagree, 2b wins.

### 13.1 Owner setup (one-time, non-code)

Full step-by-step guide: **`owner-setup.md`**. Summary:

| # | What | Needed by |
|---|---|---|
| 1 | Source repo (stays private) + public `EdTechStack/paper-writer-releases` repo, token `RELEASES_TOKEN` | **Postponed** to the first beta (publishing components) |
| 2 | GitHub App with Device Flow (owned by the `EdTechStack` organization; Contents + Administration on selected repos only) → Client ID `Iv23liKmPpwFCztJKtQN` + slug `paper-writer` built into `crates/github/src/config.rs` | ✅ Done 2026-11-09 |
| 3 | minisign key pair for components → public key in app, `MINISIGN_*` secrets | **Postponed** to the first beta (publishing components) |
| 4 | Tauri updater key pair → public key in config, `TAURI_SIGNING_*` secrets | Issue 5 |
| 5 | Apple Developer ID certificate + notarization credentials (`APPLE_*` secrets) | Issue 5 |
| 6 | Final bundle identifier | before the first release (needed now) |

Development never blocks on these: the dev manifest (§10) and unsigned local builds work without any of them. When an agent reaches a step that needs one, it stops, says which item from `owner-setup.md` is missing, and continues with everything else.

### 13.2 Issues 11–14 in parallel (owner, 2026-12-26)

Four orchestrated runs at the same time, each in its own workspace and branch, all started from `main` **after Issue 10 (PR #37)**.
They stay out of each other's way because every shared place has **one owner**. The others make only the small change listed, or
wait for the owner's merge.

| Shared place | Owner | What the others may do |
|---|---|---|
| Shortcuts and commands: `keyboardMap.ts`, `actions.ts`, `menu.rs`, `menuModel.ts`, `ACTIONS` in `search/providers.rs` | 13 | add own commands, one line each |
| Settings: `features/settings/**`, `core/settings.rs` | 13 | add one row or one field with a default |
| New Project, `scaffold.rs`, `CreateProjectParams`, onboarding stage | 11 | 12 adds its blank document only as a template folder |
| Citations and quotes: `research/format.ts`, `libraryProvider.ts`, reader selection | 11 | nothing |
| Paper import: `library/src/import/**`, `services/import.rs`, Add Paper sheet | 14 | 11 adds its optional `first_page` field in `library/src/model.rs` |
| Editor completion with Tab stops, document bar | 12 | 11 changes only the citation picker |
| `bindings.ts` | nobody | never merge by hand: take either side, then `cargo bindings` |
| `i18n/en`, `CHANGELOG.md`, `ROADMAP.md`, this file | all | add own lines only |

- **Merge small and early.** First the steps that change shared ground, in any order: 11 step 1 (one insert function), 13 step 1 (one
  keyboard map), 14's duplicate fix. Every other branch takes `main` in after each of these merges.
- **Issue 13 comes as one pull request** (owner, 2026-12-26), so its key map does not land early. Until then the others add their
  commands to today's `keyboardMap.ts`; whoever merges second moves them into the new map.
- **Nobody waits for a feature.** 13's page "New projects" uses the plain style menu until 11's style picker is merged; 11's New
  Project uses today's settings until that page exists; 14 puts its row into today's Library & PDFs pane. Whoever merges second
  connects the two and says so in the pull request.
- **Machine:** each run has its own `TW_DEV_PORT` and `TW_DEMO_DIR`. Rust builds share one target folder and wait for each other; only
  one Linux box build at a time. The shared target can pass 100 GB and only 61 GB were free on
  2026-12-26: make room before a second run starts.
- **Owner:** one row of boards per issue in Paper. Gates can be answered together, but no issue waits for another issue's gate.

---

## 14. Glossary

- **Component**: an on-demand, signed download (engine, fonts, styles, template, dictionary).
- **Engine**: the `tw-typst-engine` sidecar process for a specific Typst version.
- **Area**: Writing, Notes or Papers. Each has its own history and is restored on its own (Issue 4 §1.2).
- **Autosave (vN.k)**: a git commit made automatically for one area after changes. Labelled `v24.1`, `v24.2`, … per History tab.
- **Milestone (vN)**: a named point the user saves with ⌘S (or from an export), an annotated git tag `milestone/vN` capturing the whole project, optionally with the exported PDF recorded.
- **Backup**: push of commits/tags to the project's own GitHub repository (PDFs are not uploaded).
- **Sharing**: not in v1 (Issue 4 revised §10).
- **Cite key**: BibTeX key like `abernathy2020selecting`, used as `@abernathy2020selecting` in Typst.
- **Anchor**: a text-quote selector that keeps notes linked to a place in the manuscript or a PDF.
