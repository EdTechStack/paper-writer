# Issue 14: Import from the browser

> Read `00-overview.md` first. Requires Issues 3, 8 and 9 (merged). Added 2026-12-26 (owner).
> Runs in parallel with Issues 11 to 13 (rules: overview §13.2).
> Source: `ROADMAP.md` › Up next, **Import from the browser**: "A browser extension that sends the paper you are looking at
> straight into your library." Owner: PDF **and** BibTeX, Chrome-based browsers for now, very easy to use, installation through
> the app if possible; if the page gives no PDF or BibTeX, drag the PDF in and paste the BibTeX.
> Design first: §6 goes to Paper and gets the owner's approval before code. The tests in §1 come before the design.

## Goal (plain words)
- You look at a paper in the browser and **click the Paper Writer icon once**. The paper is in your library, with its PDF and a
  clean BibTeX entry.
- It also works for papers that only your university account can open, because **your browser** fetches the PDF.
- If something is missing, the same panel has one field: **drop the PDF, paste the BibTeX**.
- The app guides through the setup in three steps with pictures. No store account is needed, neither ours nor the user's.

## What exists today
The app already does the hard part. The extension only has to deliver.

| We have | Where |
|---|---|
| DOI, arXiv id, title or BibTeX → full entry (Crossref, arXiv, Semantic Scholar) | `library/src/import/resolve.rs`, `parse.rs` |
| PDF → finds DOI or arXiv id in its text → full entry | `Pipeline::pdf` in `import/pipeline.rs` |
| Metadata or BibTeX **together with** a PDF | `ItemInput::Resolved`, `ItemInput::Imported` |
| Free PDFs from arXiv, Semantic Scholar, Unpaywall | `Resolver::open_access_pdf` |
| Duplicates, offline retry, progress rows, summary toast | `services/import.rs` |

What is missing or in the way (checked in the code 2026-12-26):

| # | Finding | Where |
|---|---|---|
| B1 | Nothing outside the app can hand it a paper: no link type, no local connection. | `crates/app` |
| B2 | **A PDF for a paper that is already in the library is thrown away.** The app says "Already in library", even if that paper has no PDF yet. With the extension this happens all the time. | `Pipeline::pdf` returns `Duplicate` before the PDF is stored |
| B3 | **LaTeX projects are missing in the project list of Add Paper** (opened from All Papers). | `p.engine === "typst"` in `AddPaperSheet.tsx`; the same filter in `LibraryView.tsx`, `controller.ts` |

B2 and B3 are bugs without the extension too. The owner has small fixes done separately (2026-12-26): check `main` first, fix here
only what is left.

## Owner decisions (recommendation first)
**Decided 2026-12-26:** W2, W3 and W4 as recommended; W1: no Chrome Web Store account. The others are confirmed at gate 1.

| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| W1 | How is it installed? | **Without the store.** The app brings the extension along and guides the user: switch on Chrome's "Developer mode", drag the folder in. | Free and without waiting for Google. The price: about a minute instead of two clicks, Developer mode must stay on, and managed computers may forbid it. The store can be added later without changing the extension (§5). |
| W2 | What does a click do? | **Save at once**, then show the result with Undo. While the panel stays open it follows the page by itself, but only shows what it found: saving takes the icon or "Save this paper". | Confirmed 2026-12-27. |
| W3 | Which project? | **The one opened last in the app**, always visible in the panel and changeable there. | Papers belong to a project; there is no shared library. Alternative: ask every time. |
| W4 | Which permissions? | **All websites**, read only while the panel is open. | Owner, 2026-12-27: needed so that the panel follows by itself. Replaces "only the page you click on" and the question about other addresses. |
| W5 | Where does the BibTeX come from? | **DOI or arXiv id → our own lookup.** Then the page's own data, then the PDF. BibTeX that the user pastes is taken as it is. | BibTeX from publishers is often incomplete or badly written. The result is always an entry in `refs.bib`. |
| W6 | Which browsers? | **Chrome and Edge are tested and promised. Search (macOS) is tested and must work.** Other Chrome-based ones are not promised. **Safari: not now** (needs a paid Apple Developer account). | Owner, 2026-12-27. |
| W7 | App is closed | **Saved anyway**, added when the app opens next. The panel says so and offers "Open Paper Writer". | Nothing is lost. Alternative: always start the app, which interrupts reading. |

