/**
 * Shortcuts store (Issue 13): standard keys from `COMMANDS` + the user's changes
 * from `Bootstrap.shortcuts` / `settings://shortcuts`. `SHORTCUTS[id]` is a Solid
 * store so every label follows a change at once.
 */
import { createStore, produce } from "solid-js/store";
import { t } from "~/i18n";
import { call, commands, events, type Result } from "~/ipc/client";
import type { AppError } from "~/ipc/client";
import { isMac, platform, type Platform } from "~/lib/platform";
import {
  ALT_LABEL,
  COMMAND_BY_ID,
  COMMANDS,
  comboLabel,
  MOD_LABEL,
  TRASH_LABEL,
  isTextTarget,
  type Command,
  type CommandPlace,
  type ShortcutGroup,
} from "./keyboardMap";
import { normalizeKeyText, parseKeyText, writeKeyText } from "./keyText";

type ParsedCombo = NonNullable<ReturnType<typeof parseKeyText>>;
type Effective = {
  keys: readonly string[];
  outside?: readonly string[];
  combos: readonly ParsedCombo[];
  outsideCombos: readonly ParsedCombo[];
  displaced: boolean;
};
type EffectiveAll = Record<string, Effective>;

const platformKey: Platform = platform;

/** True inside the Tauri webview (checked at call time: tests install their mock later). */
const hasTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
function safeCall<T>(p: () => Promise<{ status: "ok"; data: T } | { status: "error"; error: AppError }>): Promise<Result<T>> {
  try {
    return call(p());
  } catch (e) {
    return Promise.resolve({ ok: false, error: { kind: "Internal", message: String(e), detail: null } as AppError });
  }
}
const CHANGEABLE: readonly Command[] = COMMANDS.filter((c) => !c.locked);
const SYSTEM_KEYS = new Set([
  "app.quit", "app.hide", "system.switch-app", "system.log-out", "window.minimize", "window.maximize",
  "edit.undo", "edit.redo", "edit.cut", "edit.copy", "edit.paste", "edit.select-all",
]);

export const placesMeet = (a: CommandPlace, b: CommandPlace): boolean =>
  a === b || a === "everywhere" || b === "everywhere";

/** Commands that can run when the app is in `place`. */
export const runsAt = (commandPlace: CommandPlace, place: CommandPlace): boolean =>
  place === "everywhere" ? commandPlace === "everywhere" : commandPlace === "everywhere" || commandPlace === place;

function normalizeKeys(texts: readonly string[]): string[] {
  const out: string[] = [];
  for (const text of texts) {
    const n = normalizeKeyText(text);
    if (n && !out.includes(n)) out.push(n);
  }
  return out;
}

function parseKeys(texts: readonly string[]): ParsedCombo[] {
  const out: ParsedCombo[] = [];
  for (const text of texts) {
    const combo = parseKeyText(text);
    if (combo) out.push(combo);
  }
  return out;
}

function withCombos(keys: readonly string[], outside: readonly string[] = [], displaced = false): Effective {
  return { keys, outside, combos: parseKeys(keys), outsideCombos: parseKeys(outside), displaced };
}

function labelOfKeys(keys: readonly string[]): string {
  const labels: string[] = [];
  for (const text of keys) {
    const combo = parseKeyText(text);
    if (!combo) continue;
    const label = comboLabel(combo);
    if (!labels.includes(label)) labels.push(label);
  }
  return labels.join(" / ");
}

