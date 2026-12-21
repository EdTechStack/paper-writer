/** Current-page state for the global nav (landing, roadmap, docs, plain). */

export type NavPage = "landing" | "roadmap" | "docs" | "plain";

function relativePath(pathname: string, base: string): string {
  if (!base || base === "/") return pathname;
  if (pathname === base.slice(0, -1)) return "/";
  if (pathname.startsWith(base)) return `/${pathname.slice(base.length)}`;
  return pathname;
}

/** Which nav item is the current page for a pathname under the site base. */
export function navPage(pathname: string, base = "/paper-writer/"): NavPage {
  const rest = relativePath(pathname, base);
  if (rest === "/") return "landing";
  if (rest === "/roadmap" || rest.startsWith("/roadmap/")) return "roadmap";
  if (rest === "/docs" || rest.startsWith("/docs/")) return "docs";
  return "plain";
}

/** True when the Roadmap or Docs nav link should render in the active style. */
export function isCurrentNav(pathname: string, base: string, item: "roadmap" | "docs"): boolean {
  return navPage(pathname, base) === item;
}
