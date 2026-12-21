/**
 * Deterministic deep links (`--screen <code>`, overview §12) and the
 * "screen is ready" signal for `--snapshot` (CLAUDE.md).
 *
 * Screen agents register their artboards:
 *
 *   registerScreen("00C", {
 *     route: { kind: "home", filter: "all" },
 *     setup: () => openNewProjectSheet(),        // may be async
 *   });
 *
 * Components that load data gate the snapshot until they're done:
 *
 *   useScreenReady(() => !papers.loading);
 *
 * After the route is set and `setup` ran, the shell waits for all gates,
 * `document.fonts.ready` and settled animations, then calls
 * `commands.devScreenReady()` exactly once.
 */
import { createSignal, onCleanup, type Accessor } from "solid-js";
import { call, commands, type Bootstrap, type ProjectSummary } from "~/ipc/client";
import { motionIdle } from "~/design/motion";
import { router, type Route, viewFor } from "./router";
import { bootstrap, projects, refetchProjects } from "./stores";

export type ScreenContext = {
  bootstrap: Bootstrap | null;
  projects: ProjectSummary[];
  /** The demo Master's thesis (first Typst project), handy for project-mode screens. */
  mainProject: ProjectSummary | undefined;
};

export type ScreenSpec = {
  /** Route to open (or computed from demo data). */
  route?: Route | ((ctx: ScreenContext) => Route);
  /** Runs after navigation: open sheets, seed UI state, select tabs… */
  setup?: (ctx: ScreenContext) => void | Promise<void>;
  /** Render the dev component gallery instead of the shell. */
  gallery?: string;
  description?: string;
};

const screens = new Map<string, ScreenSpec>();
const [activeGallery, setActiveGallery] = createSignal<string | null>(null);
/** Gallery page requested by a `gallery*` deep link (`null` = normal app). */
export { activeGallery, setActiveGallery };

export function registerScreen(code: string, spec: ScreenSpec) {
  screens.set(code, spec);
}

export function screenCodes(): string[] {
  return [...screens.keys()].sort();
}

// ── Ready gates ──────────────────────────────────────────────────────────────
const gates = new Set<Accessor<boolean>>();

/** Hold the snapshot until `ready()` is true (while the calling component is mounted). */
export function useScreenReady(ready: Accessor<boolean>) {
  gates.add(ready);
  onCleanup(() => gates.delete(ready));
}

/** Next frame — or 100 ms, since WebKit pauses rAF while the display sleeps or the window is occluded. */
export const frame = () =>
  new Promise<void>((r) => {
    const t = setTimeout(r, 100);
    requestAnimationFrame(() => {
      clearTimeout(t);
      r();
    });
  });
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

async function gatesOpen(timeoutMs: number) {
  const start = performance.now();
  while ([...gates].some((g) => !g())) {
    if (performance.now() - start > timeoutMs) {
      console.warn("[screens] ready gates timed out");
      return;
    }
    await sleep(16);
  }
}

/** Wait until every `<img>` inside the viewport has finished loading (or failed). */
async function imagesSettled(timeoutMs: number) {
  const start = performance.now();
  const visible = (img: HTMLImageElement) => {
    if (!img.currentSrc) return false;
    const r = img.getBoundingClientRect();
    return r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth;
  };
  const done = () => [...document.images].every((img) => !visible(img) || img.complete);
  while (!done()) {
    if (performance.now() - start > timeoutMs) {
      console.warn("[screens] images still loading");
      return;
    }
    await sleep(32);
  }
}

let reported = false;
let activeScreen: string | null = null;

/** The deep link being rendered (`--screen`), for the a11y report. */
export function screenCode(): string | null {
  return activeScreen;
}

/** Wait until the screen has settled, then tell Rust (snapshot capture). Idempotent. */
export async function reportScreenReady() {
  if (reported) return;
  await document.fonts?.ready;
  await frame();
  // The gallery or the shell (bootstrap + the route's view) must exist: a gate
  // list is empty while the placeholder is still on screen.
  await settle(
    () => activeGallery() !== null || (bootstrap() !== null && viewFor(router.current()) !== undefined),
    "shell",
  );
  await gatesOpen(8000);
  // Images (PDF thumbnails, page SVGs) load through custom schemes that may
  // render on demand. Capturing while one is in flight can deadlock WebKit's
  // takeSnapshot against the scheme task; let them decode first.
  await imagesSettled(8000);
  await frame();
  await frame();
  await motionIdle();
  await sleep(50);
  await motionIdle();
  if (reported) return;
  // `scripts/screens.sh --a11y`: axe + the WebKit accessibility tree, written by Rust.
  if (import.meta.env.DEV) {
    const { runA11yChecks } = await import("~/dev/a11y");
    await runA11yChecks(activeScreen);
  }
  if (reported) return;
  reported = true;
  await call(commands.devScreenReady());
}

/**
 * `--screen` renders the design's single frame: hold every infinite animation
 * (spinners, caret blink) at t=0 so repeated snapshots are identical.
 */
export function freezeInfiniteAnimations() {
  const freeze = () => {
    for (const animation of document.getAnimations()) {
      if (animation.effect?.getTiming().iterations !== Infinity) continue;
      try {
        animation.pause();
        animation.currentTime = 0;
      } catch {
        // A cancelled animation races the observer; nothing to freeze.
      }
    }
  };
  freeze();
  const observer = new MutationObserver(freeze);
  observer.observe(document.documentElement, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["class", "style"],
  });
  return () => observer.disconnect();
}

/** Run a deep link (called once at boot when `Bootstrap.screen` is set). */
export async function runScreen(code: string): Promise<boolean> {
  activeScreen = code;
  document.documentElement.dataset.snapshot = "1";
  freezeInfiniteAnimations();
  const spec = screens.get(code);
  if (!spec) {
    console.warn(`[screens] unknown screen "${code}"; known: ${screenCodes().join(", ")}`);
    return false;
  }
  if (spec.gallery) {
    setActiveGallery(spec.gallery);
    return true;
  }
  // Features load after the first paint (`startup.ts`), so a deep link must wait
  // for bootstrap and its view before seeding state — otherwise the snapshot
  // catches the placeholder and a sheet opened here lands on no host at all.
  await settle(() => bootstrap() !== null, "bootstrap");
  if (!projects.loaded) await refetchProjects();
  const ctx: ScreenContext = {
    bootstrap: bootstrap(),
    projects: projects.list,
    mainProject:
      projects.list.find((p) => p.engine === "typst" && p.kind === "masters-thesis") ??
      projects.list[0],
  };
  const route = typeof spec.route === "function" ? spec.route(ctx) : spec.route;
  if (route) router.reset(route);
  await settle(() => viewFor(router.current()) !== undefined, "route view");
  await spec.setup?.(ctx);
  return true;
}

/** Poll `ready()` for at most 8 s (the snapshot timeout is 180 s). */
async function settle(ready: () => boolean, what: string) {
  const start = performance.now();
  while (!ready()) {
    if (performance.now() - start > 8000) {
      console.warn(`[screens] ${what} did not settle`);
      return;
    }
    await sleep(16);
  }
}