function compute(rawChanges: Record<string, readonly string[]>): {
  changes: Record<string, string[]>;
  labels: Record<string, string>;
  displaced: Record<string, boolean>;
  effective: EffectiveAll;
} {
  const changes: Record<string, string[]> = {};
  for (const [id, keys] of Object.entries(rawChanges)) {
    const cmd = COMMAND_BY_ID.get(id);
    if (!cmd || cmd.locked || !Array.isArray(keys)) continue;
    const norm = normalizeKeys(keys);
    // A broken entry is ignored (the default stays); [] means "no shortcut".
    if (keys.length > 0 && norm.length === 0) continue;
    changes[id] = norm;
  }

  const claimed: Array<{ id: string; place: CommandPlace; key: string }> = [];
  const effective: EffectiveAll = {};
  // The user's choice wins: claim the changed keys first. When the saved file
  // itself has two commands on one key, the first in COMMANDS order wins.
  for (const cmd of CHANGEABLE) {
    if (!(cmd.id in changes)) continue;
    const wanted = changes[cmd.id]!;
    const kept: string[] = [];
    for (const key of wanted) {
      if (claimed.some((c) => c.key === key && placesMeet(c.place, cmd.place))) continue;
      kept.push(key);
      claimed.push({ id: cmd.id, place: cmd.place, key });
    }
    effective[cmd.id] = withCombos(kept, [], wanted.length > 0 && kept.length === 0);
  }
  // Standard keys that the user already gave to another command are displaced.
  for (const cmd of CHANGEABLE) {
    if (cmd.id in changes) continue;
    const defaults = normalizeKeys(cmd.defaults[platformKey] ?? []);
    const outside = normalizeKeys(cmd.outsideText?.[platformKey] ?? []);
    let dropped = false;
    const kept: string[] = [];
    const keptOut: string[] = [];
    for (const key of defaults) {
      if (claimed.some((c) => c.id !== cmd.id && c.key === key && placesMeet(c.place, cmd.place))) {
        dropped = true;
        continue;
      }
      kept.push(key);
    }
    for (const key of outside) {
      if (claimed.some((c) => c.id !== cmd.id && c.key === key && placesMeet(c.place, cmd.place))) {
        dropped = true;
        continue;
      }
      keptOut.push(key);
    }
    for (const key of [...kept, ...keptOut]) claimed.push({ id: cmd.id, place: cmd.place, key });
    effective[cmd.id] = withCombos(kept, keptOut, dropped && kept.length + keptOut.length === 0);
  }

  const labels: Record<string, string> = {};
  const displaced: Record<string, boolean> = {};
  for (const cmd of CHANGEABLE) {
    const e = effective[cmd.id]!;
    displaced[cmd.id] = e.displaced;
    const label = labelOfKeys([...e.keys, ...(e.outside ?? [])]);
    if (label) labels[cmd.id] = label;
  }
  return { changes, labels, displaced, effective };
}

// ── Store ────────────────────────────────────────────────────────────────────
const first = compute({});
const [changesStore, setChangesStore] = createStore<Record<string, string[]>>({});
const [labelsStore, setLabelsStore] = createStore<Record<string, string | undefined>>({ ...first.labels });
const [displacedStore, setDisplacedStore] = createStore<Record<string, boolean>>({ ...first.displaced });

/** The current shortcut labels: one string (`⌃⌘← / ⌘←`) per command, or undefined. */
export const SHORTCUTS: Record<string, string | undefined> = labelsStore;

let effectiveNow: EffectiveAll = first.effective;
const listeners = new Set<() => void>();
export function onShortcutChange(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}
function notify() {
  for (const fn of [...listeners]) fn();
}
export function effectiveKeys(id: string): readonly string[] {
  return effectiveNow[id]?.keys ?? [];
}
/** All current key texts of a command, including outside-text keys (tests). */
export function effectiveTexts(id: string): readonly string[] {
  const e = effectiveNow[id];
  return e ? [...e.keys, ...(e.outside ?? [])] : [];
}

function primary(id: string): string | undefined {
  const label = SHORTCUTS[id];
  return label ? label.split(" / ")[0] : undefined;
}

/** "Search (⌘F)" when the command has a key, "Search" when it has none. */
export function withShortcut(text: string, id: string): string {
  const key = primary(id);
  return key ? `${text} (${key})` : text;
}

