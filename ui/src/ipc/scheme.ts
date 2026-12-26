/**
 * Custom asset schemes: `twthumb`, `twpdf`, `twpreview`, `twfile`.
 *
 * WebKit (macOS) serves them as `twpdf://<path>`; WebView2 (Windows) cannot
 * register custom schemes and receives `http://twpdf.localhost/<path>` instead.
 * The choice follows the real webview, never a forced `VITE_TW_PLATFORM` UI
 * preview (see `~/lib/platform`).
 */
import { usesHttpSchemes } from "~/lib/platform";

export const CUSTOM_SCHEMES = ["twthumb", "twfile", "twpdf", "twpreview"] as const;
export type CustomScheme = (typeof CUSTOM_SCHEMES)[number];

/** URL of `path` on a custom scheme (no leading slash needed). */
export function schemeUrl(scheme: CustomScheme, path: string, http = usesHttpSchemes): string {
  const clean = path.replace(/^\/+/, "");
  return http ? `http://${scheme}.localhost/${clean}` : `${scheme}://${clean}`;
}

/** Rewrite a backend-produced `tw*.://…` URL when the webview needs the http form. */
export function rewriteSchemeUrl(url: string, http = usesHttpSchemes): string {
  if (!http) return url;
  const match = /^(twthumb|twfile|twpdf|twpreview):\/\/(.*)$/.exec(url);
  if (!match) return url;
  return schemeUrl(match[1] as CustomScheme, match[2]!, true);
}
