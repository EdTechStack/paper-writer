/**
 * Blocks-area strings (Save as Block, Insert Block, fields, block menu).
 * Owner: slices `save-sheet`, `insert`, `unfilled`; the contract only creates
 * this file so the merge in `i18n/index.ts` stays stable. Add keys here, never
 * in `index.ts`. Say "block" and "field", never snippet, macro, placeholder,
 * marker or TOML in the UI.
 */
export const blocks = {
  "blocks.sheet.title": "Save as Block",
  "blocks.sheet.editTitle": "Edit Block",
  "blocks.sheet.where": "Ready in every project on this computer",
  "blocks.sheet.name": "Name",
  "blocks.sheet.text": "Text",
  "blocks.sheet.kind": "{syntax} · {language}",
  "blocks.sheet.textHint": "Select words that change each time to make them a field.",
  "blocks.sheet.editQuiet": "Documents that use it don’t change.",
  "blocks.sheet.nameTaken": "You already have a block called “{name}”.",
  "blocks.sheet.saveError": "Couldn’t save the block.",
  "blocks.sheet.nameMissing": "Give the block a name.",
  "blocks.sheet.textAria": "Block text",
  "blocks.sheet.textEditAria": "Block text. You can change the words.",

  "blocks.syntax.plain": "Plain text",
  "blocks.syntax.typst": "Typst",
  "blocks.syntax.latex": "LaTeX",

  "blocks.language.en": "English",
  "blocks.language.de": "German",
  "blocks.language.enDe": "English and German",

  "blocks.needs.citations": {
    one: "Cites 1 paper. They must be in the other project’s library too.",
    other: "Cites {count} papers. They must be in the other project’s library too.",
  },
  "blocks.needs.images": {
    one: "Uses 1 image. The other project needs it too.",
    other: "Uses {count} images. The other project needs them too.",
  },
  "blocks.needs.labels": {
    one: "Points to a figure that the other document needs too.",
    other: "Points to {count} figures that the other document needs too.",
  },
  "blocks.needs.commands": {
    one: "Uses 1 command of your own. The other project must define it too.",
    other: "Uses {count} commands of your own. The other project must define them too.",
  },
  "blocks.needs.none": "Needs nothing else from this project.",

  "blocks.button.cancel": "Cancel",
  "blocks.button.save": "Save",
  "blocks.button.replace": "Replace",
  "blocks.button.keepBoth": "Keep Both",
  "blocks.button.extendSelection": "Extend Selection",
  "blocks.button.makeThisField": "Make This a Field",
  "blocks.button.makeField": "Make Field",
  "blocks.button.saveField": "Save Field",
  "blocks.button.turnIntoWords": "Turn into Words",

  "blocks.field.chipLabel": "Field {name}. Change field or starting text.",
  "blocks.field.nameLabel": "Field name",
  "blocks.field.popoverLabel": "Field settings",
  "blocks.field.startWith": "Start with this text",
  "blocks.field.startOn": "“{text}” is filled in for you.",
  "blocks.field.startOff": "Starts empty each time the block is used.",
  "blocks.field.startingText": "Starting text",
  "blocks.field.nameMissing": "Give the field a name.",
  "blocks.field.nameInvalid": "That name can’t be used for a field.",
  "blocks.field.notAllowed": "Words inside math or code can’t be a field.",
  "blocks.field.checking": "Checking the selection…",

  "blocks.cut.warning": "The selection stops in the middle of some formatting, so the block would be broken.",
  "blocks.cut.recheckFailed": "Couldn’t extend the selection. Try selecting the words again.",

  "blocks.toast.saved": "Saved as Block",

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
