/**
 * Settings › Editor as the editor consumes it (live: the Settings panel updates
 * `settingsDoc`, editors reconfigure through a compartment).
 */
import type { EditorSettings, LivePreview } from "~/ipc/client";
import { settingsDoc, settingsLoaded } from "~/features/settings/store";
import { bootstrap } from "~/shell/stores";

export type ResolvedEditorSettings = {
  fontFamily: string;
  fontSize: number;
  lineNumbers: boolean;
  wrapLines: boolean;
  livePreview: LivePreview;
};

export const EDITOR_DEFAULTS: ResolvedEditorSettings = {
  fontFamily: "JetBrains Mono",
  fontSize: 13,
  lineNumbers: true,
  wrapLines: true,
  livePreview: "pause",
};

export function resolveEditorSettings(e: EditorSettings | undefined | null): ResolvedEditorSettings {
  return {
    fontFamily: e?.font_family || EDITOR_DEFAULTS.fontFamily,
    fontSize: e?.font_size && e.font_size >= 8 && e.font_size <= 32 ? e.font_size : EDITOR_DEFAULTS.fontSize,
    lineNumbers: e?.line_numbers ?? EDITOR_DEFAULTS.lineNumbers,
    wrapLines: e?.wrap_lines ?? EDITOR_DEFAULTS.wrapLines,
    livePreview: e?.live_preview ?? EDITOR_DEFAULTS.livePreview,
  };
}

/** Reactive editor settings (the panel's live copy once loaded, else the bootstrap). */
export function editorSettings(): ResolvedEditorSettings {
  return resolveEditorSettings(settingsLoaded() ? settingsDoc().editor : bootstrap()?.settings.editor);
}

/** CSS font stack for the configured family (SF Mono / Menlo are system fonts). */
export function fontStack(family: string): string {
  const fallback = 'ui-monospace, "SF Mono", Menlo, monospace';
  if (family === "SF Mono") return `"SF Mono", ui-monospace, Menlo, monospace`;
  return `"${family.replace(/"/g, "")}", ${fallback}`;
}

/** Line box for a font size: 13 → 22 (design), gutter numbers 1 px smaller (12/22). */
export function editorMetrics(fontSize: number) {
  return { lineHeight: Math.round((fontSize * 22) / 13), gutterSize: fontSize - 1 };
}
