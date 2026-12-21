/**
 * Shared OS switcher state (nav switcher ↔ hero laptop ↔ download bar).
 * Islands in different Astro components share it through this module (one Vite chunk).
 */
import { createRoot, createSignal } from "solid-js";
import type { PlatformId } from "~/data/platforms";

/** Best guess of the visitor's platform from the user agent. */
export function detectPlatform(ua: string): PlatformId {
  if (/Windows/i.test(ua)) return "windows";
  if (/Linux|X11|CrOS/i.test(ua) && !/Android/i.test(ua)) return "linux";
  return "mac";
}

/** Snapshot/deep-link query: `?os=windows|linux|mac` forces the laptop in prod too. */
export function platformFromQuery(search: string): PlatformId | null {
  const value = new URLSearchParams(search).get("os");
  return value === "mac" || value === "windows" || value === "linux" ? value : null;
}

const store = createRoot(() => {
  const [platform, setPlatform] = createSignal<PlatformId>("mac");
  return { platform, setPlatform };
});

export const platform = store.platform;
export const setPlatform = store.setPlatform;

let initialized = false;

/** Call once on the client (nav island) to pick the default: query override, else UA. */
export function initPlatform(): void {
  if (initialized || typeof navigator === "undefined") return;
  initialized = true;
  const forced = typeof window !== "undefined" ? platformFromQuery(window.location.search) : null;
  setPlatform(forced ?? detectPlatform(navigator.userAgent));
}
