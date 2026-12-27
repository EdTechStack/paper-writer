/**
 * Blocks-area strings (Save as Block, Insert Block, fields, block menu).
 * Owner: slices `save-sheet`, `insert`, `unfilled`; the contract only creates
 * this file so the merge in `i18n/index.ts` stays stable. Add keys here, never
 * in `index.ts`. Say "block" and "field", never snippet, macro, placeholder,
 * marker or TOML in the UI.
 */
export const blocks = {
  "blocks.menu.add": "Add",
  "blocks.menu.newChapter": "New Chapter",
  "blocks.menu.newSection": "New Section",
  "blocks.menu.addFigure": "Add Figure…",
  "blocks.menu.heading": "Blocks",
  "blocks.menu.searchPlaceholder": "Search blocks",
  "blocks.menu.searchLabel": "Search blocks",
  "blocks.menu.resultsLabel": "Blocks",
  "blocks.menu.emptyTitle": "Write it once, insert it anywhere",
  "blocks.menu.emptyBody":
    "Select a paragraph you keep retyping and save it as a block. It is then ready in every project.",
  "blocks.menu.emptyExampleLabel": "For example · Author bio",
  "blocks.menu.emptyExampleText":
    "Lena Hoffmann is a master’s student in computer science at the Technical University of Munich.",
  "blocks.menu.noResult": "No block matches “{query}”.",
  "blocks.menu.saveSelection": "Save Selection as Block…",
  "blocks.menu.selectFirst": "Select some text first",
  "blocks.menu.openFileFirst": "Open a text file first",
  "blocks.menu.import": "Import…",
  "blocks.menu.notShown": { one: "{count} {engine} block is not shown", other: "{count} {engine} blocks are not shown" },
  "blocks.menu.more": "More actions for {name}",
  "blocks.menu.damaged": "This file is damaged",
  "blocks.menu.newer": "Made with a newer version",
  "blocks.menu.showInFinder": { mac: "Show in Finder", windows: "Show in Explorer", linux: "Show in file manager" },
  "blocks.menu.rowMenu": "Actions for {name}",
  "blocks.menu.edit": "Edit…",
  "blocks.menu.duplicate": "Duplicate",
  "blocks.menu.delete": "Delete",
  "blocks.menu.deleted": { mac: "Block moved to the Trash", windows: "Block moved to the Recycle Bin", linux: "Block moved to the Trash" },
  "blocks.menu.undo": "Undo",
  "blocks.menu.revealFailed": "Couldn’t show the block file",
  "blocks.menu.deleteFailed": "Couldn’t delete the block",
  "blocks.menu.undoFailed": "Couldn’t restore the block",
  "blocks.menu.duplicateFailed": "Couldn’t duplicate the block",
  "blocks.menu.undoDeleted": "Block restored",

  "blocks.import.failed": "Couldn’t import that file",
  "blocks.import.done": { one: "Imported {count} block", other: "Imported {count} blocks" },
  "blocks.import.duplicate": "That block is already here",
  "blocks.import.newer": "Imported a block made with a newer version",

  "blocks.lang.plain": "Text",
  "blocks.lang.typst": "Typst",
  "blocks.lang.latex": "LaTeX",

  "blocks.status.empty": { one: "1 field to fill", other: "{count} fields to fill" },
  "blocks.status.tabHint": "{tab} next field · {esc} done",
  "blocks.status.esc": "esc",

  "blocks.action.saveFailed": "Couldn’t save the block",
  "blocks.action.insertFailed": "Couldn’t insert the block",
};