**Why not simpler without the store?** On Windows and Mac, Chrome accepts extensions from outside only from its own store or as an
"unpacked" folder in Developer mode. An app can't switch that on or skip it
([Chrome's rules](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions)).

---

## 1. Step 0: Prove it first (a few days, throwaway code)
Each of these can change the plan. Write down the results here before design starts.
- [ ] Click on the icon → panel opens **and** the extension may read this page (`action.onClicked` + `sidePanel.open()` +
      `activeTab` together).
- [ ] **Installing without the store**, with five people who don't program: the three steps of §4 in Chrome, Edge and Brave. Does the
      folder drop work on Mac, Windows and Linux? Does Chrome show warnings later? More than one of five gives up → tell the owner
      before going on.
- [ ] A fixed `key` in the manifest gives the same extension id on every computer (the helper accepts only that id).
- [ ] Drag a PDF from Finder, Explorer and the browser's download list onto the panel.
- [ ] Chrome starts our app as helper: Mac (the app is not notarized), Windows, AppImage, `.deb`. Also with a browser from Snap or
      Flatpak, which may block this.
- [ ] PDFs from arXiv, ACM, IEEE, Springer, Elsevier, Wiley and one university login: which work with the page permission only,
      which need the extra question, which don't work.

### Results (2026-12-26, macOS, Chrome 159, throwaway profile)
| Question | Result |
|---|---|
| Click opens the panel and may read the page | **Works** (`action.onClicked` + `sidePanel.open()` + `activeTab`). If the page is still loading, the right to read is lost on the next address: the panel must say "Page is still loading, click again". |
| Fixed `key` → same id | **Works.** The helper gets `chrome-extension://<id>/` as its argument. |
| Chrome starts an ad-hoc signed, not notarized program | **Works** with a small test program built here. Not yet tried with the app from a downloaded disk image. |
| Large PDF | 70 MB in 1 MB pieces: 2.4 s. A 2 MB paper: 0.1 s. |
| Tab that is a PDF | **Works** with the page permission. |
| PDF dropped on the panel | **Works** as a simulated drop. Finder and download list: by hand (owner). |
| No helper | Clear error: "Specified native messaging host not found". |

| Publisher | Entry | PDF with the page permission only |
|---|---|---|
| arXiv, ACL, PLOS, bioRxiv, Frontiers | yes | yes |
| NeurIPS | no DOI on the page; title and authors only | yes |
| ACM, IEEE | yes | yes, with **one address rule each**: no `citation_pdf_url` tag. ACM's rule fits the whole `/doi/` platform. |
| MDPI | yes | no: the PDF lies on another address. With access to all sites it works. The failed fetch does not say which address it was. |
| Taylor & Francis | yes | 403 for the paper tried (it is sold there) |
| Wiley | yes | no: refused, also with access to all sites |
| Elsevier, Oxford, Springer, Nature | not tested | robot check or 503 for the automated browser: by hand (owner) |

### Owner's try and version 2 (2026-12-27)
The owner tried version 1 in Chrome and in **Search** (`github.com/driceroland/Search`, open source, macOS, built on Safari's engine).

| Found by the owner | Answer (proven in version 2 unless it says otherwise) |
|---|---|
| The panel must follow the page by itself; a second click makes no sense | The panel follows tab changes and new addresses. **It only looks; a paper is saved by the icon or by "Save this paper".** Needs access to all sites (changes W4), used only while the panel is open. |
| ScienceDirect: no PDF on the article page. With the PDF open it came, but without an entry | The page has no PDF tag. Now **an opened PDF joins the paper you just looked at**: same number in the address (PII, DOI, arXiv), or opened from that page (`openerTabId`, `referrer`). Proven with ACL, arXiv and NeurIPS; ScienceDirect by the owner. In the app the DOI in the PDF's text must agree, else it is a paper of its own. |
| ScienceDirect's PDF | Works only when fetched inside its own tab (the panel gets a check page). So for an open PDF: its tab first, then the panel. |
| University login, PDF dropped from Finder and from Chrome | Work (owner). |
| Search: "Helper not found" | Search reads the helper folders of Chrome, Chromium, Edge, Brave and Arc, but not the test profile's. It also ignores `key`: **the id comes from the folder's path** (SHA-256 of the real path). The app must register that id as well. |
| Springer | Site was down (owner). Still open. |

For the build: every message has a number and the answer names it (Search returns or loses the first messages of a port; say `hello` again until it is
answered). PDF pieces are **256 KB** (1 MB hangs in Search). The hidden folder `<data>/browser/extension/` is hard to choose in a file dialog.

**Safari:** no side panel, so a popover that closes when you click elsewhere, with "Keep open in a window" for dropping. No native messaging helper: Safari
talks to a small signed part inside the app. Without an Apple Developer account the user must switch on "Allow unsigned extensions" again
[after every start of Safari](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension.md). A test app is built, not yet tried in Safari.

Open: Windows, Linux (AppImage, `.deb`, Snap and Flatpak browsers), Edge, Safari by hand, Springer and Nature.

## 2. Step 1: The app takes papers from the browser
**How they talk:** Chrome's *native messaging*. Chrome starts a small helper and speaks to it directly. No open port, no
password, no server; only our extension is allowed. A local web server was rejected: any website could try to reach it, and
Chrome now asks for permission for such access.

- [ ] **Helper = the app's own program in a second role.** `main.rs` sees the caller (`chrome-extension://<our id>/`) and runs
      the helper **before** the single-instance check, database and window. Nothing extra to build, sign or update.
- [ ] **Handover = a folder**, not a second connection: `<data>/browser/inbox/<id>/` with `item.json` and `paper.pdf`, written
      under a temporary name and then renamed. The app watches the folder, imports, writes `result.json`; the helper waits for it
      and answers the panel. App closed → the item simply stays until the next start (W7).
- [ ] The helper never opens the database. The app writes `<data>/browser/state.json` (projects with id, title, last opened; for
      Typst **and** LaTeX) for the panel's project list.
- [ ] Messages (JSON with `protocol: 1`): `hello`, `save`, `undo`. The PDF comes in pieces (Chrome allows 64 MiB per message to
      the helper and 1 MB back). Unknown version → "Restart your browser
      to finish the update".
- [ ] New `ItemInput` for browser items in the existing pipeline, in the order of W5. Same duplicates, retry, progress and "NEW"
      row as today. `undo` uses `library_remove`.
- [ ] **B2:** paper exists without PDF → attach the PDF: "PDF added to Khan 2018". It exists with the same PDF → "Already in your
      library". Also for PDFs dropped into the app. Fix **B3**.
- [ ] Trust nothing: check the caller's id, accept only content and never file paths, check that it is a PDF (`verify_pdf`),
      200 MB limit as for downloads, limit text lengths, project must exist. Leftovers without `item.json` are deleted after a day.

## 3. Step 2: The extension
In `extension/` (Manifest V3, TypeScript, no framework, the app's design tokens). Permissions: `activeTab`, `scripting`,
`sidePanel`, `storage`, `nativeMessaging`; other addresses only as `optional_host_permissions`.

**A side panel, not the usual small popup.** A popup closes as soon as you click elsewhere, for example to fetch a PDF from
Finder. Dragging would be impossible.

### Finding the paper
- [ ] **Entry:** DOI or arXiv id from the address, the `citation_*` tags (used by publishers for Google Scholar), Dublin Core or
      JSON-LD. Then title, authors and year from the same tags.
- [ ] **PDF**, first match wins:
      1. The tab **is** a PDF → that file. This also covers paid papers: open the PDF, click the icon.
      2. The address in `citation_pdf_url`, fetched by the browser with the user's own login.
      3. It lies on another address → button "Allow PDFs from *pdf.publisher.com*" (once per address).
      4. The app looks for a free version, as today.
      5. The drop field.
- [ ] Only a real PDF counts (`%PDF`). A login page instead → "Open the PDF in the browser, then click again."
- [ ] No rules for single websites at first. Add one only if a big publisher fails in Step 0.

### The panel
- [ ] **Saving** → title, authors, year, small check marks for "Entry" and "PDF" as they arrive.
- [ ] **Saved** → "In *Adaptive Retrieval*" with project menu, cite key, **Undo**, "Show in Paper Writer". Choosing another project
      moves the paper there. New papers go to "To Read", as in Add Paper.
- [ ] **Something missing** → the paper is saved with what was found, and one field asks only for the rest: "Drop the PDF here"
      or "Paste BibTeX, a DOI or a title". Both can be given in any order and belong to the same paper.
- [ ] **No paper on this page** → the same field, empty. PDF or BibTeX alone is enough.
- [ ] **Already there** → says so, offers "Show in Paper Writer", never makes a copy.
- [ ] **App not found** (deleted or moved) → "Open Paper Writer once, then try again". **App closed** → W7.
- [ ] Keyboard: a shortcut for "save this paper" that people can change in Chrome's own shortcut page; the panel works fully with
      keyboard and screen reader.

## 4. Step 3: Setting it up from the app
- [ ] Settings › Library & PDFs (after Issue 13: Citations & library) → row **"Save papers from your browser"** with one button per
      installed browser: "Connect Chrome". Also in onboarding's "Bring your papers", the empty library and the Add Paper sheet.
- [ ] The click writes the helper's registration for that browser, puts the extension into `<data>/browser/extension/` and opens a
      sheet with **three steps and pictures of that browser**:
      1. "Open the extensions page": the address is copied; the app opens it by itself where the browser allows that.
      2. "Switch on Developer mode", with one line why: "Chrome needs this for extensions that don't come from its store."
      3. "Drag this folder onto the page": button "Show in Finder" (Explorer, Files) with the folder selected.
- [ ] The sheet waits for the extension's `hello` and then shows "Connected ✓" by itself, with "Try it with this paper" (an arXiv
      page). Nothing is written before the click; "Disconnect" removes the registration and explains how to remove the extension.
- [ ] **Updates without the user:** each app version brings its matching extension and replaces the folder. The old one sees the new
      version in the answer to `hello` and reloads itself.
- [ ] **When it stops working**, Settings says why, as far as we can know: "No sign of life from Chrome since Monday. Is Developer mode
      still on?" with the three steps again. Chrome switches such extensions off when Developer mode is off.

| System | Where the registration goes (per user, no admin rights) |
|---|---|
| macOS | `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/`, `…/Microsoft Edge/NativeMessagingHosts/` |
| Windows | `HKCU\Software\Google\Chrome\NativeMessagingHosts\<name>`, `HKCU\Software\Microsoft\Edge\…` |
| Linux | `~/.config/google-chrome/NativeMessagingHosts/`, `~/.config/microsoft-edge/NativeMessagingHosts/` |

- [ ] Brave's folders: confirm in Step 0. The list of browsers is one table in Rust.
- [ ] The registration contains the app's full path: refresh it at every start, so it survives updates, a moved app and a renamed
      AppImage. Don't register while the app runs from the disk image.
- [ ] The Windows uninstaller and the `.deb`/`.rpm` removal clean up; a leftover file does no harm.

## 5. Privacy, and the store later
- [ ] The extension reads a page **only when you click**. Data goes to the app on the same computer, nowhere else: no server, no
      statistics. The app's lookups (Crossref, …) stay as today and follow the same settings.
- [ ] The setup sheet and the user guide say what the extension may do and why.
- [ ] Privacy page on the website; `SECURITY.md` gets the helper. The extension has the app's version number.
- [ ] CI builds and tests the extension and puts it into the app's resources. The private half of the `key` is never needed or stored.
- [ ] **Prepared, not built:** a store version would get another id, so the helper's accepted ids are a list. Microsoft's Edge store
      has [no registration fee](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/create-dev-account), Chrome's
      has a one-time fee. If many people fail at Developer mode, this is the way out.

## 6. Design (Paper) and docs
- [ ] Artboards: panel (saving · saved · PDF missing · nothing found · already there · allow address · app missing · app closed) ·
      Settings row (not connected, connected, no sign of life, no supported browser) · setup sheet with three steps for Chrome and
      Edge · onboarding card · extension icon in all sizes.
- [ ] User page "Save papers from your browser", with "Which websites work?". `CHANGELOG.md`; move the item in `ROADMAP.md`.

## Acceptance criteria
- [ ] New user, Chrome installed: from the button in Settings to the first saved paper in **under two minutes**, without help. Four
      out of five people who don't program manage it.
- [ ] After an app update, the extension has the new version after the next click or browser start, without any action.
- [ ] One click on an arXiv page and on an open publisher page: entry **and** PDF in the right project within 5 seconds on a normal
      connection.
- [ ] Test list of 20 real pages (at least 8 publishers, 3 of them behind a login): 16 or more give a complete entry **and** PDF with
      at most two clicks; the other four can be completed with drop and paste. The list and results are in the user guide.
- [ ] Any PDF open in a tab can be saved with one click, except local files, which can be dropped.
- [ ] Dropping a PDF and pasting BibTeX, in either order, gives **one** paper with both.
- [ ] Saved while the app was closed: there after the next start, exactly once. Same if the app or browser is quit in the middle.
- [ ] Saving the same paper twice gives one paper. Saving it again with the PDF adds the PDF.
- [ ] Another extension or a website can't reach the helper; wrong, huge or broken messages change nothing (tests).
- [ ] Works on macOS, Windows and Linux with Chrome and Edge, after an app update and after moving the app.

## Non-goals
Firefox, Safari (later, with an Apple Developer account), phones, saving whole web pages, many papers at once from a search result, reading or marking in the browser,
citing into Google Docs, getting around paywalls, choosing collections or tags in the panel.

## Risks
- **Publishers change their pages** and some block automatic downloads. That is why "open the PDF, click again" and the drop field
  are part of the plan, not an emergency exit.
- **Developer mode is the weak point.** It looks technical, university computers may block it, and Chrome could tighten the rules
  again. The app must be complete without the extension; dropping and pasting in the app always works.
- The Mac app is not notarized: if macOS stops Chrome from starting the helper, this issue needs a paid Apple developer account
  first. Tested first in Step 0 for that reason.
- Browsers from Snap or Flatpak may not reach the app or open its hidden folder. If so: say it in the Settings row instead of failing silently.
