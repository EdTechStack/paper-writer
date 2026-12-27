/**
 * Blocks-area strings (Save as Block, Insert Block, fields, block menu).
 * Owner: slices `save-sheet`, `insert`, `unfilled`; the contract only creates
 * this file so the merge in `i18n/index.ts` stays stable. Add keys here, never
 * in `index.ts`. Say "block" and "field", never snippet, macro, placeholder,
 * marker or TOML.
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
};
