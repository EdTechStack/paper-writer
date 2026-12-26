# Issue 12: Reusable blocks: write it once, insert it anywhere

> Read `00-overview.md` first. Requires Issues 2 and 6 (merged). Added 2026-12-26 (owner).
> Runs in parallel with Issues 11, 13 and 14 (rules: overview §13.2).
> Source: [Discussion #21](https://github.com/EdTechStack/paper-writer/discussions/21): people who write CVs and
> experience certificates in Bangla or English repeat the same fields, and "a writer only edits what changed". The
> suggestion was to **start very small: save one named block, insert it into a new document**.
> Design first: the visible changes in §5 go to Paper and get the owner's approval before code.

## Goal (plain words)
- A writer selects a paragraph they keep retyping (author bio, methods paragraph, standard declaration), saves it as a
  **block** with a name, and inserts it into any other project with two clicks.
- A block can have **fields**, such as *Designation* or *Service period*. After inserting, Tab jumps from field to field,
  and only those words need typing.
- A field nobody filled in is **never exported unnoticed**.

## What exists today
| We have | What it does | Why it is not enough |
|---|---|---|
| Templates (`crates/templates`) | Layout, title page and chapters of a **new** project | Sets up a whole document. You can't save your own text into it. |
| Document Parts (abstract, declaration, …) | Switch parts on or off and reorder some | Fixed list per template; the text lives in one project |
| `[[fields]]` in `template.toml` + profile | Name, university, title filled into the title page | Only for the title page |
| Editor completion with Tab stops (`completion/snippet.ts`) | Tab jumps through the fields of a Typst or LaTeX command | Only built-in commands. **We reuse this for block fields.** |

So the answer to the question in the discussion is: templates yes, reusable blocks no.

Two findings (checked 2026-12-26 with the Typst 0.15.1 engine):
- **Letters without a font print as empty boxes, with no warning.** The bundled fonts lack some symbols and whole scripts (an
  author's name in Chinese, for example), and "Use system fonts" is off by default. With system fonts on, the same text prints
  correctly on the Mac.
- **There is no blank Typst document.** "Blank LaTeX" exists; Typst always starts with a title page and a table of
  contents. A one-page letter can't be made without editing code.

## Owner decisions (all made at gate 1, 2026-12-26)
Scope: **all three steps in one run**. B1, B2, B3, B5 and B7 as recommended. Changed or added at gate 1:
- **Languages:** English and German only, "no other languages for now". No Bangla work, test or docs. The warning for missing
  letters stays, because it is about any letter a font lacks.
- **B4, field defaults:** a field starts **empty** (marker, warning until filled). A switch per field, **Start with this text**, keeps the
  selected words as its default. Reason: an old name must never be exported unnoticed.
- **Save as Block…** is only in menus (Edit, ⌘K, block menu); nothing pops up at the selection.
- **Export with empty fields** asks first and can go on anyway.
- **One + button** (gate 2 feedback, 2026-12-26): New chapter, Add figure and Insert block share one + button and one menu in the document
  bar. Where §1 and §5 speak of a button next to Add figure, this wins.
- No push and no pull request without the owner's word.

| # | Decision | Recommendation | Why / alternatives |
|---|---|---|---|
| B1 | Where do blocks live? | **On this computer, for all projects**: one small text file per block in the app's data folder. | The point is reuse across documents. Inside a project, a new document would start empty. Downside: blocks are not in the GitHub backup, so §2 has "Show in Finder" and Import. |
| B2 | Is an inserted block still connected to the original? | **No, it is a copy.** Editing a block never changes a document. | A signed certificate or submitted thesis must not change later. "Define once, change everywhere" is the separate roadmap item *Live graphs and variables*. |
| B3 | Typst and LaTeX | A block belongs to the engine it was saved from. **Blocks that are only plain text work in both.** | Most bios and declarations are plain text. We don't convert Typst ⇄ LaTeX (Issue 6, D8). |
| B4 | Fields in this issue? | **Yes, as step 2.** Step 1 (save and insert) ships first and is useful alone. | Fields are what makes it work for certificates, and the Tab mechanism is already there. |
| B5 | Do we ship ready-made blocks? | **Not at first.** The empty state explains the idea with one example. | A declaration has legal wording that differs per university; a wrong one does harm. |
| B6 | Missing letters and the blank document | **Do both here (step 3).** They are small, and a one-page letter needs the blank document. | Alternative: a separate fix. The missing-letters warning is worth having even if blocks never ship. |
| B7 | Name in the app | **Block** ("Save as Block…", "Insert Block…"). | Snippet and macro sound technical; Template already means something else. |

---

## 1. Step 1: Save and insert

### Save
- [ ] Select text in the editor → **Save as Block…** in the Edit menu, in ⌘K and in the document bar's block menu. No
      selection → the command is disabled with a hint.
- [ ] Small sheet: **Name** (first words suggested), preview of the text, language (from the project). ↩ saves. An existing
      name asks: replace or keep both.
- [ ] The selection must be complete. If it cuts a command, bracket or environment in half (parse with `typst-syntax` /
      `latex-tools`), offer "Extend selection"; never save a broken block.
- [ ] Say what the block needs from elsewhere, before saving: cited papers, images, `@fig:` labels, own commands. Text
      only: "Cites 2 papers. They must be in the other project's library too."

### Insert
- [ ] **Insert Block…** in the document bar (next to Add figure), Edit menu and ⌘K → searchable menu with name, first line
      and language. Blocks in the document's language come first. Blocks for the other engine are not shown; one line at
      the end says how many.
- [ ] Inserts at the cursor, as **one undo step**. A single paragraph goes in where the cursor is; several paragraphs or
      a heading get their own lines with blank lines around them.
- [ ] Plain-text blocks are escaped for the target engine (`escape_markup` / `escape_text` already exist), so `50 %`,
      `#1` and `a_b` print as typed.
- [ ] Unknown cite keys after inserting use the existing "Key not found" fixes. Missing images use the existing error card.
- [ ] Nothing else changes: chapters, `thesis.toml`, history and backup see normal typed text.

### Manage
- [ ] The row's "…" menu: Edit, Duplicate, Show in Finder (platform wording from `tw_core::words`), Delete (to the
      Trash, toast with Undo). Edit opens the save sheet with an editable text.

## 2. The file (contract; add to overview §5.1)
`<data>/blocks/<slug>.toml`, one file per block, readable and easy to copy to another computer:

```toml
schema = 1
id = "01JF…"                    # ULID
name = "Experience certificate, main paragraph"
syntax = "plain"                # plain | typst | latex
language = "en"                 # free BCP 47 tag, so "de-AT" is possible
created = 2026-12-26T10:00:00Z
updated = 2026-12-26T10:00:00Z
text = '''
This is to certify that ⟦Name⟧ served as ⟦Designation⟧ from ⟦Service period⟧.
'''

[[fields]]                      # step 2; optional
name = "Designation"
default = "Assistant Teacher"
```

- [ ] Code in `crates/templates/src/blocks.rs` (no new crate), thin `commands/blocks.rs`: `blocks_list`, `blocks_save`,
      `blocks_delete`, `blocks_import`; event `blocks://changed`. No database table: a folder of small files is read at
      once. Path from `tw_core::paths`, file names from `tw_core::names`, atomic writes from `fsutil`.
- [ ] The app watches or re-reads the folder when the menu opens, so files copied in appear. **Import…** checks and copies
      files. An unreadable file is listed as damaged with "Show in Finder" and is never overwritten or deleted.
- [ ] A newer `schema` is shown as "Made with a newer version" and left alone.

## 3. Step 2: Fields
- [ ] In the save sheet: select words → **Make this a field**. The user gives the field a name; the words become the marker. The switch
      **Start with this text** (off) keeps the words as the default. The user never types the marker.
- [ ] Marker in the file: `⟦Name⟧`. Rejected: `${…}` (math in Typst and LaTeX), `<<…>>` (becomes a Typst label), `{{…}}`
      (normal LaTeX), `[[…]]` (note links). `⟦ ⟧` inside math is left alone: it is a real symbol in logic and semantics.
- [ ] On insert, the first field is selected; Tab and ⇧Tab move, Esc ends. The same field name twice is typed once and
      fills both. Reuse the editor's snippet mechanism; build its template string from the parsed fields, not by
      replacing text, so `$`, `{` and `}` in the block survive.
- [ ] A field **with** a default inserts the default. A field **without** one inserts the visible marker `⟦Service period⟧`.
- [ ] **Unfilled fields are caught.** Any `⟦…⟧` left in the project's text (not in math) shows as a warning in the problem
      list ("Fill in: Service period", click jumps there), and Export asks before it writes a PDF: "2 fields are still
      empty." pdfLaTeX can't print `⟦`; the user must see this message, not "Unicode character not set up".

## 4. Step 3: One-page documents and missing letters
- [ ] **Blank Typst** template, embedded like `plain-report`: page, font, language and citation style; no title page, no
      table of contents, no chapters folder. Counterpart to "Blank LaTeX", same project kinds.
- [ ] **Missing letters are reported.** The engine already lays out every glyph; when letters have no font, it adds a
      warning with the first affected place: "12 letters can't be printed with the installed fonts. **Use system fonts**".
      One click turns the setting on and compiles again. Export repeats the warning. Needs a new engine build, no protocol
      change.
- [ ] If system fonts are already on, the warning names the letters and says to install a font that has them.
- [ ] LaTeX: the log parser already reads "Missing character" lines (`latex-host/src/log/mod.rs`); give them the same plain
      wording, and offer LuaLaTeX when the project uses pdfLaTeX.

## 5. Design (Paper) and docs
- [ ] Artboards: document bar with the block menu (03A; check that three buttons still fit at the minimum window width) ·
      block menu with search and empty state · save sheet with a field · warning for unfilled fields in the problem list and
      in the Export sheet · missing-letters warning.
- [ ] Deep links for each; demo data with four blocks (bio, methods paragraph, declaration, certificate with fields).
- [ ] New user page `docs/user/blocks.md`, `CHANGELOG.md`, a `ROADMAP.md` line. Reply in Discussion #21 (owner).

## Acceptance criteria
- [ ] Save a paragraph in project A, insert it in project B: the text is identical, one ⌘Z removes it.
- [ ] A plain-text block with `50 % of #1, a_b & $5` prints the same in Typst, pdfLaTeX and LuaLaTeX.
- [ ] A Typst block with a formula, a LaTeX block with `${x}$` and a block with `⟦x⟧` in math survive save → insert
      unchanged.
- [ ] The certificate: blank document → insert block → Tab through name, designation and period → export. Nothing outside the
      fields has to be edited. An empty field stops the export with a question.
- [ ] A letter that no installed font has gives a warning in Typst and LaTeX, never a silent box.
- [ ] 200 blocks: the menu opens within 100 ms. A damaged file does not hide the others.
- [ ] Editing or deleting a block changes no project file (checked with `git status`).

## Later (not in this issue; how it builds on this)
1. **Certificate and CV templates.** "Same sections, different order for each organisation" is what Document Parts already do
   for a thesis: parts with a fixed text that can be switched and reordered. A certificate template = parts (heading, body,
   duties, signature) + fields. Decide after we see which blocks people really save.
2. **More document languages** (dates, numerals, spelling, hyphenation). Today only English and German exist.
3. **Design your own template** from blocks (roadmap, Exploring).

## Non-goals
Blocks that update documents, conditions or loops in blocks, filling many certificates from a table, sharing or syncing
blocks, a block marketplace, converting between Typst and LaTeX, blocks in notes.

## Risks
- **Scope.** The discussion mixes blocks, forms and full templates. Step 1 must ship and be used before anything from "Later".
- **Blocks are the first text users write outside a project**, so it is not backed up. Say so in the docs; if people lose
  blocks, sync through a GitHub repository is the next step.
- System fonts differ per computer, so a document with them can look different elsewhere. The warning text says this.
