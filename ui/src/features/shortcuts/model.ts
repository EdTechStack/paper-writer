/**
 * Pure data for Settings › Keyboard shortcuts: places, search, grouping and
 * the sentences of the page. Keys and commands stay in `~/shell/keyboardMap`
 * and `~/shell/shortcuts`; nothing here keeps a second copy.
 */
import { t } from "~/i18n";
import { isLinux, isMac, isWindows } from "~/lib/platform";
import {
  COMMAND_BY_ID,
  COMMANDS,
  comboLabel,
  type Command,
  type CommandPlace,
  type ShortcutGroup,
} from "~/shell/keyboardMap";
import { parseKeyText } from "~/shell/keyText";
import { checkKeys, effectiveTexts, isDisplaced, usedBy } from "~/shell/shortcuts";
import { KEY_SYMBOLS, MOD_SYMBOLS } from "./symbols";

export const GROUP_ORDER: readonly ShortcutGroup[] = ["general", "navigation", "writing", "research", "history"];

export const GROUP_COLOR_VAR: Record<ShortcutGroup, string> = {
  general: "--c-key-general",
  navigation: "--c-key-navigation",
  writing: "--c-key-writing",
  research: "--c-key-research",
  history: "--c-key-history",
};

export type PlaceFilter = "all" | "everywhere" | "writing" | "reading" | "history";

export const PLACE_FILTERS: readonly PlaceFilter[] = ["all", "everywhere", "writing", "reading", "history"];

export function placeFilterLabel(filter: PlaceFilter): string {
  return t(`shortcuts.filter.place.${filter}`);
}

export function placeLabel(place: CommandPlace): string {
  return t(`shortcuts.place.${place}`);
}

export function groupLabel(group: ShortcutGroup): string {
  return t(`shell.shortcuts.group.${group}`);
}

export function matchesPlaceFilter(cmd: Command, filter: PlaceFilter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "everywhere":
      return cmd.place === "everywhere";
    case "writing":
      return cmd.place === "editor" || cmd.place === "notes";
    case "reading":
      return cmd.place === "reader";
    case "history":
      return cmd.place === "history";
  }
}

/** Current key texts of a command (user's changes for changeable ones, standard keys for fixed ones). */
export function currentKeyTexts(cmd: Command): readonly string[] {
  if (cmd.locked) return cmd.defaults[platformOf()] ?? [];
  return effectiveTexts(cmd.id);
}

function platformOf(): "mac" | "windows" | "linux" {
  return isMac ? "mac" : isWindows ? "windows" : "linux";
}

export function labelOfKeyText(text: string): string | null {
  const combo = parseKeyText(text);
  return combo ? comboLabel(combo) : null;
}

/** Unique display labels of these key texts, e.g. `["⌃⌘←", "⌘←"]`. */
export function keyLabels(texts: readonly string[]): string[] {
  const out: string[] = [];
  for (const text of texts) {
    const label = labelOfKeyText(text);
    if (label && !out.includes(label)) out.push(label);
  }
  return out;
}

export function commandLabels(cmd: Command): string[] {
  return keyLabels(currentKeyTexts(cmd));
}

/** Standard key labels of a command on this platform (for "Reset to …"). */
export function defaultLabels(cmd: Command): string[] {
  return keyLabels(cmd.defaults[platformOf()] ?? []);
}

export function isChanged(cmd: Command): boolean {
  return !cmd.locked && Object.prototype.hasOwnProperty.call(changedNow(), cmd.id);
}

let changedReader: () => Record<string, string[]> = () => ({});
/** The page wires this to `changedShortcuts()` so this module stays reactive through the caller. */
export function setChangedSource(fn: () => Record<string, string[]>): void {
  changedReader = fn;
}
function changedNow(): Record<string, string[]> {
  return changedReader();
}

export function changedCount(): number {
  return Object.keys(changedNow()).length;
}

export function isCommandChanged(cmd: Command, changes: Record<string, string[]>): boolean {
  return !cmd.locked && Object.prototype.hasOwnProperty.call(changes, cmd.id);
}