/** Reactive labels of feature keys; locked keys keep their fixed labels. */
export const KEY_LABELS = {
  mod: MOD_LABEL,
  alt: ALT_LABEL,
  enter: comboLabel({ key: "Enter", bare: true }),
  shiftEnter: comboLabel({ key: "Enter", shift: true, bare: true }),
  altEnter: comboLabel({ key: "Enter", alt: true, bare: true }),
  modEnter: comboLabel({ key: "Enter" }),
  tab: comboLabel({ key: "Tab", bare: true }),
  delete: comboLabel({ key: "Backspace", bare: true }),
  /** Finder's ⌘⌫, Explorer's Delete. */
  trash: TRASH_LABEL,
  get nextPaper() {
    return primary("reader.next-paper") ?? "";
  },
  get prevPaper() {
    return primary("reader.previous-paper") ?? "";
  },
  get zoomIn() {
    return primary("view.zoom-in") ?? "";
  },
  get zoomOut() {
    return primary("view.zoom-out") ?? "";
  },
  cut: comboLabel({ key: "x" }),
  copy: comboLabel({ key: "c" }),
  paste: comboLabel({ key: "v" }),
  selectAll: comboLabel({ key: "a" }),
  undo: comboLabel({ key: "z" }),
  redo: isMac ? comboLabel({ key: "z", shift: true }) : comboLabel({ key: "y" }),
  get bold() {
    return primary("editor.bold") ?? "";
  },
  get italic() {
    return primary("editor.italic") ?? "";
  },
  get figure() {
    return primary("editor.figure") ?? "";
  },
  get comment() {
    return primary("editor.comment") ?? "";
  },
  get quickFix() {
    return primary("editor.quick-fix") ?? "";
  },
  get spelling() {
    return primary("editor.spelling") ?? "";
  },
  get headingFirst() {
    return primary("editor.heading-1") ?? "";
  },
  get headingLast() {
    return primary("editor.heading-4") ?? "";
  },
  get moveUp() {
    return primary("reading.move-up") ?? "";
  },
  get moveDown() {
    return primary("reading.move-down") ?? "";
  },
};

// ── Menu ─────────────────────────────────────────────────────────────────────
let pausedDepth = 0;
export const shortcutsPaused = (): boolean => pausedDepth > 0;

function menuItems() {
  return CHANGEABLE.map((c) => ({
    id: c.id,
    keys: pausedDepth > 0 ? null : (effectiveNow[c.id]?.displaced ? null : effectiveNow[c.id]?.keys[0] ?? null),
  }));
}

/** Only the main window owns the app menu; Preview and Notes have none. */
function isMainWindow(): boolean {
  if (typeof location === "undefined") return true;
  const hash = location.hash;
  return !(
    hash.startsWith("#preview-window=") ||
    hash.startsWith("#notes-window=") ||
    hash === "#about-window" ||
    hash === "#acknowledgements-window"
  );
}

let lastMenuSent: string | null = null;

function syncMenu() {
  if (!isMac || !hasTauri() || !isMainWindow()) return;
  const items = menuItems();
  const signature = JSON.stringify(items);
  if (signature === lastMenuSent) return;
  lastMenuSent = signature;
  void safeCall(() => commands.menuSetShortcuts(items)).then((r) => {
    if (!r.ok && lastMenuSent === signature) lastMenuSent = null;
  });
}

function replace(next: ReturnType<typeof compute>) {
  effectiveNow = next.effective;
  setChangesStore(produce((cur) => {
    for (const k of Object.keys(cur)) delete cur[k];
    for (const [k, v] of Object.entries(next.changes)) cur[k] = [...v];
  }));
  setDisplacedStore(produce((cur) => {
    for (const k of Object.keys(cur)) delete cur[k];
    Object.assign(cur, next.displaced);
  }));
  // Labels: delete removed keys so a missing shortcut reads undefined.
  setLabelsStore(produce((cur) => {
    for (const k of Object.keys(cur)) delete cur[k];
    Object.assign(cur, next.labels);
  }));
  notify();
  syncMenu();
}

function snapshotChanges(): Record<string, string[]> {
  const out: Record<string, string[]> = {};
  for (const [k, v] of Object.entries(changesStore)) out[k] = [...v];
  return out;
}

/** Put back only the ids a failed save touched; changes made in between stay. */
function rollbackIds(ids: readonly string[], before: Record<string, string[]>) {
  const now = snapshotChanges();
  for (const id of ids) {
    if (Object.prototype.hasOwnProperty.call(before, id)) now[id] = [...before[id]!];
    else delete now[id];
  }
  replace(compute(now));
}

/** Apply the user's whole change map (from Bootstrap or `settings://shortcuts`). */
export function applyShortcuts(changes: Record<string, readonly string[]>) {
  replace(compute(changes));
}

/** Ask the backend; used by the Preview and Notes windows, which have no Bootstrap. */
export async function refreshShortcutsFromIpc(): Promise<Result<Record<string, string[]>>> {
  if (!hasTauri()) return { ok: false, error: { kind: "Internal", message: "not in Tauri", detail: null } };
  const r = await safeCall(() => commands.shortcutsGet());
  if (r.ok) applyShortcuts(r.data);
  return r;
}

