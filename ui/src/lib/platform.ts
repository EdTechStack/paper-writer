/**
 * The one place that knows which desktop the UI runs on. Everything that differs
 * (shortcut labels, wording, window chrome) asks here; nothing else reads
 * `navigator.userAgent` or `navigator.platform`.
 *
 * Dev builds can force a platform with `VITE_TW_PLATFORM=windows|linux|mac`, so the
 * Windows UI can be opened and snapshotted on a Mac.
 */
export type Platform = "mac" | "windows" | "linux";

export function detectPlatform(nav: { platform?: string; userAgent?: string } | undefined, forced?: string): Platform {
  if (forced === "mac" || forced === "windows" || forced === "linux") return forced;
  const id = `${nav?.platform ?? ""} ${nav?.userAgent ?? ""}`;
  if (/Windows|Win32|Win64/i.test(id)) return "windows";
  if (/Mac/i.test(id)) return "mac";
  return "linux";
}

export const platform: Platform = detectPlatform(
  typeof navigator === "undefined" ? undefined : navigator,
  import.meta.env.DEV ? import.meta.env.VITE_TW_PLATFORM : undefined,
);

export const isMac = platform === "mac";
export const isWindows = platform === "windows";
export const isLinux = platform === "linux";

/** What people call the machine: "on this {computer}". */
export const computer = byPlatform({ mac: "Mac", windows: "PC", linux: "computer" });

/** The primary modifier is down: ⌘ on the Mac (where ⌃-click is a right click), Ctrl elsewhere. */
export const primaryKey = (e: { metaKey: boolean; ctrlKey: boolean }) => (isMac ? e.metaKey : e.ctrlKey);

/**
 * Whether the real webview needs `http://<scheme>.localhost/…` URLs instead of
 * custom schemes (WebView2). Deliberately ignores `VITE_TW_PLATFORM`: a Windows
 * UI preview running in macOS WebKit still uses the custom schemes.
 */
export function detectHttpSchemes(nav: { userAgent?: string } | undefined): boolean {
  return /Windows/i.test(nav?.userAgent ?? "");
}

export const usesHttpSchemes = detectHttpSchemes(typeof navigator === "undefined" ? undefined : navigator);

/** Pick a value for a platform; Linux falls back to the Windows one. */
export function byPlatform<T>(values: { mac: T; windows: T; linux?: T }, on: Platform = platform): T {
  if (on === "mac") return values.mac;
  return on === "linux" ? (values.linux ?? values.windows) : values.windows;
}