export function isDisplacedCommand(cmd: Command): boolean {
  return !cmd.locked && isDisplaced(cmd.id);
}

/** "Its standard keys, ⌘E, already run Export PDF. Yours stay." */
export function displacedText(cmd: Command): string | null {
  if (!isDisplacedCommand(cmd)) return null;
  const defaults = cmd.defaults[platformOf()] ?? [];
  for (const text of defaults) {
    const other = usedBy(text, cmd.place, cmd.id);
    if (other) {
      const keys = keyLabels([text]).join(" / ");
      return t("shortcuts.displaced", { keys, command: plainLabel(other.label) });
    }
  }
  return t("shortcuts.displacedPlain");
}

// ── Search ───────────────────────────────────────────────────────────────────
const MOD_SYNONYMS: Record<string, "mod" | "ctrl" | "alt" | "shift"> = {
  [MOD_SYMBOLS.mod]: "mod",
  cmd: "mod",
  command: "mod",
  mod: "mod",
  ctrl: "mod",
  control: "mod",
  strg: "mod",
  [MOD_SYMBOLS.ctrl]: "ctrl",
  [MOD_SYMBOLS.alt]: "alt",
  alt: "alt",
  option: "alt",
  opt: "alt",
  [MOD_SYMBOLS.shift]: "shift",
  shift: "shift",
};

type ParsedQuery = { mods: Set<"mod" | "ctrl" | "alt" | "shift">; key: string; raw: string };

function parseQuery(query: string): ParsedQuery {
  const raw = query.trim().toLowerCase();
  const expanded = raw
    .replace(/[⌘⌥⇧⌃]/g, (ch) => ` ${MOD_SYNONYMS[ch]} `)
    .replace(/\+/g, " ");
  const mods = new Set<"mod" | "ctrl" | "alt" | "shift">();
  const rest: string[] = [];
  for (const part of expanded.split(/\s+/).filter(Boolean)) {
    const mod = MOD_SYNONYMS[part];
    if (mod) mods.add(mod);
    else rest.push(part);
  }
  return { mods, key: rest.join(""), raw };
}

const CODE_KEY_WORDS: Record<string, string[]> = {
  ArrowLeft: ["left", "←"],
  ArrowRight: ["right", "→"],
  ArrowUp: ["up", "↑"],
  ArrowDown: ["down", "↓"],
  Enter: ["enter", "return", KEY_SYMBOLS.enter],
  Tab: ["tab", KEY_SYMBOLS.tab],
  Space: ["space"],
  Backspace: ["backspace", "delete", KEY_SYMBOLS.bksp],
  Delete: ["delete", "del"],
  Escape: ["escape", "esc"],
  PageUp: ["pageup", "page up"],
  PageDown: ["pagedown", "page down"],
  Home: ["home"],
  End: ["end"],
  Insert: ["insert"],
  NumpadAdd: ["numpadadd", "numpad add", "+"],
  NumpadSubtract: ["numpadsubtract", "numpad subtract", "-"],
  NumpadMultiply: ["numpadmultiply", "*"],
  NumpadDivide: ["numpaddivide", "/"],
  NumpadDecimal: ["numpaddecimal", "."],
};

function keyTokenAliases(text: string): { mods: Set<string>; keys: Set<string> } | null {
  const combo = parseKeyText(text);
  if (!combo) return null;
  const mods = new Set<string>();
  if (!combo.bare) mods.add("mod");
  if (combo.ctrl) mods.add("ctrl");
  if (combo.alt) mods.add("alt");
  if (combo.shift) mods.add("shift");
  const keys = new Set<string>();
  if (combo.key) {
    const k = combo.key.toLowerCase();
    keys.add(k);
    if (/^[a-z]$/.test(k)) keys.add(k.toUpperCase());
  }
  if (combo.code) {
    const code = combo.code;
    keys.add(code.toLowerCase());
    if (/^Digit[0-9]$/.test(code)) keys.add(code.slice(5));
    if (/^Key[A-Z]$/.test(code)) keys.add(code.slice(3).toLowerCase());
    if (/^F([1-9]|1[0-2])$/.test(code)) keys.add(code.toLowerCase());
    for (const word of CODE_KEY_WORDS[code] ?? []) keys.add(word.toLowerCase());
  }
  return { mods, keys };
}