let eventsInstalled = false;
export function installShortcutEvents() {
  if (eventsInstalled || !hasTauri()) return;
  eventsInstalled = true;
  void events.settingsShortcuts.listen((e) => applyShortcuts(e.payload.shortcuts));
}

// Every window (main, Preview, Notes) follows the event; the ones without a
// Bootstrap fetch the changes once when the shortcuts module loads.
if (hasTauri()) {
  installShortcutEvents();
  void refreshShortcutsFromIpc();
}

// ── Change API ───────────────────────────────────────────────────────────────
const asArray = (keys: string | readonly string[]): readonly string[] => (typeof keys === "string" ? [keys] : keys);

/** Optimistically change a command's keys; `[]` removes its shortcut. */
export async function setShortcut(id: string, keys: string | readonly string[]): Promise<Result<Record<string, string[]>>> {
  const next = normalizeKeys(asArray(keys));
  const before = snapshotChanges();
  const after = { ...before };
  after[id] = next;
  const payload: Record<string, string[] | null> = { [id]: next };
  const cmd = COMMAND_BY_ID.get(id);
  if (cmd && !cmd.locked) {
    for (const key of next) {
      for (const other of CHANGEABLE) {
        if (other.id === id || !placesMeet(other.place, cmd.place)) continue;
        const e = effectiveNow[other.id];
        if (!e) continue;
        if (!e.keys.includes(key) && !(e.outside ?? []).includes(key)) continue;
        // The user already gave this key to another command: take it away in
        // the same save. A standard key is displaced by compute().
        if (other.id in after) {
          const remaining = (after[other.id] ?? []).filter((k) => k !== key);
          after[other.id] = remaining;
          payload[other.id] = remaining;
        }
      }
    }
  }
  replace(compute(after));
  const r = await safeCall(() => commands.shortcutsSet(payload));
  if (!r.ok) rollbackIds(Object.keys(payload), before);
  return r;
}

/** Optimistically put one command back to its standard keys. */
export async function resetShortcut(id: string): Promise<Result<Record<string, string[]>>> {
  const before = snapshotChanges();
  const after = { ...before };
  delete after[id];
  replace(compute(after));
  const r = await safeCall(() => commands.shortcutsSet({ [id]: null }));
  if (!r.ok) rollbackIds([id], before);
  return r;
}

/**
 * Undo: put the exact change map `before` (from `changedShortcuts()`) back.
 * Ids that were standard before are sent as `null`, so they stay standard and
 * are not stored as a copy of the standard keys.
 */
export async function restoreShortcutChanges(before: Record<string, readonly string[]>): Promise<Result<Record<string, string[]>>> {
  const current = snapshotChanges();
  const payload: Record<string, string[] | null> = {};
  const ids = new Set([...Object.keys(before), ...Object.keys(current)]);
  const wanted: Record<string, string[]> = {};
  for (const id of ids) {
    if (Object.prototype.hasOwnProperty.call(before, id)) {
      const keys = normalizeKeys(before[id] ?? []);
      payload[id] = keys;
      wanted[id] = keys;
    } else {
      payload[id] = null;
    }
  }
  replace(compute(wanted));
  const r = await safeCall(() => commands.shortcutsSet(payload));
  if (!r.ok) rollbackIds(Object.keys(payload), current);
  return r;
}

/** Optimistically put every command back to its standard keys. */
export async function resetAllShortcuts(): Promise<Result<Record<string, string[]>>> {
  const before = snapshotChanges();
  const clear: Record<string, null> = {};
  for (const id of Object.keys(before)) clear[id] = null;
  replace(compute({}));
  const r = await safeCall(() => commands.shortcutsSet(clear));
  if (!r.ok) rollbackIds(Object.keys(clear), before);
  return r;
}

/** The user's changes only: id → keys (`[]` = no shortcut). */
export function changedShortcuts(): Record<string, string[]> {
  return snapshotChanges();
}

/** Marked when a new standard key was already taken by one of the user's choices. */
export function isDisplaced(id: string): boolean {
  return !!displacedStore[id];
}

