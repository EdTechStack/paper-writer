---
title: "Reusable blocks"
description: "Save a paragraph once, insert it into any project, and fill its fields with Tab."
---

# Reusable blocks

A **block** is a piece of text you keep retyping — an author bio, a methods paragraph, a
declaration, or a certificate with blanks. Save it once and insert it into any project with a few
clicks.

An inserted block is a **copy**. Editing or deleting the saved block later never changes a document
you already inserted it into.

## Save a block

1. Select the text in the editor.
2. Open the **+** menu at the right end of the document bar and choose **Save Selection as Block…**.
   You can also use **Edit › Save as Block…** or search for it with **⌘K** (Ctrl+K on Windows and
   Linux).
3. Give it a name. The first words are suggested. The sheet shows what the block needs from another
   project (for example, cited papers) before you save.
4. Choose **Save**.

**Save as Block…** is greyed out while nothing is selected. If the selection cuts a command,
bracket or environment in half, the sheet offers to extend it to the complete piece first.

If a block with the same name already exists, you can replace it or keep both.

## Insert a block

Open the **+** menu in the document bar. The **Blocks** part lists the blocks for this project's
engine, with the document's language first and then by name. Type in **Search blocks** to narrow the
list, then click a block or press Enter.

You can also choose **Insert Block…** from the Edit menu or **⌘K**: the same menu opens with the
cursor in the search box.

A single paragraph goes in at the cursor. Several paragraphs, a heading or a figure go on their own
lines with a blank line around them. Plain-text blocks are escaped for Typst or LaTeX, so `50 %`,
`#1` and `a_b` print as typed.

Blocks meant for the other engine (Typst blocks in a LaTeX project, or the other way round) are not
shown. A quiet line at the end of the list says how many were left out.

## Fill in fields

A block can have **fields** such as *Name* or *Service period*. In the saved text a field looks like
`⟦Name⟧`.

- A field **without** starting text is inserted as `⟦Name⟧` and highlighted in amber.
- A field **with** starting text is inserted with that text.
- The first field is selected. Type to replace it.
- Press **Tab** to go to the next field and **Shift-Tab** to go back. **Esc** ends filling.
- Skipped a field? **Click it later**: the whole field is selected, you type, and **Tab** goes on to the next one,
  just as right after inserting. After you reopen the document, Tab goes through all fields that are still empty.
- A field name used twice is filled once and appears in both places.
- The status bar shows how many fields are still empty and the Tab hint while you fill them.

An empty `⟦Name⟧` stays amber when you open the document again. Empty fields are listed as warnings
in the project, and Export asks before it writes a PDF that still has empty fields.

## Manage blocks

Click **…** on a block row (it appears on hover or keyboard focus):

- **Edit…** opens the save sheet with the block's text and fields.
- **Duplicate** makes a copy named like `Name (2)`.
- **Show in Finder** (Explorer on Windows, file manager on Linux) reveals the block's file.
- **Delete** moves the file to the Trash. The toast has **Undo**.

A damaged file or a file made with a newer version of Paper Writer stays listed at the end of the
Blocks part. It can't be inserted and is never changed or deleted; you can show it in the file
manager and import it again after fixing it.

## Where blocks are kept

Blocks live on this computer, outside all projects, as one small readable file per block in the
`blocks` folder inside Paper Writer's data folder:

| | Folder |
|---|---|
| Mac | `~/Library/Application Support/Paper Writer/blocks` |
| Windows | `%LOCALAPPDATA%\io.github.edtechstack.paperwriter\blocks` |
| Linux | `~/.local/share/paper-writer/blocks` |

**Blocks are not part of the GitHub backup.** Backups cover a project folder; the blocks folder
belongs to the app, so it is not uploaded with any project. Use **Import…** or copy the `blocks`
folder to keep them safe.

## Move blocks to another computer

On the other computer, open the **+** menu and choose **Import…**, then pick the block files (`.toml`)
from a copy of the `blocks` folder or from their old computer. Good files are copied into the
blocks folder, a block that is already there stays, and a file made with a newer version is copied
untouched and listed as such. A damaged file is not copied; Paper Writer shows “Couldn’t import that
file”.

You can also copy the whole `blocks` folder by hand into the same place on the other computer. The
menu re-reads the folder each time it opens, so copied-in blocks appear right away.