function modsMatch(queryMods: Set<string>, textMods: Set<string>): boolean {
  if (queryMods.size === 0) return true;
  for (const m of queryMods) if (!textMods.has(m)) return false;
  return queryMods.size === textMods.size;
}

function commandKeysMatch(cmd: Command, q: ParsedQuery): boolean {
  for (const text of currentKeyTexts(cmd)) {
    const alias = keyTokenAliases(text);
    if (!alias) continue;
    if (!modsMatch(q.mods, alias.mods)) continue;
    if (!q.key) return true;
    for (const k of alias.keys) {
      const needle = q.key.replace(/\s+/g, "");
      if (k.replace(/\s+/g, "") === needle) return true;
    }
  }
  return false;
}

export function commandMatchesQuery(cmd: Command, query: string): boolean {
  const raw = query.trim().toLowerCase();
  if (!raw) return true;
  if (cmd.label.toLowerCase().includes(raw) || cmd.short.toLowerCase().includes(raw)) return true;
  // Loose text such as "⌘P" or "cmd p" or "ctrl+p".
  if (commandKeysMatch(cmd, parseQuery(raw))) return true;
  // A literal key label also matches, e.g. "⌘⇧E".
  for (const label of commandLabels(cmd)) {
    if (label.toLowerCase().replace(/\s+/g, "") === raw.replace(/\s+/g, "")) return true;
  }
  return false;
}

export function filterCommands(query: string, place: PlaceFilter): Command[] {
  return COMMANDS.filter((cmd) => matchesPlaceFilter(cmd, place) && commandMatchesQuery(cmd, query));
}

export function groupCommands(commands: readonly Command[]): Array<{ group: ShortcutGroup; title: string; commands: Command[] }> {
  return GROUP_ORDER.map((group) => ({
    group,
    title: groupLabel(group),
    commands: commands.filter((c) => c.group === group),
  })).filter((g) => g.commands.length > 0);
}

export function changeableCommands(): Command[] {
  return COMMANDS.filter((c) => !c.locked);
}

/** Picker order: commands without a shortcut first, then by label. */
export function sortForPicker(commands: readonly Command[]): Command[] {
  return [...commands].sort((a, b) => {
    const ak = currentKeyTexts(a).length;
    const bk = currentKeyTexts(b).length;
    if ((ak === 0) !== (bk === 0)) return ak === 0 ? -1 : 1;
    return a.label.localeCompare(b.label);
  });
}

export function pickerCommands(query: string): Command[] {
  const q = query.trim().toLowerCase();
  const allowed = changeableCommands();
  const list = q
    ? allowed.filter((c) => c.label.toLowerCase().includes(q) || c.short.toLowerCase().includes(q) || commandMatchesQuery(c, q))
    : allowed;
  return sortForPicker(list);
}

export function plainLabel(label: string): string {
  return label.replace(/…$/, "");
}