/** The changeable command using these keys in a place that meets `place`. */
export function usedBy(keys: string | readonly string[], place: CommandPlace, exceptId?: string): Command | undefined {
  const wanted = normalizeKeys(asArray(keys));
  if (!wanted.length) return undefined;
  for (const cmd of CHANGEABLE) {
    if (cmd.id === exceptId || !placesMeet(cmd.place, place)) continue;
    const e = effectiveNow[cmd.id];
    if (!e) continue;
    const own = [...e.keys, ...(e.outside ?? [])];
    if (wanted.some((k) => own.includes(k))) return cmd;
  }
  return undefined;
}

export type RefusalReason =
  | "unknown-command"
  | "invalid"
  | "system-key"
  | "locked-key"
  | "altgr"
  | "alt-editor"
  | "plain-letter";

export type CheckResult =
  | { ok: true; keys: string[] }
  | { ok: false; reason: RefusalReason; key?: string; by?: Command };

const ALTGR_CHARS = new Set(["@", "{", "}", "[", "]", "\\", "|", "~", "€"]);
const F_KEY = /^F([1-9]|1[0-2])$/;
const TYPING_CODE = /^(?:Digit[0-9]|Numpad.+|Space|Enter|Tab)$/;

/** Does this combination type a character on a Mac keyboard? (Arrows and F keys do not.) */
function typesText(combo: NonNullable<ReturnType<typeof parseKeyText>>): boolean {
  return combo.key !== undefined || (combo.code !== undefined && TYPING_CODE.test(combo.code));
}

function lockedMatch(combo: ReturnType<typeof parseKeyText>, cmd: Command): Command | undefined {
  for (const text of [...(cmd.defaults[platformKey] ?? []), ...(cmd.outsideText?.[platformKey] ?? [])]) {
    const locked = parseKeyText(text);
    if (!locked || !combo) continue;
    if (writeKeyText(locked) === writeKeyText(combo)) return cmd;
  }
  return undefined;
}

/** Can this command take these keys? Refuses with a typed reason when not. */
export function checkKeys(id: string, keys: string | readonly string[]): CheckResult {
  const cmd = COMMAND_BY_ID.get(id);
  if (!cmd) return { ok: false, reason: "unknown-command" };
  if (cmd.locked) return { ok: false, reason: "locked-key" };
  const list = asArray(keys);
  const normalized: string[] = [];
  for (const raw of list) {
    const text = normalizeKeyText(raw);
    const combo = parseKeyText(raw);
    if (!text || !combo) return { ok: false, reason: "invalid", key: raw };

    if (!isMac) {
      // Ctrl+Alt is AltGr on Windows and Linux; so are its characters typed alone.
      if (combo.alt && !combo.bare) return { ok: false, reason: "altgr", key: text };
      if (combo.bare && combo.key && ALTGR_CHARS.has(combo.key)) return { ok: false, reason: "altgr", key: text };
    } else if (
      combo.bare && combo.alt && typesText(combo) &&
      cmd.place !== "reader" && cmd.place !== "history"
    ) {
      // ⌥ + typing key alone types a special character in text on the Mac; a
      // command that works everywhere also runs in the editor.
      return { ok: false, reason: "alt-editor", key: text };
    }

    // Fixed keys of a place that meets this command.
    for (const lock of COMMANDS) {
      if (!lock.locked || !placesMeet(lock.place, cmd.place)) continue;
      const hit = lockedMatch(combo, lock);
      if (hit) {
        return { ok: false, reason: SYSTEM_KEYS.has(hit.id) ? "system-key" : "locked-key", key: text, by: hit };
      }
    }

    const isFKey = !!combo.code && F_KEY.test(combo.code);
    const plain = combo.bare && !combo.alt && !combo.ctrl;
    if (plain && !isFKey && (cmd.place === "everywhere" || cmd.place === "editor" || cmd.place === "notes")) {
      return { ok: false, reason: "plain-letter", key: text };
    }
    normalized.push(text);
  }
  return { ok: true, keys: normalized };
}

/**
 * Stop every command and clear the Mac menu keys while recording. Returns a
 * resume function; a second pause nests and does not break the first.
 */
export function pauseShortcuts(): () => void {
  pausedDepth++;
  if (pausedDepth === 1) {
    syncMenu();
    notify();
  }
  let resumed = false;
  return () => {
    if (resumed) return;
    resumed = true;
    pausedDepth = Math.max(0, pausedDepth - 1);
    if (pausedDepth === 0) {
      syncMenu();
      notify();
    }
  };
}


