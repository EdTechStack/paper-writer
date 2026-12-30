/**
 * Small typed router (Issue 1 §3): no URL bar, a per-window back/forward stack,
 * ⌘[ / ⌘] navigate (wired in actions.ts). Views are registered per route kind
 * (`registerView`), so features plug in without touching the shell.
 */
import { createSignal, type Component } from "solid-js";
import { t } from "~/i18n";
import type { ProjectFilter } from "~/ipc/client";

export type HomeFilter = ProjectFilter | "all-papers" | "all-notes";
export type ProjectView =
  | "library"
  | "reading"
  | "notes"
  | "manuscript"
  | "frontmatter"
  | "citations"
  | "history"
  | "export";

export type Route =
  | { kind: "home"; filter: HomeFilter }
  | { kind: "templates" }
  | { kind: "project"; projectId: string; view: ProjectView; params?: Record<string, string> }
  | { kind: "reader"; projectId: string; citekey: string; mode: "paper" | "highlights" }
  | { kind: "onboarding"; step: string }
  | { kind: "new-project"; source?: string };

export const PROJECT_VIEWS: readonly ProjectView[] = [
  "library",
  "reading",
  "notes",
  "manuscript",
  "frontmatter",
  "citations",
  "history",
  "export",
];

export const VIEW_LABEL: Record<ProjectView, string> = {
  library: t("shell.nav.library"),
  reading: t("shell.nav.reading"),
  notes: t("shell.nav.notes"),
  manuscript: t("shell.nav.manuscript"),
  frontmatter: t("shell.nav.frontmatter"),
  citations: t("shell.nav.citations"),
  history: t("shell.nav.history"),
  export: t("shell.nav.export"),
};

export function sameRoute(a: Route, b: Route): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Pure back/forward stack (unit-tested). */
export class NavStack<T> {
  private items: T[];
  private i = 0;
  constructor(
    initial: T,
    private readonly equal: (a: T, b: T) => boolean = (a, b) => a === b,
    private readonly max = 100,
  ) {
    this.items = [initial];
  }
  get current(): T {
    return this.items[this.i]!;
  }
  get canBack() {
    return this.i > 0;
  }
  get canForward() {
    return this.i < this.items.length - 1;
  }
  /** Push (drops the forward history). Same route = no-op. */
  push(item: T): boolean {
    if (this.equal(item, this.current)) return false;
    this.items = [...this.items.slice(0, this.i + 1), item];
    if (this.items.length > this.max) this.items.shift();
    this.i = this.items.length - 1;
    return true;
  }
  replace(item: T) {
    this.items[this.i] = item;
  }
  back(): boolean {
    if (!this.canBack) return false;
    this.i -= 1;
    return true;
  }
  forward(): boolean {
    if (!this.canForward) return false;
    this.i += 1;
    return true;
  }
  reset(item: T) {
    this.items = [item];
    this.i = 0;
  }
}

const HOME: Route = { kind: "home", filter: "all" };
const stack = new NavStack<Route>(HOME, sameRoute);
const [version, setVersion] = createSignal(0);
const bump = () => setVersion((v) => v + 1);

/** How the current route was reached (Issue 5b A1/A2 direction hint). */
export type NavKind = "push" | "back" | "forward" | "replace" | "reset";
export type Navigation = { kind: NavKind; from: Route; to: Route };
let lastNavigation: Navigation = { kind: "reset", from: HOME, to: HOME };

/** The last navigation kind and the routes on either side (reactive). */
export function navigation(): Navigation {
  version();
  return lastNavigation;
}

// A3 back-zoom: remember the row/card a view was opened from against the
// history entry it belongs to, so Back can shrink the leaving view into it.
const zoomSources = new Map<string, { el: Element; rect: DOMRect }>();
const routeKey = (route: Route) => JSON.stringify(route);

export function rememberZoomSource(route: Route, source: { el: Element; rect: DOMRect }) {
  if (zoomSources.size > 50) zoomSources.delete(zoomSources.keys().next().value!);
  zoomSources.set(routeKey(route), source);
}

/** Take the remembered zoom source for `route` (consumed once). */
export function takeZoomSourceFor(route: Route) {
  const key = routeKey(route);
  const source = zoomSources.get(key);
  zoomSources.delete(key);
  return source;
}

export const router = {
  /** Reactive current route. */
  current(): Route {
    version();
    return stack.current;
  },
  canBack(): boolean {
    version();
    return stack.canBack;
  },
  canForward(): boolean {
    version();
    return stack.canForward;
  },
  navigate(route: Route, opts: { replace?: boolean } = {}) {
    const from = stack.current;
    if (opts.replace) stack.replace(route);
    else if (!stack.push(route)) return;
    lastNavigation = { kind: opts.replace ? "replace" : "push", from, to: stack.current };
    bump();
  },
  back() {
    const from = stack.current;
    if (stack.back()) {
      lastNavigation = { kind: "back", from, to: stack.current };
      bump();
    }
  },
  forward() {
    const from = stack.current;
    if (stack.forward()) {
      lastNavigation = { kind: "forward", from, to: stack.current };
      bump();
    }
  },
  /** Start over (boot, onboarding finished). */
  reset(route: Route) {
    const from = stack.current;
    stack.reset(route);
    lastNavigation = { kind: "reset", from, to: stack.current };
    zoomSources.clear();
    bump();
  },
};

// ── View registry ────────────────────────────────────────────────────────────
export type ViewKey =
  | "home"
  | "templates"
  | "reader"
  | "onboarding"
  | "new-project"
  | `project:${ProjectView}`
  /** Cross-project home views (Issue 3: All Papers, All Notes); fall back to "home". */
  | "home:all-papers"
  | "home:all-notes";
export type ViewProps<K extends Route["kind"] = Route["kind"]> = { route: Extract<Route, { kind: K }> };

const [views, setViews] = createSignal<Partial<Record<ViewKey, Component<{ route: Route }>>>>({});

export function viewKey(route: Route): ViewKey {
  return route.kind === "project" ? `project:${route.view}` : route.kind;
}

/**
 * Register the component rendered for a route kind (features call this once at
 * import time). Use `lazy(() => import("./HeavyView"))` for big views so they
 * land in their own chunk (overview §9).
 *
 *   registerView("project:library", LibraryView);
 *   registerView("home", ProjectsHome);
 */
export function registerView<K extends ViewKey>(key: K, component: Component<{ route: Route }>) {
  setViews((v) => ({ ...v, [key]: component }));
}

export function viewFor(route: Route): Component<{ route: Route }> | undefined {
  if (route.kind === "home" && (route.filter === "all-papers" || route.filter === "all-notes")) {
    const v = views()[`home:${route.filter}`];
    if (v) return v;
  }
  return views()[viewKey(route)];
}

/** Which chrome the route uses: onboarding (11A–11G) and the full-window reader (02A/02B) have no sidebar. */
export function layoutFor(route: Route): "window" | "bare" {
  return route.kind === "onboarding" || route.kind === "new-project" || route.kind === "reader" ? "bare" : "window";
}
