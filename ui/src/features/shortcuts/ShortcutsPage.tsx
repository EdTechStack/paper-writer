/**
 * Settings › Keyboard shortcuts (Issue 13 §3, boards 20A–20G): the picture of
 * the user's keyboard, the place filter, the list and the recorder.
 */
import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount, untrack } from "solid-js";
import { Button } from "~/components/Button";
import { Popover } from "~/components/Popover";
import { SegmentedControl } from "~/components/SegmentedControl";
import { toast } from "~/components/Toast";
import { cx } from "~/components/lib/overlay";
import { t, tn } from "~/i18n";
import { SearchField } from "~/components";
import { type KeyboardLayout, type Result } from "~/ipc/client";
import { isMac } from "~/lib/platform";
import { announce } from "~/shell/LiveRegion";
import { SRow } from "~/features/settings";
import { useSettingsQuery } from "~/features/settings/SettingsSearch";
import { comboLabel, COMMANDS, type Command, type ShortcutGroup } from "~/shell/keyboardMap";
import { parseKeyText } from "~/shell/keyText";
import {
  changedShortcuts,
  checkKeys,
  onShortcutChange,
  pauseShortcuts,
  resetAllShortcuts,
  resetShortcut,
  restoreShortcutChanges,
  setShortcut,
  usedByAll,
  SHORTCUTS,
  refreshKeyboardLayout,
} from "~/shell/shortcuts";
import { Keyboard } from "./Keyboard";
import { KeyPopover } from "./KeyPopover";
import { ReplacePrompt } from "./ReplacePrompt";
import { ShortcutList } from "./ShortcutList";
import { useScreenReady } from "~/shell/screens";
import {
  FALLBACK_LAYOUT,
  NO_MODS,
  buildKeyboard,
  isEmptyMods,
  layerCombo,
  layerEntriesByKey,
  makeMods,
  modsFromKey,
  modsSymbols,
  modifierKeyIdsFor,
  placementsForCommands,
  resolveKeyText,
  toggleMod,
  type KeyModel,
  type Mods,
} from "./keyboardModel";
import { startRecorder, heldModsFromCodes, isModifierEvent, modifierToken, type RecorderSession } from "./recorder";
import { settings } from "~/shell/slots";
import { MOD_SYMBOLS } from "./symbols";
import {
  GROUP_COLOR_VAR,
  GROUP_ORDER,
  PLACE_FILTERS,
  commandById,
  commandLabels,
  currentKeyTexts,
  filterCommands,
  freeKeyChoices,
  groupCommands,
  groupLabel,
  joinNames,
  keyLabels,
  placeFilterLabel,
  plainLabel,
  refusalReasonForFreeKey,
  refusalText,
  type PlaceFilter,
} from "./model";
import { prepareShortcutScreen, takeShortcutScreenPreset } from "./screenPreset";
import type { RecordingState, ReplacePromptState } from "./types";
import s from "./shortcuts.module.css";

const SPECIAL_FIXED = new Set(["fixed:caps", "fixed:fn", "fixed:power", "fixed:menu"]);

function appErrorText(e: { message?: string } | null | undefined): string {
  return e?.message || "Unknown error";
}

/** While Settings searches, mount only plain rows; never the live editor or its listeners. */
export function ShortcutsPage() {
  const settingsQuery = useSettingsQuery();
  return (
    <Show when={!settingsQuery().trim()} fallback={<ShortcutSearchRows query={settingsQuery()} />}>
      <ShortcutsEditor />
    </Show>
  );
}

function openShortcutsWithFilter(filter?: string) {
  prepareShortcutScreen(filter ? { query: filter } : {});
  // Click the Settings sidebar entry, so its search clears too.
  const nav = document.querySelector<HTMLButtonElement>('[data-settings-nav="shortcuts"]');
  if (nav) nav.click();
  else settings.open("shortcuts");
}

function ShortcutSearchRows(props: { query: string }) {
  const commandRows = () => {
    const lower = props.query.trim().toLowerCase();
    if (!lower) return [];
    return COMMANDS.filter((cmd) => cmd.label.toLowerCase().includes(lower)).slice(0, 5);
  };
  const keysOf = (cmd: Command) =>
    commandLabels(cmd).join(" / ") || t("shortcuts.search.noShortcut");
  const open = (filter?: string) => () => openShortcutsWithFilter(filter);
  return (
    <>
      <SRow
        title={t("shortcuts.search.pageTitle")}
        subtitle={t("shortcuts.search.pageSubtitle")}
        keywords="keyboard shortcut shortcuts keys key hotkey hotkeys"
        control={
          <Button
            variant="link"
            aria-label={t("shortcuts.search.openName", { name: t("shortcuts.search.pageTitle") })}
            onClick={open()}
          >
            {t("shortcuts.search.open")}
          </Button>
        }
      />
      <For each={commandRows()}>
        {(cmd) => (
          <SRow
            title={cmd.label}
            subtitle={keysOf(cmd)}
            control={
              <Button
                variant="link"
                aria-label={t("shortcuts.search.openName", { name: cmd.label })}
                onClick={open(cmd.label)}
              >
                {t("shortcuts.search.open")}
              </Button>
            }
          />
        )}
      </For>
    </>
  );
}