// ── Keyboard Shortcuts sheet rows (12A; replaced by the page in wave 2) ──────
/** One row of the sheet. `actions` borrow their keys from the store; `keys` are fixed labels. */
export type SheetRow = {
  id: string;
  label: string;
  actions?: readonly string[];
  keys?: readonly string[];
  /** Show the first and last key of a range with a dash between (`⌘1 – ⌘8`). */
  range?: boolean;
};
export type SheetGroup = { group: ShortcutGroup; title: string; rows: SheetRow[] };
export type ShortcutRow = { id: string; label: string; keys: string[]; actions?: string[] };

/** Rows the Mac sheet does not list (artboard 16D). */
const pcOnly = (row: SheetRow): SheetRow[] => (isMac ? [] : [row]);

/** Two columns, top to bottom (artboard 12A). */
function sheetColumns(): ReadonlyArray<ReadonlyArray<SheetGroup>> {
  return [
    [
      {
        group: "general",
        title: t("shell.shortcuts.group.general"),
        rows: [
          { id: "search.palette", label: t("shell.shortcuts.row.searchEverything"), actions: ["search.palette"] },
          { id: "search.contextual", label: t("shell.shortcuts.row.find"), actions: ["search.contextual"] },
          { id: "project.new", label: t("shell.shortcuts.row.newProject"), actions: ["project.new"] },
          { id: "project.open", label: t("shell.shortcuts.row.open"), actions: ["project.open"] },
          { id: "settings.open", label: t("shell.shortcuts.row.settings"), actions: ["settings.open"] },
          { id: "help.shortcuts", label: t("shell.shortcuts.row.shortcuts"), actions: ["help.shortcuts"] },
          { id: "window.close", label: t("shell.shortcuts.row.close"), actions: ["window.close"] },
        ],
      },
      {
        group: "navigation",
        title: t("shell.shortcuts.group.navigation"),
        rows: [
          { id: "nav.back-forward", label: t("shell.shortcuts.row.backForward"), actions: ["nav.back", "nav.forward"] },
          {
            id: "go.areas", label: t("shell.shortcuts.row.goToArea"),
            actions: ["go.library", "go.reading", "go.notes", "go.manuscript", "go.frontmatter", "go.citations", "go.history", "go.export"],
            range: true,
          },
          { id: "go.all-projects", label: t("shell.shortcuts.row.allProjects"), actions: ["go.all-projects"] },
          { id: "go.quick-open", label: t("shell.shortcuts.row.quickOpen"), actions: ["go.quick-open"] },
          { id: "go.file-step", label: t("shell.shortcuts.row.fileStep"), actions: ["go.file-back", "go.file-forward"] },
          { id: "view.toggle-sidebar", label: t("shell.shortcuts.row.sidebar"), actions: ["view.toggle-sidebar"] },
          { id: "view.toggle-inspector", label: t("shell.shortcuts.row.inspector"), actions: ["view.toggle-inspector"] },
          { id: "view.preview-window", label: t("shell.shortcuts.row.previewWindow"), actions: ["view.preview-window"] },
          ...pcOnly({ id: "view.fullscreen", label: t("shell.shortcuts.row.fullScreen"), actions: ["view.fullscreen"] }),
        ],
      },
      {
        group: "history",
        title: t("shell.shortcuts.group.history"),
        rows: [
          { id: "version.save", label: t("shell.shortcuts.row.saveMilestone"), actions: ["version.save"] },
          { id: "history.change-step", label: t("shell.shortcuts.row.changeStep"), actions: ["history.next-change", "history.previous-change"] },
        ],
      },
    ],
    [
      {
        group: "writing",
        title: t("shell.shortcuts.group.writing"),
        rows: [
          ...pcOnly({ id: "editor.undo-redo", label: t("shell.shortcuts.row.undoRedo"), keys: [KEY_LABELS.undo, KEY_LABELS.redo] }),
          { id: "editor.bold-italic", label: t("shell.shortcuts.row.boldItalic"), actions: ["editor.bold", "editor.italic"] },
          {
            id: "editor.heading", label: t("shell.shortcuts.row.heading"),
            actions: ["editor.heading-1", "editor.heading-2", "editor.heading-3", "editor.heading-4"],
            range: true,
          },
          { id: "editor.figure", label: t("shell.shortcuts.row.figure"), actions: ["editor.figure"] },
          { id: "editor.comment", label: t("shell.shortcuts.row.comment"), actions: ["editor.comment"] },
          { id: "editor.cite", label: t("shell.shortcuts.row.cite"), keys: ["@"] },
          { id: "editor.quick-fix", label: t("shell.shortcuts.row.quickFix"), actions: ["editor.quick-fix"] },
          { id: "editor.spelling", label: t("shell.shortcuts.row.spelling"), actions: ["editor.spelling"] },
          { id: "editor.definition", label: t("shell.shortcuts.row.definition"), actions: ["editor.definition"] },
          { id: "export.pdf", label: t("shell.shortcuts.row.exportPdf"), actions: ["export.pdf"] },
        ],
      },
      {
        group: "research",
        title: t("shell.shortcuts.group.research"),
        rows: [
          { id: "library.add-paper", label: t("shell.shortcuts.row.addPaper"), actions: ["library.add-paper"] },
          { id: "note.new", label: t("shell.shortcuts.row.newNote"), actions: ["note.new"] },
          { id: "reader.quick-look", label: t("shell.shortcuts.row.quickLook"), keys: isMac ? [KEY_LABELS.enter, "Space"] : [KEY_LABELS.enter] },
          { id: "view.zoom", label: t("shell.shortcuts.row.zoom"), actions: ["view.zoom-in", "view.zoom-out", "view.zoom-reset"] },
          { id: "reader.paper-step", label: t("shell.shortcuts.row.paperStep"), actions: ["reader.next-paper", "reader.previous-paper"] },
          { id: "reader.go-to-page", label: t("shell.shortcuts.row.goToPage"), actions: ["reader.go-to-page"] },
          {
            id: "reader.highlight-color", label: t("shell.shortcuts.row.highlightColor"),
            actions: ["reader.highlight-1", "reader.highlight-2", "reader.highlight-3", "reader.highlight-4"],
            range: true,
          },
          { id: "reader.note-quote", label: t("shell.shortcuts.row.noteQuote"), actions: ["reader.note", "reader.quote"] },
          { id: "reading.queue-move", label: t("shell.shortcuts.row.queueMove"), actions: ["reading.move-up", "reading.move-down"] },
        ],
      },
    ],
  ];
}