/** "Bold", "Bold and Note", "Bold, Note and Quote". */
export function joinNames(labels: readonly string[]): string {
  const names = labels.map(plainLabel);
  if (names.length <= 1) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

export function commandById(id: string): Command | undefined {
  return COMMAND_BY_ID.get(id);
}

// ── Sentences (refusals, status) ────────────────────────────────────────────
const OS_NAME = isMac ? "macOS" : isWindows ? "Windows" : isLinux ? "Linux" : "This computer";

const QUIT_VERB: Record<string, string> = {
  "app.quit": "quit",
  "app.hide": "hide Paper Writer",
  "system.switch-app": "switch apps",
  "system.log-out": "log out",
  "window.minimize": "minimize",
  "window.maximize": "maximize",
  "system.spotlight": "open Spotlight",
  "system.screenshot": "take a screenshot",
};

export type RefusalLike = {
  reason: string;
  key?: string;
  by?: Command;
};

export function refusalText(result: RefusalLike, layout?: { keys: Array<{ code: string; label: string; shifted: string }>; shape: string }): string {
  const key = result.key ?? "";
  const label = labelOfKeyText(key) ?? key;
  switch (result.reason) {
    case "system-key": {
      const id = result.by?.id ?? "";
      if (id.startsWith("edit.")) {
        const name = result.by?.label ?? "";
        return t("shortcuts.refused.fixed", { keys: label, name });
      }
      const verb = QUIT_VERB[id] ?? (result.by?.short ?? "do that").toLowerCase();
      return t("shortcuts.refused.system", { os: OS_NAME, keys: label, verb });
    }
    case "locked-key": {
      const name = result.by?.label ?? result.by?.short ?? "";
      return t("shortcuts.refused.fixed", { keys: label, name });
    }
    case "plain-letter": {
      const combo = parseKeyText(key);
      const letter = combo?.key ?? "";
      return t("shortcuts.refused.plainLetter", {
        keys: label,
        letter,
        mods: isMac ? `${MOD_SYMBOLS.mod} or ${MOD_SYMBOLS.ctrl}` : "Ctrl or Alt",
      });
    }
    case "alt-editor": {
      const combo = parseKeyText(key);
      const ch = optionCharForText(key, layout) ?? "a character";
      const add = isMac ? MOD_SYMBOLS.mod : "Ctrl";
      if (combo) {
        // The sentence shows the Option modifier; key text drops it for signs.
        const shown = isMac ? comboLabel(combo) : label;
        return t("shortcuts.refused.altEditor", { keys: shown, char: ch, add });
      }
      return t("shortcuts.refused.altEditor", { keys: label, char: ch, add });
    }
    case "altgr":
      return t("shortcuts.refused.altgr", { alt: "Ctrl+Alt", fix: "Ctrl+Shift" });
    case "unknown-command":
      return t("shortcuts.refused.unknown");
    default:
      return t("shortcuts.refused.invalid");
  }
}

export function refusalReasonForFreeKey(reason: string): string {
  switch (reason) {
    case "altgr":
      return t("shortcuts.refused.altgr", { alt: "Ctrl+Alt", fix: "Ctrl+Shift" });
    case "plain-letter":
      return t("shortcuts.refused.freePlainLetter");
    case "alt-editor":
      return t("shortcuts.refused.freeAltEditor");
    default:
      return t("shortcuts.refused.invalid");
  }
}

export type FreeKeyChoices = { candidates: Command[]; reason: string | null };

/** Commands that may take a free key in this layer, or why none may. */
export function freeKeyChoices(
  comboText: string | null,
  mods: { mod?: boolean; alt?: boolean } = {},
): FreeKeyChoices {
  if (!comboText) {
    const reason =
      !isMac && mods.mod && mods.alt
        ? refusalReasonForFreeKey("altgr")
        : refusalReasonForFreeKey("invalid");
    return { candidates: [], reason };
  }
  const allowed: Command[] = [];
  const failures: string[] = [];
  for (const cmd of changeableCommands()) {
    const res = checkKeys(cmd.id, [comboText]);
    if (res.ok) allowed.push(cmd);
    else failures.push(res.reason);
  }
  const candidates = sortForPicker(allowed);
  let reason: string | null = null;
  if (candidates.length === 0) {
    if (failures.includes("altgr")) reason = refusalReasonForFreeKey("altgr");
    else if (failures.includes("alt-editor")) reason = refusalReasonForFreeKey("freeAltEditor");
    else if (failures.includes("plain-letter")) reason = refusalReasonForFreeKey("freePlainLetter");
    else reason = refusalReasonForFreeKey("invalid");
  }
  return { candidates, reason };
}

// The next two helpers are filled in by `keyboard.ts` without an import cycle.
let optionCharLookup: (text: string, layout: { keys: Array<{ code: string; label: string; shifted: string }>; shape: string } | undefined) => string | undefined = () => undefined;
export function setOptionCharLookup(fn: typeof optionCharLookup): void {
  optionCharLookup = fn;
}
export function optionCharForText(
  text: string,
  layout?: { keys: Array<{ code: string; label: string; shifted: string }>; shape: string },
): string | undefined {
  return optionCharLookup(text, layout);
}