function ShortcutsEditor() {
  const preset = takeShortcutScreenPreset();
  const [query, setQuery] = createSignal(preset?.query ?? "");
  const [place, setPlace] = createSignal<PlaceFilter>(preset?.place ?? "all");
  const [revision, setRevision] = createSignal(0);
  const [layout, setLayout] = createSignal<KeyboardLayout | null>(null);
  const [loaded, setLoaded] = createSignal(false);
  const [sticky, setSticky] = createSignal<Mods>(modsFromKey(preset?.layer ?? "mod"));
  const [held, setHeld] = createSignal<{ mods: Mods; codes: string[] }>(
    preset?.heldCodes
      ? { mods: heldModsFromCodes(preset.heldCodes), codes: [...preset.heldCodes] }
      : { mods: NO_MODS, codes: [] },
  );
  const [recording, setRecording] = createSignal<RecordingState | null>(preset?.recording ?? null);
  const [prompt, setPromptState] = createSignal<ReplacePromptState | null>(preset?.prompt ?? null);
  const [keyPopover, setKeyPopover] = createSignal<{ keyId: string; anchor: HTMLElement } | null>(null);
  const [pointedKeyId, setHoveredKeyId] = createSignal<string | null>(null);
  const [pointedRowId, setHoveredRowId] = createSignal<string | null>(null);
  // While new keys are pressed (or a taken key asks), the picture shows only those keys.
  const capturing = () => !!recording() || !!prompt();
  const hoveredKeyId = () => (capturing() ? null : pointedKeyId());
  const hoveredRowId = () => (capturing() ? null : pointedRowId());
  const [activeKeyId, setActiveKeyId] = createSignal<string | null>(null);
  const [errorMsg, setErrorMsg] = createSignal<string | null>(null);
  const [resetOpen, setResetOpen] = createSignal(false);
  const [resetAnchor, setResetAnchor] = createSignal<HTMLElement>();
  const [scrollToId, setScrollToId] = createSignal<string | null>(preset?.scrollTo ?? null);
  const [scrollSeq, setScrollSeq] = createSignal(preset?.scrollTo ? 1 : 0);
  const [focusRequest, setFocusRequest] = createSignal<{ id: string; seq: number } | null>(null);
  const [rowEls, setRowEls] = createSignal<Record<string, HTMLElement>>({});
  const [narrow, setNarrow] = createSignal(preset?.narrow ?? false);
  let focusSeq = 0;
  let searchInput: HTMLInputElement | undefined;

  useScreenReady(() => loaded());

  // ── Layout and store wiring ────────────────────────────────────────────────
  onMount(() => {
    onCleanup(onShortcutChange(() => setRevision((v) => v + 1)));

    const loadLayout = async () => {
      const r = await refreshKeyboardLayout();
      if (r.ok) setLayout(r.data);
      else if (!layout()) setLayout(FALLBACK_LAYOUT);
      setLoaded(true);
    };
    void loadLayout();
    const onFocus = () => void loadLayout();
    window.addEventListener("focus", onFocus);
    onCleanup(() => window.removeEventListener("focus", onFocus));

    const mq =
      typeof window !== "undefined" && typeof window.matchMedia === "function"
        ? window.matchMedia("(max-width: 1239px)")
        : undefined;
    if (mq) {
      const apply = () => {
        if (!preset?.narrow) setNarrow(mq.matches);
      };
      apply();
      mq.addEventListener?.("change", apply);
      onCleanup(() => mq.removeEventListener?.("change", apply));
    }

    // Holding a modifier shows its layer while held (outside recording).
    const onModDown = (e: KeyboardEvent) => {
      if (recording() || !isModifierEvent(e)) return;
      const token = modifierToken(e);
      if (!token) return;
      setHeld((cur) => {
        const codes = cur.codes.includes(e.code) ? cur.codes : [...cur.codes, e.code];
        const mods = makeMods({ ...cur.mods, [token]: true });
        return { mods, codes };
      });
    };
    const onModUp = (e: KeyboardEvent) => {
      if (recording() || !isModifierEvent(e)) return;
      setHeld((cur) => {
        const codes = cur.codes.filter((c) => c !== e.code);
        const mods = makeMods({
          mod: codes.some((c) => c.startsWith("Meta") || c === "OS" || (!isMac && c.startsWith("Control"))),
          ctrl: isMac && codes.some((c) => c.startsWith("Control")),
          alt: codes.some((c) => c.startsWith("Alt")),
          shift: codes.some((c) => c.startsWith("Shift")),
        });
        return { mods, codes };
      });
    };
    const onWindowBlur = () => {
      if (recording()?.prepared || prompt()?.prepared) return; // a deep link's picture keeps its state
      if (recording()) cancelRecording();
      else {
        if (prompt()) setPromptState(null);
        resetHeld();
      }
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") onWindowBlur();
    };
    window.addEventListener("keydown", onModDown);
    window.addEventListener("keyup", onModUp);
    window.addEventListener("blur", onWindowBlur);
    document.addEventListener("visibilitychange", onVisibility);
    onCleanup(() => {
      window.removeEventListener("keydown", onModDown);
      window.removeEventListener("keyup", onModUp);
      window.removeEventListener("blur", onWindowBlur);
      document.removeEventListener("visibilitychange", onVisibility);
    });
  });

  // ── Pure derived state ─────────────────────────────────────────────────────
  const kb = createMemo(() => buildKeyboard(layout() ?? FALLBACK_LAYOUT));
  const changes = createMemo(() => {
    revision();
    return changedShortcuts();
  });
  const changedCount = () => Object.keys(changes()).length;
  const activeMods = createMemo(() => {
    const h = held().mods;
    return isEmptyMods(h) ? sticky() : h;
  });
  const filtered = createMemo(() => {
    revision();
    return filterCommands(query(), place());
  });
  const groups = createMemo(() => groupCommands(filtered()));
  const filtering = () => query().trim().length > 0;
  // What a key does always comes from all commands. The filter and place only
  // choose which commands the list and the picture draw as matches.
  const placements = createMemo(() => {
    revision();
    return placementsForCommands(COMMANDS, kb());
  });
  const layerEntries = createMemo(() => layerEntriesByKey(placements(), activeMods()));
  const matchedPlacements = createMemo(() => placementsForCommands(filtered(), kb()));
  const matchKeyIds = createMemo(() =>
    filtering() || place() !== "all" ? new Set(layerEntriesByKey(matchedPlacements(), activeMods()).keys()) : null,
  );
  const noResult = () => filtered().length === 0;

  const hoveredKeyCommands = createMemo(() => {
    const id = hoveredKeyId();
    if (!id) return new Set<string>();
    const ent = layerEntries().get(id);
    return new Set((ent?.all ?? []).map((e) => e.command.id));
  });

  const rowHighlightKeys = createMemo(() => {
    const id = hoveredRowId();
    const set = new Set<string>();
    if (!id) return set;
    const cmd = commandById(id);
    if (!cmd) return set;
    const kbv = kb();
    for (const text of textsOf(cmd)) {
      const p = resolveKeyText(text, kbv);
      if (!p) continue;
      set.add(p.keyId);
      for (const kid of modifierKeyIdsFor(p.mods, kbv)) set.add(kid);
    }
    return set;
  });

  const pressedKeyIds = createMemo(() => {
    const set = new Set<string>();
    const kbv = kb();
    const p = prompt();
    if (p) {
      for (const text of p.keys) {
        const hit = resolveKeyText(text, kbv);
        if (hit) set.add(hit.keyId);
      }
    }
    if (recording()?.prepared && preset?.pressedText) {
      const hit = resolveKeyText(preset.pressedText, kbv);
      if (hit) set.add(hit.keyId);
    }
    return set;
  });

  // ── Focus and pause bookkeeping ────────────────────────────────────────────
  createEffect(() => {
    const fr = focusRequest();
    if (!fr) return;
    const el = rowEls()[fr.id];
    if (!el) return;
    queueMicrotask(() => {
      el.focus({ preventScroll: true });
      setFocusRequest((cur) => (cur && cur.seq === fr.seq ? null : cur));
    });
  });

  const requestFocusRow = (id: string) => {
    focusSeq += 1;
    setFocusRequest({ id, seq: focusSeq });
  };

  const recordingActive = createMemo(() => !!recording(), undefined, { equals: (a, b) => a === b });
  const promptActive = createMemo(() => !!prompt(), undefined, { equals: (a, b) => a === b });
  let resumeRecordPause: (() => void) | null = null;
  let resumePromptPause: (() => void) | null = null;

  createEffect(() => {
    if (recordingActive()) {
      if (!resumeRecordPause) resumeRecordPause = pauseShortcuts();
    } else if (resumeRecordPause) {
      resumeRecordPause();
      resumeRecordPause = null;
    }
  });

  createEffect(() => {
    if (promptActive()) {
      if (!resumePromptPause) resumePromptPause = pauseShortcuts();
    } else if (resumePromptPause) {
      resumePromptPause();
      resumePromptPause = null;
    }
  });

  // ── Recorder (capture listeners) ───────────────────────────────────────────
  const showRecorder = createMemo(
    () => {
      const r = recording();
      return !!r && !r.prepared && !prompt();
    },
    undefined,
    { equals: (a, b) => a === b },
  );
  let recorder: RecorderSession | null = null;
  createEffect(() => {
    if (!showRecorder()) {
      recorder?.stop();
      recorder = null;
      return;
    }
    const r = untrack(recording);
    if (!r) return;
    recorder?.stop();
    const session = startRecorder({
      onModifiers: (mods, codes, down) => {
        setHeld({ mods, codes });
        // Releasing a modifier only changes the held keys. The last key's reason
        // stays readable until the next key goes down (a modifier alone counts).
        if (!down) return;
        setRecording((cur) =>
          cur && cur.commandId === r.commandId
            ? {
                ...cur,
                display: isEmptyMods(mods) ? "" : modsSymbols(mods),
                full: false,
                refusal: null,
              }
            : cur,
        );
      },
      onKey: (text) => attemptRecord(text),
      onInvalidKey: (event) => {
        const altgr =
          !isMac &&
          ((event.ctrlKey && event.altKey) ||
            !!event.getModifierState?.("AltGraph"));
        const message = refusalReasonForFreeKey(altgr ? "altgr" : "invalid");
        const keys =
          event.key && event.key.length === 1 ? event.key : modsSymbols(activeMods());
        setRecording((cur) =>
          cur && cur.commandId === r.commandId
            ? { ...cur, display: keys, full: true, refusal: { keys, message } }
            : cur,
        );
        announce(message, { priority: "assertive", key: "shortcut-refusal" });
      },
      onEscape: () => cancelRecording(),
      onRemove: () => {
        const cmd = commandById(r.commandId);
        if (cmd) void removeShortcut(cmd);
      },
      isOutside: (target) => !(rowEls()[r.commandId]?.contains(target as Node)),
      onOutside: () => cancelRecording(),
      onBlur: () => cancelRecording(),
    });
    recorder = session;
    onCleanup(() => {
      session.stop();
      if (recorder === session) recorder = null;
    });
  });

  // Prompt keyboard: Enter replaces, Esc goes back to recording (or closes).
  createEffect(() => {
    const p = prompt();
    if (!p) return;
    const onKey = (e: KeyboardEvent) => {
      if (!prompt()) return;
      if (e.key === "Enter") {
        // A focused button handles its own Enter (Replace has first focus; Enter on Cancel cancels).
        const active = document.activeElement as HTMLElement | null;
        if (active?.tagName === "BUTTON" && !active.hasAttribute("disabled")) return;
        e.preventDefault();
        e.stopPropagation();
        void confirmReplace();
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        promptEscape();
      }
    };
    document.addEventListener("keydown", onKey, true);
    onCleanup(() => document.removeEventListener("keydown", onKey, true));
  });

  // Preset prompt and anchor: wait for the row element and the deep-link scroll.
  createEffect(() => {
    const p = prompt();
    if (!p || p.anchor) return;
    const el = rowEls()[p.commandId];
    if (!el) return;
    const timer = setTimeout(() => {
      setPromptState((cur) => (cur && !cur.anchor ? { ...cur, anchor: el } : cur));
    }, 0);
    onCleanup(() => clearTimeout(timer));
  });

  onCleanup(() => {
    recorder?.stop();
    recorder = null;
    resumeRecordPause?.();
    resumeRecordPause = null;
    resumePromptPause?.();
    resumePromptPause = null;
  });

  // ── Actions ────────────────────────────────────────────────────────────────
  function textsOf(cmd: Command): readonly string[] {
    revision();
    return currentKeyTexts(cmd);
  }

  function toggleSticky(token: "mod" | "ctrl" | "alt" | "shift") {
    setKeyPopover(null);
    setHoveredKeyId(null);
    setSticky((m) => toggleMod(m, token));
  }

  function toggleAltGr() {
    setKeyPopover(null);
    setSticky((m) => {
      const on = m.mod && m.alt;
      return on ? makeMods({ ...m, mod: false, alt: false }) : makeMods({ ...m, mod: true, alt: true });
    });
  }

  function activateKey(key: KeyModel, el: HTMLElement) {
    if (recording() || prompt()) return;
    if (key.kind === "modifier" && key.token) {
      toggleSticky(key.token);
      return;
    }
    if (key.id === "fixed:altgr") {
      toggleAltGr();
      return;
    }
    setActiveKeyId(key.id);
    setKeyPopover({ keyId: key.id, anchor: el });
  }

  function resetHeld() {
    setHeld({ mods: NO_MODS, codes: [] });
  }

  /** Every way out of a recording or replace prompt clears the field and the held modifier picture. */
  function endRecording() {
    setRecording(null);
    setPromptState(null);
    resetHeld();
  }

  function startRecording(cmd: Command, ensureVisible = false) {
    setErrorMsg(null);
    setKeyPopover(null);
    setResetOpen(false);
    setHoveredRowId(null);
    setHoveredKeyId(null);
    resetHeld();
    setRecording({ commandId: cmd.id, display: "", full: false, refusal: null });
    if (ensureVisible) {
      setScrollToId(cmd.id);
      setScrollSeq((n) => n + 1);
    }
    announce(t("shortcuts.record.start", { name: plainLabel(cmd.label) }), { key: "shortcuts" });
    queueMicrotask(() => rowEls()[cmd.id]?.focus({ preventScroll: true }));
  }

  function cancelRecording() {
    const r = recording();
    if (!r) return;
    endRecording();
    announce(t("shortcuts.record.cancel"), { key: "shortcuts" });
    requestFocusRow(r.commandId);
  }

  function showSaveError(e: { message?: string } | null | undefined) {
    const msg = t("shortcuts.saveFailed", { message: appErrorText(e) });
    setErrorMsg(msg);
    announce(msg, { priority: "assertive", key: "shortcut-error" });
  }

  function openReplace(
    cmd: Command,
    others: readonly Command[],
    keys: readonly string[],
    fromRecording: boolean,
    anchor: HTMLElement | null,
  ) {
    const keysLabel = keyLabels(keys).join(" / ");
    setPromptState({
      commandId: cmd.id,
      keys: [...keys],
      keysLabel,
      otherIds: others.map((other) => other.id),
      fromRecording,
      anchor,
      prepared: fromRecording && !!recording()?.prepared,
    });
    announce(
      t("shortcuts.replace.announce", { keys: keysLabel, name: joinNames(others.map((other) => other.label)) }),
      { priority: "assertive", key: "shortcut-replace" },
    );
  }

  function attemptRecord(text: string) {
    const r = recording();
    if (!r) return;
    const cmd = commandById(r.commandId);
    if (!cmd) {
      cancelRecording();
      return;
    }
    setErrorMsg(null);
    const display = comboLabel(parseKeyText(text) ?? { key: text });
    const check = checkKeys(cmd.id, [text]);
    if (!check.ok) {
      const message = refusalText(check, layout() ?? undefined);
      setRecording({ ...r, display, full: true, refusal: { keys: display, message } });
      announce(message, { priority: "assertive", key: "shortcut-refusal" });
      return;
    }
    const others = usedByAll(check.keys, cmd.place, cmd.id);
    setRecording({ ...r, display, full: true, refusal: null });
    if (others.length) {
      openReplace(cmd, others, check.keys, true, rowEls()[cmd.id] ?? null);
      return;
    }
    void commitShortcut(cmd, check.keys, true);
  }

  async function commitShortcut(cmd: Command, keys: readonly string[], fromRecording: boolean) {
    setErrorMsg(null);
    if (fromRecording) endRecording();
    const r = await setShortcut(cmd.id, keys);
    if (!r.ok) {
      showSaveError(r.error);
      if (fromRecording) requestFocusRow(cmd.id);
      return;
    }
    const labels = keyLabels(keys).join(" / ");
    announce(t("shortcuts.toast.saved", { name: plainLabel(cmd.label), keys: labels }), { key: "shortcuts" });
    if (fromRecording) requestFocusRow(cmd.id);
  }

  async function removeShortcut(cmd: Command) {
    setErrorMsg(null);
    if (recording()?.commandId === cmd.id) endRecording();
    setKeyPopover(null);
    const r = await setShortcut(cmd.id, []);
    if (!r.ok) {
      showSaveError(r.error);
      return;
    }
    announce(t("shortcuts.toast.removed", { name: plainLabel(cmd.label) }), { key: "shortcuts" });
    requestFocusRow(cmd.id);
  }

  async function resetOne(cmd: Command) {
    setErrorMsg(null);
    const r = await resetShortcut(cmd.id);
    if (!r.ok) {
      showSaveError(r.error);
      return;
    }
    announce(t("shortcuts.toast.resetOne", { name: plainLabel(cmd.label) }), { key: "shortcuts" });
    requestFocusRow(cmd.id);
  }

  function promptCancel() {
    const p = prompt();
    if (!p) return;
    if (p.fromRecording) cancelRecording();
    else {
      setPromptState(null);
      resetHeld();
    }
  }

  function promptEscape() {
    const p = prompt();
    if (!p) return;
    if (p.fromRecording) {
      setPromptState(null);
      setRecording((cur) => (cur ? { ...cur, display: "", full: false, refusal: null } : cur));
      resetHeld();
      const el = rowEls()[p.commandId];
      el?.focus({ preventScroll: true });
    } else {
      setPromptState(null);
      resetHeld();
    }
  }

  async function confirmReplace() {
    const p = prompt();
    if (!p) return;
    const cmd = commandById(p.commandId);
    const others = p.otherIds.map(commandById).filter((c): c is Command => !!c);
    if (!cmd || !others.length) {
      endRecording();
      return;
    }
    const before = changedShortcuts();
    setErrorMsg(null);
    endRecording();
    const r = await setShortcut(cmd.id, p.keys);
    if (!r.ok) {
      showSaveError(r.error);
      requestFocusRow(cmd.id);
      return;
    }
    const after = changedShortcuts();
    const keysLabel = keyLabels(p.keys).join(" / ");
    const title = t("shortcuts.toast.replacedTitle", { keys: keysLabel, name: plainLabel(cmd.label) });
    const meta = others
      .map((other) => {
        const now = keyLabels(textsOf(other));
        return now.length
          ? t("shortcuts.toast.replacedMetaOther", { name: plainLabel(other.label), keys: now.join(" / ") })
          : t("shortcuts.toast.replacedMeta", { name: plainLabel(other.label) });
      })
      .join("; ");
    const undoIds = differingIds(before, after);
    toast.show({
      title,
      meta,
      tone: "success",
      timestamp: "now",
      duration: 10000,
      actions: [
        { label: t("shortcuts.toast.undo"), onClick: () => void undoReplace(before, after, undoIds) },
      ],
    });
    announce(`${title}. ${meta}`, { key: "shortcuts" });
    requestFocusRow(cmd.id);
  }

  function sameKeys(a: readonly string[] | undefined, b: readonly string[] | undefined): boolean {
    if (!a || !b) return !a && !b;
    return a.length === b.length && a.every((k, i) => k === b[i]);
  }

  /** Every command whose stored change differs between `before` and `after`. */
  function differingIds(before: Record<string, string[]>, after: Record<string, string[]>): string[] {
    const ids = new Set([...Object.keys(before), ...Object.keys(after)]);
    return [...ids].filter((id) => !sameKeys(before[id], after[id]));
  }

  /** Undo only the commands of this step whose state has not changed since. */
  async function undoStep(
    before: Record<string, string[]>,
    after: Record<string, string[]>,
    ids: readonly string[],
  ): Promise<Result<Record<string, string[]>>> {
    const current = changedShortcuts();
    const restoreIds = ids.filter((id) => sameKeys(current[id], after[id]));
    if (restoreIds.length === 0) return { ok: true, data: { ...current } };
    return restoreShortcutChanges(before, restoreIds);
  }

  async function undoReplace(
    before: Record<string, string[]>,
    after: Record<string, string[]>,
    ids: readonly string[],
  ) {
    setErrorMsg(null);
    const r = await undoStep(before, after, ids);
    if (!r.ok) {
      showSaveError(r.error);
      return;
    }
    announce(t("shortcuts.toast.undone"), { key: "shortcuts" });
  }

  function openResetConfirm(e: MouseEvent & { currentTarget: HTMLButtonElement }) {
    setResetAnchor(e.currentTarget);
    setResetOpen(true);
  }

  async function confirmResetAll() {
    const before = changedShortcuts();
    const count = Object.keys(before).length;
    setResetOpen(false);
    setErrorMsg(null);
    const r = await resetAllShortcuts();
    if (!r.ok) {
      showSaveError(r.error);
      return;
    }
    const after = changedShortcuts();
    const title = t("shortcuts.toast.resetTitle");
    const meta = tn("shortcuts.toast.resetMeta", count);
    toast.show({
      title,
      meta,
      tone: "success",
      timestamp: "now",
      duration: 10000,
      actions: [
        { label: t("shortcuts.toast.undo"), onClick: () => void undoResetAll(before, after, Object.keys(before)) },
      ],
    });
    announce(`${title}. ${meta}`, { key: "shortcuts" });
  }

  async function undoResetAll(
    before: Record<string, string[]>,
    after: Record<string, string[]>,
    ids: readonly string[],
  ) {
    setErrorMsg(null);
    const r = await undoStep(before, after, ids);
    if (!r.ok) {
      showSaveError(r.error);
      return;
    }
    announce(t("shortcuts.toast.undoneReset"), { key: "shortcuts" });
  }

  function chooseFromKeyPopover(cmd: Command, rawKeys: string[], anchor: HTMLElement) {
    const check = checkKeys(cmd.id, rawKeys);
    if (!check.ok) {
      const msg = refusalText(check, layout() ?? undefined);
      announce(msg, { priority: "assertive", key: "shortcut-refusal" });
      return;
    }
    const others = usedByAll(check.keys, cmd.place, cmd.id);
    setKeyPopover(null);
    if (others.length) {
      openReplace(cmd, others, check.keys, false, anchor);
      return;
    }
    void commitShortcut(cmd, check.keys, false);
  }

  function clearFilter() {
    setQuery("");
    queueMicrotask(() => searchInput?.focus());
  }

  function changePlace(next: PlaceFilter) {
    setPlace(next);
    setKeyPopover(null);
    setHoveredKeyId(null);
    setHoveredRowId(null);
    setActiveKeyId(null);
  }

  // ── Popover data for the clicked key ───────────────────────────────────────
  const popoverData = createMemo(() => {
    const p = keyPopover();
    if (!p) return null;
    const kbv = kb();
    const key = kbv.byId.get(p.keyId);
    if (!key) return null;
    const mods = activeMods();
    const combo = layerCombo(key, mods, kbv);
    const ent = layerEntries().get(key.id);
    let state: "used" | "free" | "fixed";
    if (ent?.locked.length) state = "fixed";
    else if (ent?.changeable.length) state = "used";
    else if (key.system || SPECIAL_FIXED.has(key.id)) state = "fixed";
    else state = "free";

    let candidates: Command[] = [];
    let reason: string | null = null;
    if (state === "free") {
      const info = freeKeyChoices(combo.text, mods);
      candidates = info.candidates;
      reason = info.reason;
    }
    const fixedName = key.system
      ? (key.name ?? key.label)
      : SPECIAL_FIXED.has(key.id)
        ? key.spoken
        : undefined;
    return {
      anchor: p.anchor,
      keyModel: key,
      kb: kbv,
      mods,
      combo,
      state,
      entries: ent,
      candidates,
      freeReason: reason,
      fixedName,
    };
  });

  const quickOpenLabel = () => SHORTCUTS["go.quick-open"] ?? comboLabel({ key: "p" });

  const legendItems = () => [...GROUP_ORDER];
  const resetCount = () => changedCount();
  const promptReady = () => {
    const p = prompt();
    return p && p.anchor ? p : null;
  };

  return (
    <div class={cx(s.page, narrow() && s.pageNarrow)} data-shortcuts-page="">
      <div class={s.top}>
        <Keyboard
          kb={kb()}
          mods={activeMods()}
          entriesByKey={layerEntries()}
          matchKeyIds={matchKeyIds()}
          highlightKeyIds={rowHighlightKeys()}
          highlightName={commandById(hoveredRowId() ?? "")?.short ?? null}
          pressedKeyIds={pressedKeyIds()}
          changedIds={new Set(Object.keys(changes()))}
          heldCodes={recording() ? held().codes : null}
          hoveredKeyId={hoveredKeyId()}
          activeKeyId={activeKeyId()}
          onActiveKeyId={setActiveKeyId}
          onHoverKey={setHoveredKeyId}
          onActivateKey={activateKey}
          dimmed={noResult()}
          narrow={narrow()}
        />

        <div class={s.legend} role="group" aria-label={t("shortcuts.group.legend")}>
          <div class={s.legendGroups}>
            <For each={legendItems()}>
              {(group) => (
                <span class={s.legendItem} title={groupLabel(group)}>
                  <span
                    class={s.legendSwatch}
                    style={{ "--swatch": `var(${GROUP_COLOR_VAR[group as ShortcutGroup]})` }}
                    aria-hidden="true"
                  />
                  <span class={s.legendLabel}>{groupLabel(group)}</span>
                </span>
              )}
            </For>
            <span class={s.legendItem} title={t("shortcuts.group.fixed")}>
              <span class={cx(s.legendSwatch, s.legendSwatchFixed)} aria-hidden="true" />
              <span class={s.legendLabel}>{t("shortcuts.group.fixed")}</span>
            </span>
          </div>
          <div class={s.legendStatus} aria-live="polite">
            <Show
              when={!noResult()}
              fallback={
                <>
                  <span class={s.statusStrong}>{t("shortcuts.status.noKey")}</span>
                  <span class={s.statusDot}>·</span>
                  <span class={s.statusHint}>{t("shortcuts.status.noKeyHint")}</span>
                </>
              }
            >
              <Show
                when={!prompt()}
                fallback={
                  <>
                    <span class={s.statusStrong}>{t("shortcuts.status.taken", { keys: prompt()!.keysLabel })}</span>
                    <span class={s.statusDot}>·</span>
                    <span class={s.statusHint}>{t("shortcuts.status.takenHint")}</span>
                  </>
                }
              >
                <Show
                  when={!recording()}
                  fallback={
                    <>
                      <span class={s.statusStrong}>
                        {t("shortcuts.status.recording", {
                          name: plainLabel(commandById(recording()!.commandId)?.label ?? ""),
                        })}
                      </span>
                      <span class={s.statusDot}>·</span>
                      <span class={s.statusHint}>{t("shortcuts.status.recordingHint")}</span>
                    </>
                  }
                >
                  <span class={s.statusStrong}>
                    {isEmptyMods(activeMods())
                      ? t("shortcuts.showingSingle")
                      : t("shortcuts.showing", { mods: modsSymbols(activeMods()) })}
                  </span>
                  <span class={s.statusDot}>·</span>
                  <span class={s.statusHint}>
                    {changedCount() > 0
                      ? t("shortcuts.status.changed")
                      : t("shortcuts.hold", {
                          mods: isMac
                            ? `${MOD_SYMBOLS.mod} ${MOD_SYMBOLS.alt} ${MOD_SYMBOLS.shift} ${MOD_SYMBOLS.ctrl}`
                            : "Ctrl, Alt or Shift",
                        })}
                  </span>
                </Show>
              </Show>
            </Show>
          </div>
        </div>

        <div class={s.filterRow}>
          <SearchField
            variant="sheet"
            class={s.filterField}
            clearable
            placeholder={t("shortcuts.filter.placeholder", { quickOpen: quickOpenLabel() })}
            value={query()}
            onInput={(value) => {
              setQuery(value);
              setKeyPopover(null);
            }}
            inputRef={(el) => {
              searchInput = el;
              el.setAttribute("aria-label", t("shortcuts.filter.placeholder", { quickOpen: quickOpenLabel() }));
            }}
          />
          <SegmentedControl
            class={s.placeFilter}
            variant="compact"
            label={t("shortcuts.placeFilterLabel")}
            value={place()}
            onChange={(v) => changePlace(v)}
            options={PLACE_FILTERS.map((f) => ({ value: f, label: placeFilterLabel(f) }))}
          />
          <div class={s.filterSpacer} />
          <Show when={changedCount() > 0}>
            <span class={s.changedCount}>{t("shortcuts.changedCount", { count: changedCount() })}</span>
          </Show>
          <button
            type="button"
            class={cx(s.resetAll, changedCount() === 0 && s.resetAllDisabled)}
            disabled={changedCount() === 0}
            onClick={(e) => openResetConfirm(e)}
          >
            {t("shortcuts.resetAll")}
          </button>
        </div>

        <Show when={errorMsg()}>
          <div class={s.errorBanner} role="alert">
            {errorMsg()}
          </div>
        </Show>

        <ShortcutList
          groups={groups()}
          query={query()}
          changes={changes()}
          revision={revision()}
          recording={recording()}
          promptOpen={!!prompt()}
          capturing={capturing()}
          highlightIds={hoveredKeyCommands()}
          scrollToId={scrollToId()}
          scrollSeq={scrollSeq()}
          onHoverRow={setHoveredRowId}
          onStartRecord={(cmd) => startRecording(cmd)}
          onRemove={(cmd) => void removeShortcut(cmd)}
          onReset={(cmd) => void resetOne(cmd)}
          onRowRef={(id, el) =>
            setRowEls((prev) => (prev[id] === el ? prev : { ...prev, [id]: el }))
          }
          onClearFilter={clearFilter}
          quickOpenLabel={quickOpenLabel()}
        />
      </div>

      <Show when={popoverData()}>
        {(data) => (
          <KeyPopover
            anchor={data().anchor}
            keyModel={data().keyModel}
            kb={data().kb}
            mods={data().mods}
            combo={data().combo}
            state={data().state}
            entries={data().entries}
            fixedName={data().fixedName}
            candidates={data().candidates}
            freeReason={data().freeReason}
            onClose={() => setKeyPopover(null)}
            onStartRecord={(cmd) => {
              setKeyPopover(null);
              startRecording(cmd, true);
            }}
            onRemove={(cmd) => {
              setKeyPopover(null);
              void removeShortcut(cmd);
            }}
            onChooseCommand={(cmd, keys) => chooseFromKeyPopover(cmd, keys, data().anchor)}
          />
        )}
      </Show>

      <Show when={promptReady()}>
        {(p) => {
          const cmd = () => commandById(p().commandId);
          const others = () => p().otherIds.map(commandById).filter((c): c is Command => !!c);
          return (
            <Show when={cmd() && others().length}>
              <ReplacePrompt
                anchor={p().anchor!}
                command={cmd()!}
                others={others()}
                keysLabel={p().keysLabel}
                willLoseAll={others().every((o) => textsOf(o).every((k) => p().keys.includes(k)))}
                onReplace={() => void confirmReplace()}
                onCancel={promptCancel}
                onEscape={promptEscape}
              />
            </Show>
          );
        }}
      </Show>

      <Show when={resetOpen() && resetAnchor()}>
        <Popover
          open
          onClose={() => setResetOpen(false)}
          anchor={resetAnchor()!}
          placement="bottom-end"
          offset={8}
          material="plain"
          width={360}
          class={s.confirmPopover}
          label={t("shortcuts.confirm.title")}
        >
          <div class={s.confirmCard}>
            <p class={s.confirmTitle}>{t("shortcuts.confirm.title")}</p>
            <p class={s.confirmBody}>{tn("shortcuts.confirm.body", resetCount())}</p>
            <div class={s.confirmActions}>
              <Button variant="secondary" size={30} onClick={() => setResetOpen(false)}>
                {t("shortcuts.replace.cancel")}
              </Button>
              <Button variant="primary" size={30} data-autofocus onClick={() => void confirmResetAll()}>
                {tn("shortcuts.confirm.button", resetCount())}
              </Button>
            </div>
          </div>
        </Popover>
      </Show>
    </div>
  );
}