/** Key caps of a row: bound keys come from the store, so they cannot drift. */
function rowKeys(row: SheetRow): string[] {
  if (row.actions) {
    const keys = row.actions.flatMap((id) => {
      const label = SHORTCUTS[id]?.split(" / ")[0];
      return label ? [label] : [];
    });
    if (row.range && keys.length > 1) return [keys[0]!, "–", keys[keys.length - 1]!];
    return keys;
  }
  return (row.keys ?? []).filter((k) => k !== undefined && k !== "");
}

/** The sheet's two columns, grouped and in reading order. */
export function shortcutColumns(): Array<Array<{ group: ShortcutGroup; title: string; rows: ShortcutRow[] }>> {
  return sheetColumns().map((column) =>
    column.map((group) => ({
      group: group.group,
      title: group.title,
      rows: group.rows.map((row) => ({
        id: row.id,
        label: row.label,
        keys: rowKeys(row),
        ...(row.actions ? { actions: [...row.actions] } : {}),
      })),
    })),
  );
}

/** Flat reading order (tests, the palette's "Keyboard Shortcuts" action). */
export function shortcutGroups() {
  return shortcutColumns().flat();
}

/** Filter rows for the sheet's search field (label or key sequence); empty groups drop out. */
export function filterShortcutColumns(query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return shortcutColumns();
  return shortcutColumns()
    .map((column) =>
      column
        .map((group) => ({
          ...group,
          rows: group.rows.filter((r) => r.label.toLowerCase().includes(q) || r.keys.join(" ").toLowerCase().includes(q)),
        }))
        .filter((group) => group.rows.length > 0),
    )
    .filter((column) => column.length > 0);
}

/** Rows as one list (search results, tests). */
export function filterShortcutGroups(query: string) {
  return filterShortcutColumns(query).flatMap((column) => column.flatMap((group) => group.rows));
}

