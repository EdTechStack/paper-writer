/** Deep-link state for boards 20A–20G: prepared without a real key press. */
import type { ShortcutScreenPreset } from "./types";

let pending: ShortcutScreenPreset | null = null;

export function prepareShortcutScreen(preset: ShortcutScreenPreset): void {
  pending = preset;
}

export function takeShortcutScreenPreset(): ShortcutScreenPreset | null {
  const p = pending;
  pending = null;
  return p;
}

export function resetShortcutScreenPresetForTests(): void {
  pending = null;
}
