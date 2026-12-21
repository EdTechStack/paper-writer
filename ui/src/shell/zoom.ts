/**
 * UI zoom (⌘+ / ⌘− / ⌘0, 90–130 %). The whole window scales like browser zoom
 * (`zoom` on the root element), so text, spacing and hairlines grow together and
 * the layout reflows exactly like a smaller window — the "03A at 130 %" state.
 *
 * Persisted per installation. `settings.toml` is the long-term home; until
 * `GeneralSettings` carries a zoom field (owner: perf-core's `crates/core/src/
 * settings.rs` this wave) the value lives in the webview's localStorage under
 * `tw.ui-zoom`, which survives relaunches the same way.
 */
import { createSignal } from "solid-js";
import { applyUiZoom } from "~/design/zoom";

/** Candidate levels in percent; ⌘+ / ⌘− move through them (spec: 90–130 %). */
export const ZOOM_STEPS: readonly number[] = [0.9, 1, 1.1, 1.2, 1.3];
export const MIN_ZOOM = 0.9;
export const MAX_ZOOM = 1.3;
const STORAGE_KEY = "tw.ui-zoom";

/** Clamp to the supported range, keeping 2 decimals (0.95 is a valid level). */
export function clampZoom(value: number): number {
  if (!Number.isFinite(value)) return 1;
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, Math.round(value * 100) / 100));
}

/** Next zoom level in `direction`, never past the ends. */
export function nextZoom(current: number, direction: 1 | -1): number {
  const i = ZOOM_STEPS.indexOf(clampZoom(current));
  if (i === -1) {
    // Between steps (e.g. a hand-set 0.95): go to the next step in that direction.
    const candidates = direction > 0 ? ZOOM_STEPS.filter((z) => z > current) : ZOOM_STEPS.filter((z) => z < current).reverse();
    return candidates[0] ?? clampZoom(current);
  }
  return ZOOM_STEPS[Math.min(ZOOM_STEPS.length - 1, Math.max(0, i + direction))]!;
}

function readZoom(): number {
  try {
    const raw = globalThis.localStorage?.getItem(STORAGE_KEY);
    const n = raw === null || raw === undefined ? NaN : Number(raw);
    return Number.isFinite(n) ? clampZoom(n) : 1;
  } catch {
    return 1;
  }
}

const [zoom, setZoom] = createSignal(1);
/** Reactive zoom factor (1 = 100 %). */
export { zoom };

/** Apply `value` (clamped) to the root element; `persist` keeps it for the next launch. */
export function applyZoom(value: number, persist = true): number {
  const z = clampZoom(value);
  setZoom(z);
  applyUiZoom(z);
  if (persist) {
    try {
      globalThis.localStorage?.setItem(STORAGE_KEY, String(z));
    } catch {
      // A webview without storage (private mode) simply forgets the level.
    }
  }
  return z;
}

/** Restore the saved level at boot; `reset` forces 100 % (deterministic deep links). */
export function initZoom(reset = false): number {
  return applyZoom(reset ? 1 : readZoom(), !reset);
}

export function zoomIn(): number {
  return applyZoom(nextZoom(zoom(), 1));
}

export function zoomOut(): number {
  return applyZoom(nextZoom(zoom(), -1));
}

export function zoomReset(): number {
  return applyZoom(1);
}