// ── Matching ─────────────────────────────────────────────────────────────────
type KeyLike = Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey"> & {
  target?: EventTarget | null;
  key?: string;
  defaultPrevented?: boolean;
  getModifierState?: (key: string) => boolean;
};

function producedChar(e: KeyLike): string | undefined {
  return e.key && e.key.length === 1 ? e.key.toLowerCase() : undefined;
}

/** AltGr types a character; Windows may report it as Ctrl+Alt. Never a shortcut. */
function isAltGr(e: KeyLike): boolean {
  return !isMac && ((e.ctrlKey && e.altKey) || !!e.getModifierState?.("AltGraph"));
}

const isLetterKey = (c: NonNullable<ReturnType<typeof parseKeyText>>): boolean =>
  c.key !== undefined && /^[a-z]$/.test(c.key);

function modifiersMatch(c: NonNullable<ReturnType<typeof parseKeyText>>, e: KeyLike, exactCtrl?: boolean): boolean {
  if (isMac) {
    if (e.metaKey !== !c.bare) return false;
    if (exactCtrl && e.ctrlKey) return false;
    if (c.ctrl !== undefined && c.ctrl !== e.ctrlKey) return false;
    if (c.bare && !c.alt && e.altKey && isLetterKey(c)) return false;
    return true;
  }
  if (e.metaKey) return false;
  if (e.ctrlKey !== !c.bare) return false;
  if (c.bare && !c.alt && e.altKey && isLetterKey(c)) return false;
  return true;
}

function comboMatches(c: NonNullable<ReturnType<typeof parseKeyText>>, e: KeyLike, char: string | undefined, exactCtrl?: boolean): boolean {
  if (!modifiersMatch(c, e, exactCtrl)) return false;
  const charHit = c.key !== undefined && char === c.key;
  const codeHit = c.code !== undefined && c.code === e.code;
  if (c.code !== undefined) {
    if (c.key !== undefined) {
      // A letter follows the printed sign. The physical letter key is only a
      // fallback when the event gives no Latin letter (⌥˚, Cyrillic layout, …).
      const latin = char !== undefined && /^[a-z]$/.test(char);
      if (latin ? !charHit : !codeHit) return false;
    } else if (!codeHit) {
      return false;
    }
    if (c.bare && !c.alt && !c.ctrl && isLetterKey(c)) return true;
    return !!c.shift === e.shiftKey && !!c.alt === e.altKey;
  }
  // Character shortcuts ignore Shift/Option: they only produce the character on
  // this layout (US ⌘+ = ⇧⌘=, QWERTZ ⌘+ = ⌘+; QWERTZ ⌘[ = ⌥⌘5).
  return charHit;
}

/** The one matcher: the command a keydown triggers in `place`, if any. */
export function matchCommand(e: KeyLike, place: CommandPlace): Command["id"] | undefined {
  if (pausedDepth > 0 || e.defaultPrevented) return undefined;
  if (isAltGr(e)) return undefined;
  const char = producedChar(e);
  for (const cmd of CHANGEABLE) {
    if (!runsAt(cmd.place, place)) continue;
    const eff = effectiveNow[cmd.id];
    if (!eff || eff.displaced) continue;
    for (const combo of eff.combos) {
      if (comboMatches(combo, e, char, cmd.exactCtrl)) return cmd.id;
    }
    if (eff.outsideCombos.length && !isTextTarget(e.target)) {
      for (const combo of eff.outsideCombos) {
        if (comboMatches(combo, e, char, cmd.exactCtrl)) return cmd.id;
      }
    }
  }
  return undefined;
}

/** The old global matcher: the command a keydown triggers in the shell (or anywhere global). */
export function matchShortcut(e: KeyLike): Command["id"] | undefined {
  return matchCommand(e, "everywhere");
}

/** Does this key event match this key text? (Pure; used by tests and the recorder.) */
export function keyTextMatchesEvent(text: string, e: KeyLike, exactCtrl?: boolean): boolean {
  const combo = parseKeyText(text);
  if (!combo || isAltGr(e)) return false;
  return comboMatches(combo, e, producedChar(e), exactCtrl);
}

export { editorKeys, type EditorHandlers } from "./editorKeymap";

/** Test hook: start again from no user changes. */
export function resetShortcutsForTests(changes: Record<string, readonly string[]> = {}) {
  pausedDepth = 0;
  lastMenuSent = null;
  replace(compute(changes));
}
