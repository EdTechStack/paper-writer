/**
 * Recording logic without UI: capture-phase listeners while the user presses
 * the new keys. Everything is prevented from reaching the app; Esc cancels,
 * bare Delete/Backspace removes, releasing modifiers updates the live field.
 */
import { isMac } from "~/lib/platform";
import { keyTextOf } from "~/shell/keyText";
import { makeMods, modsSymbols, type Mods } from "./keyboardModel";

export type RecorderOptions = {
  /** Called when the held modifiers change (for the live "⇧⌘" field); `down` is true only for a modifier key press. */
  onModifiers: (mods: Mods, heldCodes: string[], down: boolean) => void;
  /** A full key was pressed; `text` is from `keyTextOf`. */
  onKey: (text: string, event: KeyboardEvent) => void;
  /** A non-modifier key produced no key text (dead key, AltGr, unmappable). */
  onInvalidKey: (event: KeyboardEvent) => void;
  /** Esc was pressed alone/with modifiers: cancel recording. */
  onEscape: () => void;
  /** Bare Backspace or Delete: remove the shortcut. */
  onRemove: () => void;
  /** Pointer went down outside the recording field (return true = outside). */
  isOutside: (target: EventTarget | null) => boolean;
  onOutside: () => void;
  onBlur: () => void;
};

export type RecorderSession = { stop: () => void; active: () => boolean };

const MODIFIER_KEYS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "OS"]);

export function modifierToken(e: Pick<KeyboardEvent, "code" | "key">): keyof Mods | null {
  const code = e.code ?? "";
  if (code.startsWith("Shift") || e.key === "Shift") return "shift";
  if (isMac) {
    if (code.startsWith("Meta") || e.key === "Meta") return "mod";
    if (code.startsWith("Control") || e.key === "Control") return "ctrl";
    if (code.startsWith("Alt") || e.key === "Alt") return "alt";
  } else {
    if (code.startsWith("Control") || e.key === "Control") return "mod";
    if (code.startsWith("Alt") || e.key === "Alt") return "alt";
  }
  return null;
}

export function isModifierEvent(e: Pick<KeyboardEvent, "code" | "key">): boolean {
  return MODIFIER_KEYS.has(e.key) || /^(Shift|Control|Alt|Meta|OS)(Left|Right)$/.test(e.code ?? "");
}

export function heldModsFromCodes(codes: Iterable<string>): Mods {
  const set = new Set(codes);
  const has = (prefix: string) => [...set].some((c) => c.startsWith(prefix));
  if (isMac) {
    return makeMods({
      mod: has("Meta") || set.has("OS"),
      ctrl: has("Control"),
      alt: has("Alt"),
      shift: has("Shift"),
    });
  }
  return makeMods({
    mod: has("Control") || has("Meta") || has("OS"),
    alt: has("Alt"),
    shift: has("Shift"),
  });
}

/** "⇧⌘" (Mac) or "Ctrl+Shift" (PC) while modifiers are held. */
export function heldModifiersText(mods: Mods): string {
  return modsSymbols(mods);
}

export function startRecorder(opts: RecorderOptions): RecorderSession {
  let active = true;
  const held = new Map<string, string>(); // event.code → token

  const emitModifiers = (down = false) => {
    const codes = [...held.keys()];
    const mods = heldModsFromCodes(codes);
    opts.onModifiers(mods, codes, down);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (!active) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      opts.onEscape();
      return;
    }
    if (isModifierEvent(e)) {
      e.preventDefault();
      e.stopPropagation();
      const token = modifierToken(e);
      const code = e.code || e.key;
      if (token) held.set(code, token);
      else if (e.key === "AltGraph") held.set(code, "altgr");
      emitModifiers(true);
      return;
    }
    // Any other key: the app never sees it.
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    const bare = !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey;
    if (bare && (e.key === "Backspace" || e.key === "Delete")) {
      opts.onRemove();
      return;
    }
    const text = keyTextOf(e);
    if (!text) {
      opts.onInvalidKey(e);
      return;
    }
    opts.onKey(text, e);
  };

  const onKeyUp = (e: KeyboardEvent) => {
    if (!active) return;
    if (isModifierEvent(e)) {
      e.preventDefault();
      e.stopPropagation();
      const code = e.code || e.key;
      held.delete(code);
      emitModifiers(false);
    }
  };

  const onPointerDown = (e: PointerEvent) => {
    if (!active) return;
    if (!opts.isOutside(e.target)) return;
    e.preventDefault();
    e.stopPropagation();
    opts.onOutside();
  };

  const onBlur = () => {
    if (!active) return;
    opts.onBlur();
  };

  window.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("keyup", onKeyUp, true);
  window.addEventListener("pointerdown", onPointerDown, true);
  window.addEventListener("blur", onBlur);

  emitModifiers();

  return {
    stop() {
      if (!active) return;
      active = false;
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("blur", onBlur);
    },
    active() {
      return active;
    },
  };
}
