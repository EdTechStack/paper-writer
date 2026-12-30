import type { BrowserId } from "./protocol";

export interface NavigatorLike {
  userAgent?: string;
  userAgentData?: { brands?: Array<{ brand?: string }> } | undefined;
}

/**
 * Chrome and Edge name themselves in `userAgentData.brands`.
 * Search has no `userAgentData` and a Safari-like user agent.
 */
export function detectBrowser(nav: NavigatorLike | undefined = typeof navigator === "undefined" ? undefined : navigator): BrowserId | null {
  if (!nav) return null;
  const brands = nav.userAgentData?.brands;
  if (Array.isArray(brands) && brands.length > 0) {
    const names = brands.map((b) => b.brand ?? "");
    if (names.some((b) => /microsoft edge/i.test(b))) return "edge";
    if (names.some((b) => /google chrome/i.test(b))) return "chrome";
    return null;
  }
  const ua = nav.userAgent ?? "";
  const safariLike = /Safari\//.test(ua) && /Version\//.test(ua) && !/Chrome\/|Chromium\/|Edg\//.test(ua);
  return safariLike ? "search" : null;
}
